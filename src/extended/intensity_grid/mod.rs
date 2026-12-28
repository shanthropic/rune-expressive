// SPDX-License-Identifier: Apache-2.0

//! Two-dimensional measurements with a five-level scale. Retain one
//! [`IntensityGridState`] per grid and call [`IntensityGridState::poll`] from
//! the application poll hook. The caller owns the summary and header action.
//!
//! Arrow keys move between cells, Home and End stay within the current row,
//! and Escape dismisses inspection. A tap holds a cell until another tap or
//! dismissal. Hover previews leave the keyboard cursor in place. The focus
//! border follows the rectangular bounds for shapes Rune cannot outline.

mod inspection;
mod layout;
mod state;
mod view;

pub use state::IntensityGridState;

use std::collections::HashSet;
use std::fmt;

use rune::{Color, Cx, El};

use super::ChartLabel;
use super::visualization::View;
use crate::color::material_composite_over;
use crate::{ColorScheme, MeasurementToken as Space, MotionError, Shape, Shapes, ThemeValues};

/// How measurements occupy the available width.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IntensityGridCellLayout {
    /// Fill the row with equal-width rectangles at the preferred row height.
    #[default]
    Fill,
    /// Fit equal squares, scrolling horizontally when the field becomes dense.
    Square,
}

/// A visible axis label starting at a zero-based logical column. Its group
/// extends to the next start or the end of the grid. Cell names stay independent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridColumnGroup {
    start: usize,
    label: String,
}

impl GridColumnGroup {
    pub fn new(start: usize, label: impl Into<String>) -> Self {
        Self {
            start,
            label: label.into(),
        }
    }
}

/// Dimensions in logical dp and theme roles for the grid and its legend.
pub struct IntensityGridDefaults;

impl IntensityGridDefaults {
    /// Preferred horizontal and vertical separation. Narrow plots compress gaps.
    pub const GAP_DP: f32 = Space::Space50.dp();
    /// Default preferred row height, before accommodating larger labels.
    pub const ROW_HEIGHT_DP: f32 = Space::Space300.dp();
    /// Preferred lower bound before switching to horizontal scrolling.
    pub const MIN_SQUARE_DP: f32 = Space::Space150.dp();

    pub fn cell_shape(shapes: &Shapes) -> Shape {
        shapes.extra_small.as_shape()
    }

    pub fn color(scheme: &ColorScheme) -> Color {
        scheme.primary
    }

    pub fn zero_color(scheme: &ColorScheme) -> Color {
        scheme.surface_container_highest
    }
}

/// Validation and presentation errors. Failed builds preserve the last valid grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntensityGridError {
    InvalidLabel,
    DuplicateKey,
    CellCount,
    InvalidColumnGroup,
    InvalidCellMask,
    InvalidValue,
    InvalidMaximum,
    InvalidGeometry,
    TextLayout,
    Motion(MotionError),
}

impl From<MotionError> for IntensityGridError {
    fn from(error: MotionError) -> Self {
        Self::Motion(error)
    }
}

impl fmt::Display for IntensityGridError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidLabel => "grid keys, labels and formatted values must be nonempty",
            Self::DuplicateKey => "grid keys must be unique within each axis",
            Self::CellCount => "expected one value per row and column pair",
            Self::InvalidColumnGroup => {
                "column group starts must be in range and strictly increasing"
            }
            Self::InvalidCellMask => {
                "expected one mask entry per cell and no measurements in padding"
            }
            Self::InvalidValue => "grid measurements must be finite and nonnegative",
            Self::InvalidMaximum => "the maximum must be finite, positive and cover the data",
            Self::InvalidGeometry => "invalid grid geometry or color",
            Self::TextLayout => "could not measure grid labels",
            Self::Motion(error) => return error.fmt(f),
        })
    }
}

impl std::error::Error for IntensityGridError {}

type CellFormatter<'a> = Box<dyn Fn(usize, usize, &str) -> String + 'a>;
type AccessibleFormatter<'a> = Box<dyn Fn(&str, &str, Option<f64>) -> String + 'a>;

/// A grid of independent measurements. Zero uses the base surface color;
/// positive measurements use the first through fourth quarter of the accent.
/// Missing observations remain blank and can still be inspected.
pub struct IntensityGrid<'a> {
    rows: &'a [ChartLabel],
    columns: &'a [ChartLabel],
    values: &'a [Option<f64>],
    title: String,
    summary: Option<String>,
    supporting_text: Option<String>,
    unit: String,
    header_action: Option<El>,
    enabled: bool,
    maximum: Option<f64>,
    row_height: f32,
    layout: IntensityGridCellLayout,
    column_groups: &'a [GridColumnGroup],
    mask: Option<&'a [bool]>,
    show_rows: bool,
    show_columns: bool,
    show_legend: bool,
    color: Option<Color>,
    format_value: Box<dyn Fn(f64) -> String + 'a>,
    format_cell: CellFormatter<'a>,
    format_accessible: Option<AccessibleFormatter<'a>>,
    legend_labels: Option<(String, String)>,
    missing_text: String,
    empty_text: String,
}

impl<'a> IntensityGrid<'a> {
    /// Supply row-major observations in logical order. Each row starts at the
    /// left in LTR and the right in RTL. Keys need only be unique per axis.
    pub fn new(
        rows: &'a [ChartLabel],
        columns: &'a [ChartLabel],
        values: &'a [Option<f64>],
    ) -> Self {
        Self {
            rows,
            columns,
            values,
            title: "Intensity grid".into(),
            summary: None,
            supporting_text: None,
            unit: String::new(),
            header_action: None,
            enabled: true,
            maximum: None,
            row_height: IntensityGridDefaults::ROW_HEIGHT_DP,
            layout: IntensityGridCellLayout::Fill,
            column_groups: &[],
            mask: None,
            show_rows: true,
            show_columns: true,
            show_legend: true,
            color: None,
            format_value: Box::new(|value| value.to_string()),
            format_cell: Box::new(move |r, c, value| {
                format!("{} · {}: {value}", rows[r].label, columns[c].label)
            }),
            format_accessible: None,
            legend_labels: None,
            missing_text: "No measurement".into(),
            empty_text: "No data".into(),
        }
    }

    /// Visible heading and accessible grid name.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// A formatted headline independent of the individual measurements.
    pub fn summary(mut self, summary: impl Into<String>) -> Self {
        self.summary = Some(summary.into());
        self
    }

    /// An application-reported change, including its sign if applicable.
    pub fn supporting_text(mut self, text: impl Into<String>) -> Self {
        self.supporting_text = Some(text.into());
        self
    }

    /// Unit following the summary and measured cell values.
    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = unit.into();
        self
    }

    /// Application-owned control, with independent enablement and polling.
    pub fn header_action(mut self, action: El) -> Self {
        self.header_action = Some(action);
        self
    }

    /// Set inspection enablement while preserving the grid's accessible data.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Fix the scale across datasets. Defaults to the largest measurement.
    pub fn maximum(mut self, maximum: f64) -> Self {
        self.maximum = Some(maximum);
        self
    }

    /// Choose rectangular (default) or square cells. Square cells shrink from
    /// the preferred height to fit, then scroll with their column labels.
    pub fn cell_layout(mut self, layout: IntensityGridCellLayout) -> Self {
        self.layout = layout;
        self
    }

    /// Replace the visible per-column labels with ordered group labels. An
    /// empty slice restores individual labels. Inspection uses the full axes.
    pub fn column_groups(mut self, groups: &'a [GridColumnGroup]) -> Self {
        self.column_groups = groups;
        self
    }

    /// Mark positions belonging to the dataset in row-major order. `false`
    /// requires a `None` value and removes that position from inspection and
    /// accessibility. A `true` entry with `None` is still a missing measurement.
    pub fn cell_mask(mut self, mask: &'a [bool]) -> Self {
        self.mask = Some(mask);
        self
    }

    /// Show or hide the row gutter without changing cell descriptions.
    pub fn show_row_labels(mut self, show: bool) -> Self {
        self.show_rows = show;
        self
    }

    /// Show or hide the column axis, including group labels.
    pub fn show_column_labels(mut self, show: bool) -> Self {
        self.show_columns = show;
        self
    }

    /// Show or hide the intensity scale below the field.
    pub fn show_legend(mut self, show: bool) -> Self {
        self.show_legend = show;
        self
    }

    /// Preferred height of each row in logical dp. Must be finite and positive.
    /// Rows grow to fit scaled labels and the grid's minimum interactive size.
    pub fn row_height(mut self, dp: f32) -> Self {
        self.row_height = dp;
        self
    }

    /// Override the accent for both the cells and their legend.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Format exact measurements and the default legend endpoints.
    pub fn format_value(mut self, format: impl Fn(f64) -> String + 'a) -> Self {
        self.format_value = Box::new(format);
        self
    }

    /// Localize the inspection line and default accessible cell name. Receives the
    /// full row and column names and the formatted value with unit or missing text.
    pub fn format_cell(mut self, format: impl Fn(&str, &str, &str) -> String + 'a) -> Self {
        let (rows, columns) = (self.rows, self.columns);
        self.format_cell =
            Box::new(move |r, c, value| format(&rows[r].label, &columns[c].label, value));
        self
    }

    /// Like [`Self::format_cell`], using zero-based row and column indices
    /// to look up a date or other per-cell name. Skips masked positions.
    pub fn format_cell_at(mut self, format: impl Fn(usize, usize, &str) -> String + 'a) -> Self {
        self.format_cell = Box::new(format);
        self
    }

    /// Override the accessible cell name when the visible text is abbreviated.
    /// Receives full row and column names and the original optional measurement.
    pub fn format_accessible(
        mut self,
        format: impl Fn(&str, &str, Option<f64>) -> String + 'a,
    ) -> Self {
        self.format_accessible = Some(Box::new(format));
        self
    }

    /// Replace the legend endpoint text. A zero-only scale shows just `zero`.
    pub fn legend_labels(mut self, zero: impl Into<String>, maximum: impl Into<String>) -> Self {
        self.legend_labels = Some((zero.into(), maximum.into()));
        self
    }

    /// Localized status for an explicit `None` observation.
    pub fn missing_text(mut self, text: impl Into<String>) -> Self {
        self.missing_text = text.into();
        self
    }

    /// Localized message for an empty axis.
    pub fn empty_text(mut self, text: impl Into<String>) -> Self {
        self.empty_text = text.into();
        self
    }

    /// Validate and build the grid with the active theme, text scale and direction.
    pub fn view_with_state<S: 'static>(
        self,
        cx: &mut Cx<S>,
        state: &IntensityGridState,
    ) -> Result<El, IntensityGridError> {
        let maximum = self.validate()?;
        let theme = ThemeValues::current(cx);
        let colors = &theme.color_scheme;
        let host = &state.0.host;
        let view = View::new(cx, &theme, host);
        host.card.provide(
            cx,
            colors.surface_container_low,
            Some(colors.on_surface),
            0.,
            |cx, bg| self.build(cx, state, &view, bg, maximum),
        )
    }

    fn validate(&self) -> Result<f64, IntensityGridError> {
        use IntensityGridError::*;
        if !self.row_height.is_finite() || self.row_height <= 0. {
            return Err(InvalidGeometry);
        }
        if self.rows.len().checked_mul(self.columns.len()) != Some(self.values.len()) {
            return Err(CellCount);
        }
        if let Some(mask) = self.mask
            && (mask.len() != self.values.len()
                || mask
                    .iter()
                    .zip(self.values)
                    .any(|(&inside, value)| !inside && value.is_some()))
        {
            return Err(InvalidCellMask);
        }
        let mut previous = None;
        for group in self.column_groups {
            if group.start >= self.columns.len() || previous.is_some_and(|i| i >= group.start) {
                return Err(InvalidColumnGroup);
            }
            if group.label.trim().is_empty() {
                return Err(InvalidLabel);
            }
            previous = Some(group.start);
        }
        for labels in [self.rows, self.columns] {
            let mut keys = HashSet::new();
            for label in labels {
                if !label.valid() {
                    return Err(InvalidLabel);
                }
                if !keys.insert(&label.key) {
                    return Err(DuplicateKey);
                }
            }
        }
        if [&self.title, &self.empty_text, &self.missing_text]
            .into_iter()
            .chain(&self.summary)
            .chain(&self.supporting_text)
            .any(|s| s.trim().is_empty())
        {
            return Err(InvalidLabel);
        }
        let mut largest = 0_f64;
        for &value in self.values.iter().flatten() {
            if !value.is_finite() || value < 0. {
                return Err(InvalidValue);
            }
            largest = largest.max(value);
        }
        if self
            .maximum
            .is_some_and(|v| !v.is_finite() || v <= 0. || v < largest)
        {
            return Err(InvalidMaximum);
        }
        Ok(self.maximum.unwrap_or(largest))
    }

    fn levels(&self, maximum: f64) -> Vec<Option<f32>> {
        self.values
            .iter()
            .map(|entry| {
                entry.map(|value| {
                    if value == 0. {
                        0.
                    } else {
                        // Divide first to keep even a maximum of f64::MAX representable.
                        (4. * (value / maximum)).ceil().clamp(1., 4.) as f32
                    }
                })
            })
            .collect()
    }
}

#[derive(PartialEq)]
struct Style {
    shape: Shape,
    base: Color,
    accent: Color,
}

impl Style {
    fn new(theme: &ThemeValues, color: Option<Color>) -> Result<Self, IntensityGridError> {
        let accent = color.unwrap_or_else(|| IntensityGridDefaults::color(&theme.color_scheme));
        let base = IntensityGridDefaults::zero_color(&theme.color_scheme);
        if [accent, base]
            .iter()
            .any(|c| ![c.r, c.g, c.b].into_iter().all(f32::is_finite) || !(0.0..=1.).contains(&c.a))
        {
            return Err(IntensityGridError::InvalidGeometry);
        }
        Ok(Self {
            shape: IntensityGridDefaults::cell_shape(&theme.shapes),
            base,
            accent,
        })
    }

    fn color(&self, level: f32) -> Color {
        material_composite_over(self.accent, self.accent.a * (level / 4.), self.base)
    }
}
