// SPDX-License-Identifier: Apache-2.0

use super::StackedSeries;
use crate::color::material_composite_over;
use crate::{MaterialValue, MeasurementToken as Space, Shape, ShapeRole, ThemeValues};
use rune::Color;

pub(super) const CARD_INSET: f32 = Space::Space200.dp();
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
        series: &[StackedSeries],
        background: Color,
        below_color: Option<Color>,
    ) -> Self {
        let scheme = &theme.color_scheme;
        let accents = [scheme.primary, scheme.secondary, scheme.tertiary];
        let colors = series
            .iter()
            .zip(accents.into_iter().cycle())
            .map(|(series, default)| series.color.unwrap_or(default))
            .chain([below_color.unwrap_or(scheme.on_surface_variant)])
            .collect();
        Self {
            colors,
            baseline: scheme.outline_variant,
            shape: theme.shape(ShapeRole::ExtraSmall),
            background,
        }
    }

    pub fn color(&self, lane: usize, dim: f32) -> Color {
        let color = self.colors[lane];
        if dim <= 0.0 {
            return color;
        }
        let subdued = material_composite_over(color, color.a * 0.32, self.background);
        if dim >= 1.0 {
            return subdued;
        }
        let from = color.to_vector();
        let to = subdued.to_vector();
        Color::from_vector(std::array::from_fn(|i| from[i] + (to[i] - from[i]) * dim))
    }
}
