// SPDX-License-Identifier: Apache-2.0

use super::ColumnSeries;
use crate::extended::visualization::paint::{accent, dimmed};
use crate::{ColorScheme, MeasurementToken as Space, Shape, ShapeRole, ThemeValues};
use rune::Color;

/// Column dimensions in logical points and theme-dependent mark colors.
pub struct ColumnChartDefaults;

impl ColumnChartDefaults {
    /// Height available to single values or the upper portion of a stack.
    pub const PLOT_HEIGHT: f32 = 120.;
    pub const GAP: f32 = Space::Space75.dp();
    pub const PLOT_INSET: f32 = Space::Space50.dp();
    pub const SEGMENT_GAP: f32 = Space::Space25.dp();
    pub const BASELINE: f32 = 1.;
    pub const LOWER_HEIGHT: f32 = Space::Space300.dp();
    pub const SHAPE: ShapeRole = ShapeRole::Small;
    pub const SEGMENT_SHAPE: ShapeRole = ShapeRole::ExtraSmall;

    pub fn color(scheme: &ColorScheme) -> Color {
        scheme.primary
    }

    pub fn track_color(scheme: &ColorScheme) -> Color {
        scheme.surface_container_highest
    }

    /// The default accent at a zero-based position in the supplied series.
    pub fn series_color(scheme: &ColorScheme, index: usize) -> Color {
        accent(scheme, index, None)
    }

    pub fn below_color(scheme: &ColorScheme) -> Color {
        scheme.on_surface_variant
    }

    pub fn baseline_color(scheme: &ColorScheme) -> Color {
        scheme.outline_variant
    }
}

pub(super) const DETAIL_INSET: f32 = Space::Space125.dp();
pub(super) const DETAIL_GAP: f32 = Space::Space75.dp();
pub(super) const ROW_GAP: f32 = Space::Space50.dp();
pub(super) const SWATCH_SIZE: f32 = Space::Space125.dp();

/// The plot and its inspection rows use the same lane order, with the
/// independent lower metric immediately after the upper series.
#[derive(PartialEq)]
pub(super) struct Style {
    colors: Vec<Color>,
    pub baseline: Color,
    pub shape: Shape,
    background: Color,
}

impl Style {
    pub fn new(
        theme: &ThemeValues,
        series: &[ColumnSeries],
        background: Color,
        below_color: Option<Color>,
    ) -> Self {
        let scheme = &theme.color_scheme;
        let colors = series
            .iter()
            .enumerate()
            .map(|(i, series)| accent(scheme, i, series.color))
            .chain([below_color.unwrap_or_else(|| ColumnChartDefaults::below_color(scheme))])
            .collect();
        Self {
            colors,
            baseline: ColumnChartDefaults::baseline_color(scheme),
            shape: theme.shape(ColumnChartDefaults::SEGMENT_SHAPE),
            background,
        }
    }

    pub fn color(&self, lane: usize, dim: f32) -> Color {
        dimmed(self.colors[lane], dim, self.background)
    }
}
