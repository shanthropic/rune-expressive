// SPDX-License-Identifier: Apache-2.0

use std::collections::HashSet;
use std::fmt;

use rune::Color;

use super::SegmentedChart;
use crate::MotionError;
use crate::extended::{ChartLabel, visualization::cartesian::TrendChartError};

/// A category shared by every column. Keys must be unique within a chart.
#[derive(Clone, Debug, PartialEq)]
pub struct ColumnSeries {
    pub(super) key: String,
    pub(super) label: String,
    pub(super) color: Option<Color>,
}

impl ColumnSeries {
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
pub struct SegmentedColumn {
    pub(super) interval: ChartLabel,
    pub(super) values: Vec<f64>,
    pub(super) below: Option<f64>,
}

impl SegmentedColumn {
    pub fn new(
        key: impl Into<String>,
        label: impl Into<String>,
        values: impl Into<Vec<f64>>,
    ) -> Self {
        Self {
            interval: ChartLabel::new(key, label),
            values: values.into(),
            below: None,
        }
    }
    /// Abbreviate an endpoint while preserving the full inspection label.
    pub fn short_label(mut self, label: impl Into<String>) -> Self {
        self.interval = self.interval.short_label(label);
        self
    }
    /// Record a measurement on the independent lower scale. Omit for missing data.
    pub fn below(mut self, value: f64) -> Self {
        self.below = Some(value);
        self
    }
}

/// A validation or presentation failure in either kind of column chart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ColumnChartError {
    InvalidLabel,
    MissingBelowLabel,
    DuplicateKey,
    SeriesCount,
    InvalidValue,
    InvalidMaximum,
    InvalidTicks,
    InvalidGeometry,
    TextLayout,
    Motion(MotionError),
}

impl From<TrendChartError> for ColumnChartError {
    fn from(error: TrendChartError) -> Self {
        match error {
            TrendChartError::InvalidLabel => Self::InvalidLabel,
            TrendChartError::DuplicateKey => Self::DuplicateKey,
            TrendChartError::InvalidValue => Self::InvalidValue,
            TrendChartError::InvalidMaximum => Self::InvalidMaximum,
            TrendChartError::InvalidTicks => Self::InvalidTicks,
            TrendChartError::InvalidGeometry => Self::InvalidGeometry,
            TrendChartError::TextLayout => Self::TextLayout,
            TrendChartError::Motion(error) => Self::Motion(error),
        }
    }
}

impl From<MotionError> for ColumnChartError {
    fn from(error: MotionError) -> Self {
        Self::Motion(error)
    }
}
impl fmt::Display for ColumnChartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidLabel => "chart title, labels, keys and formatted values must be nonempty",
            Self::MissingBelowLabel => "provide a label for the lower metric",
            Self::DuplicateKey => "series and column keys must each be unique",
            Self::SeriesCount => "each column needs one value per series and at least one series",
            Self::InvalidValue => "chart values and totals must be finite and nonnegative",
            Self::InvalidMaximum => "maximum must be finite, positive and cover all measurements",
            Self::InvalidTicks => "scale ticks must increase strictly within the chart domain",
            Self::InvalidGeometry => "invalid chart geometry or color",
            Self::TextLayout => "could not measure chart text",
            Self::Motion(error) => return error.fmt(f),
        })
    }
}
impl std::error::Error for ColumnChartError {}

pub(super) struct Data {
    // Color overrides are resolved separately on every view build.
    series: Vec<(String, String)>,
    pub bars: Vec<SegmentedColumn>,
    pub title: String,
    pub totals: Vec<f64>,
    pub total: f64,
    top: Vec<Vec<usize>>,
    pub lower: bool,
    pub text: Formatted,
}

#[derive(Default)]
pub(super) struct Formatted {
    pub headline: String,
    pub accessible: Vec<String>,
    pub details: Vec<Vec<(Option<usize>, String)>>,
    pub measurement: Option<super::view::DetailMeasurement>,
    default_format: Option<(String, Option<String>)>,
}

impl Data {
    pub fn same_order(&self, chart: &SegmentedChart<'_>) -> bool {
        self.series
            .iter()
            .map(|(key, _)| key)
            .eq(chart.mode.series.iter().map(|s| &s.key))
    }

    pub fn matches(&self, chart: &SegmentedChart<'_>) -> bool {
        self.lower == chart.mode.below_label.is_some()
            && self.bars == chart.mode.bars
            && self.series.iter().map(|(key, label)| (key, label)).eq(chart
                .mode
                .series
                .iter()
                .map(|s| (&s.key, &s.label)))
    }

    pub fn new(chart: &SegmentedChart<'_>) -> Result<Self, ColumnChartError> {
        use ColumnChartError::*;
        let mut keys = HashSet::new();
        for series in chart.mode.series {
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
        for bar in chart.mode.bars {
            if !bar.interval.valid() {
                return Err(InvalidLabel);
            }
            if !keys.insert(&bar.interval.key) {
                return Err(DuplicateKey);
            }
            if bar.values.is_empty() || bar.values.len() != chart.mode.series.len() {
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
            if bar.below.is_some() && chart.mode.below_label.is_none() {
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
                .mode
                .series
                .iter()
                .map(|s| (s.key.clone(), s.label.clone()))
                .collect(),
            bars: chart.mode.bars.to_vec(),
            title: String::new(),
            totals,
            total,
            top,
            lower: chart.mode.below_label.is_some(),
            text: Formatted::default(),
        })
    }

    // Formatters can capture a changing locale even when the observations haven't
    // changed. Stage new labels until both text and geometry have validated.
    pub fn format(
        &self,
        chart: &SegmentedChart<'_>,
    ) -> Result<Option<Formatted>, ColumnChartError> {
        if self.bars.is_empty()
            || (!chart.custom_format
                && self
                    .text
                    .default_format
                    .as_ref()
                    .is_some_and(|(unit, lower)| {
                        *unit == chart.unit && *lower == chart.mode.below_label
                    }))
        {
            return Ok(None);
        }
        let format_total = chart
            .mode
            .format_total
            .as_ref()
            .unwrap_or(&chart.format_value);
        let mut text = Formatted {
            headline: nonempty(format_total(self.total))?,
            default_format: (!chart.custom_format)
                .then(|| (chart.unit.clone(), chart.mode.below_label.clone())),
            ..Default::default()
        };
        for (i, bar) in self.bars.iter().enumerate() {
            let heading = format!(
                "{} · {} {}",
                bar.interval.label,
                nonempty((chart.format_value)(self.totals[i]))?,
                chart.unit
            )
            .trim_end()
            .to_owned();
            let mut labels = vec![heading.clone()];
            let mut rows = vec![(None, heading)];
            for ((_, label), v) in self.series.iter().zip(&bar.values) {
                labels.push(format!("{label}: {}", nonempty((chart.format_value)(*v))?));
            }
            for &j in &self.top[i] {
                rows.push((Some(j), labels[j + 1].clone()));
            }
            if let (Some(label), Some(v)) = (&chart.mode.below_label, bar.below) {
                let fmt = chart
                    .mode
                    .format_below
                    .as_ref()
                    .unwrap_or(&chart.format_value);
                let line = format!("{label}: {}", nonempty(fmt(v))?);
                labels.push(line.clone());
                rows.push((Some(self.series.len()), line));
            }
            let phrase = match &chart.mode.format_accessible {
                Some(format) => nonempty(format(&bar.interval.label, &bar.values, bar.below))?,
                None => labels.join(", "),
            };
            text.accessible.push(phrase);
            text.details.push(rows);
        }
        // Reuse measurements during inspection even with custom formatters.
        // The view also checks the current width and resolved fonts.
        if text.details == self.text.details {
            text.measurement = self.text.measurement;
        }
        Ok(Some(text))
    }
}

fn nonempty(value: String) -> Result<String, ColumnChartError> {
    if value.trim().is_empty() {
        return Err(ColumnChartError::InvalidLabel);
    }
    Ok(value)
}
