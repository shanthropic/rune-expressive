use std::collections::HashSet;
use std::fmt;

use rune::Color;

use super::StackedBars;
use crate::MotionError;

/// A category shared by every column. Keys must be unique within a chart.
#[derive(Clone, Debug, PartialEq)]
pub struct StackedSeries {
    pub(super) key: String,
    pub(super) label: String,
    pub(super) color: Option<Color>,
}

impl StackedSeries {
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            color: None,
        }
    }

    /// Override this series and its inspection swatch. Other series keep
    /// their positions in the theme's primary, secondary, tertiary cycle.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

/// A column keyed independently of its localized label. Supply one finite,
/// nonnegative value per series in order from the baseline up.
#[derive(Clone, Debug, PartialEq)]
pub struct StackedBar {
    pub(super) key: String,
    pub(super) label: String,
    pub(super) short: Option<String>,
    pub(super) values: Vec<f64>,
    pub(super) below: Option<f64>,
}

impl StackedBar {
    pub fn new(
        key: impl Into<String>,
        label: impl Into<String>,
        values: impl Into<Vec<f64>>,
    ) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            short: None,
            values: values.into(),
            below: None,
        }
    }
    /// Abbreviate an endpoint while preserving the full inspection label.
    pub fn short_label(mut self, label: impl Into<String>) -> Self {
        self.short = Some(label.into());
        self
    }
    /// Record a measurement on the independent lower scale. Omit for missing data.
    pub fn below(mut self, value: f64) -> Self {
        self.below = Some(value);
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StackedBarsError {
    InvalidLabel,
    MissingBelowLabel,
    DuplicateKey,
    SeriesCount,
    InvalidValue,
    InvalidGeometry,
    TextLayout,
    Motion(MotionError),
}

impl From<MotionError> for StackedBarsError {
    fn from(error: MotionError) -> Self {
        Self::Motion(error)
    }
}
impl fmt::Display for StackedBarsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidLabel => "chart title, labels and keys must be nonempty",
            Self::MissingBelowLabel => "provide a label for the lower metric",
            Self::DuplicateKey => "series and column keys must each be unique",
            Self::SeriesCount => "each column needs one value per series and at least one series",
            Self::InvalidValue => "chart values and totals must be finite and nonnegative",
            Self::InvalidGeometry => "invalid chart geometry or color",
            Self::TextLayout => "could not measure chart text",
            Self::Motion(error) => return error.fmt(f),
        })
    }
}
impl std::error::Error for StackedBarsError {}

pub(super) struct Data {
    // Color overrides are resolved separately on every view build.
    series: Vec<(String, String)>,
    pub bars: Vec<StackedBar>,
    pub title: String,
    pub totals: Vec<f64>,
    pub total: f64,
    pub top: Vec<Vec<usize>>,
    pub lower: bool,
    pub accessible: Vec<String>,
    pub details: Vec<Vec<(Option<usize>, String)>>,
    pub measurement: Option<super::view::DetailMeasurement>,
    default_format: Option<(String, Option<String>)>,
}

impl Data {
    pub fn same_order(&self, chart: &StackedBars<'_>) -> bool {
        self.series
            .iter()
            .map(|(key, _)| key)
            .eq(chart.series.iter().map(|s| &s.key))
    }

    pub fn matches(&self, chart: &StackedBars<'_>) -> bool {
        self.lower == chart.below_label.is_some()
            && self.bars == chart.bars
            && self
                .series
                .iter()
                .map(|(key, label)| (key, label))
                .eq(chart.series.iter().map(|s| (&s.key, &s.label)))
    }

    pub fn new(chart: &StackedBars<'_>) -> Result<Self, StackedBarsError> {
        use StackedBarsError::*;
        let mut keys = HashSet::new();
        for series in chart.series {
            if series.key.trim().is_empty() || series.label.trim().is_empty() {
                return Err(InvalidLabel);
            }
            if !keys.insert(&series.key) {
                return Err(DuplicateKey);
            }
        }
        keys.clear();
        let mut totals = Vec::new();
        let mut top = Vec::new();
        let mut total = 0.0;
        for bar in chart.bars {
            if bar.key.trim().is_empty()
                || bar.label.trim().is_empty()
                || bar.short.as_ref().is_some_and(|s| s.trim().is_empty())
            {
                return Err(InvalidLabel);
            }
            if !keys.insert(&bar.key) {
                return Err(DuplicateKey);
            }
            if bar.values.is_empty() || bar.values.len() != chart.series.len() {
                return Err(SeriesCount);
            }
            if bar
                .values
                .iter()
                .chain(&bar.below)
                .any(|v| !v.is_finite() || *v < 0.0)
            {
                return Err(InvalidValue);
            }
            if bar.below.is_some() && chart.below_label.is_none() {
                return Err(MissingBelowLabel);
            }
            let sum = bar.values.iter().sum::<f64>();
            total += sum;
            if !total.is_finite() {
                return Err(InvalidValue);
            }
            totals.push(sum);
            let mut order: Vec<_> = (0..bar.values.len())
                .filter(|&i| bar.values[i] > 0.0)
                .collect();
            order.sort_by(|&a, &b| bar.values[b].total_cmp(&bar.values[a]));
            order.truncate(2);
            top.push(order);
        }
        Ok(Self {
            series: chart
                .series
                .iter()
                .map(|s| (s.key.clone(), s.label.clone()))
                .collect(),
            bars: chart.bars.to_vec(),
            title: String::new(),
            totals,
            total,
            top,
            lower: chart.below_label.is_some(),
            accessible: Vec::new(),
            details: Vec::new(),
            measurement: None,
            default_format: None,
        })
    }

    // Formatters may capture changing locale or unit preferences even for unchanged data.
    pub fn format(&mut self, chart: &StackedBars<'_>) {
        self.title.clone_from(&chart.title);
        if chart.custom_format {
            self.default_format = None;
        } else {
            if self
                .default_format
                .as_ref()
                .is_some_and(|(unit, lower)| *unit == chart.unit && *lower == chart.below_label)
            {
                return;
            }
            self.default_format = Some((chart.unit.clone(), chart.below_label.clone()));
        }
        self.measurement = None;
        self.accessible.clear();
        self.details.clear();
        for (i, bar) in self.bars.iter().enumerate() {
            let heading = format!(
                "{} · {} {}",
                bar.label,
                (chart.format_value)(self.totals[i]),
                chart.unit
            )
            .trim_end()
            .to_owned();
            let mut labels = vec![heading.clone()];
            let mut rows = vec![(None, heading)];
            for ((_, label), v) in self.series.iter().zip(&bar.values) {
                labels.push(format!("{label}: {}", (chart.format_value)(*v)));
            }
            for &j in &self.top[i] {
                rows.push((Some(j), labels[j + 1].clone()));
            }
            if let (Some(label), Some(v)) = (&chart.below_label, bar.below) {
                let fmt = chart.format_below.as_ref().unwrap_or(&chart.format_value);
                let line = format!("{label}: {}", fmt(v));
                labels.push(line.clone());
                rows.push((Some(self.series.len()), line));
            }
            self.accessible.push(labels.join(", "));
            self.details.push(rows);
        }
    }
}
