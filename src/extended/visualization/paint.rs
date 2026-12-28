// SPDX-License-Identifier: Apache-2.0

use crate::color::material_composite_over;
use crate::{ColorScheme, LayoutDirection, MaterialValue, Shape, ShapeOutline};
use rune::{Color, El, Shape as Buffer, el};

pub fn accent(scheme: &ColorScheme, index: usize, color: Option<Color>) -> Color {
    color.unwrap_or([scheme.primary, scheme.secondary, scheme.tertiary][index % 3])
}

pub fn dimmed(color: Color, dim: f32, background: Color) -> Color {
    if dim <= 0. {
        return color;
    }
    let subdued = material_composite_over(color, color.a * 0.32, background);
    if dim >= 1. {
        return subdued;
    }
    let from = color.to_vector();
    let to = subdued.to_vector();
    Color::from_vector(std::array::from_fn(|i| from[i] + (to[i] - from[i]) * dim))
}

/// Each side contributes up to half a gap. Taper near the ends of a stack and
/// on small positive segments so they do not vanish as neighbors enter or leave.
pub fn insets(span: f32, before: f32, after: f32, gap: f32) -> [f32; 2] {
    let inset = (span * 0.25).min(gap * 0.5);
    [inset.min(before), inset.min(after)]
}

pub fn swatch(shape: &Shape, direction: LayoutDirection, color: Color, size: f32) -> El {
    let fill = mark(Buffer::new(), shape, [0., 0., size, size], direction, color);
    el().size(size, size).shape(fill).inert().a11y_hidden()
}

pub fn mark(
    buffer: Buffer,
    shape: &Shape,
    rect: [f32; 4],
    direction: LayoutDirection,
    color: Color,
) -> Buffer {
    match shape.resolve_outline(rect, direction) {
        Ok(ShapeOutline::Path(path)) => buffer.fill_path(&path, color),
        Ok(ShapeOutline::Rectangle { .. }) => buffer.rect(rect, color),
        Ok(ShapeOutline::RoundedRectangle { radii, .. }) => {
            let half = rect[2].min(rect[3]) * 0.5;
            buffer.rounded_rect_corners(rect, radii.map(|r| r.min(half)), color)
        }
        // Rune's paint callback cannot report an error for transient sizes.
        Err(_) => buffer,
    }
}
