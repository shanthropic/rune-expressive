// SPDX-License-Identifier: Apache-2.0

use super::defaults::{SWATCH_SIZE, Style};
use super::state::Scene;
use crate::{LayoutDirection, ShapeOutline};
use rune::{Color, El, Shape, el};

pub(super) fn plot(mut buffer: Shape, size: [f32; 2], scene: &Scene) -> Shape {
    let layout = scene.bounds.layout(size);
    if layout.baseline[2] <= 0. || layout.baseline[3] <= 0. {
        return buffer;
    }
    let style = &scene.style;
    buffer = buffer.rect(layout.baseline, style.baseline);
    layout.segments(&scene.bars.current, |column, lane, rect| {
        let color = style.color(lane, scene.emphasis.current[column]);
        buffer = mark(
            std::mem::take(&mut buffer),
            style,
            rect,
            layout.direction,
            color,
        );
    });
    buffer
}

pub(super) fn swatch(style: &Style, lane: usize, direction: LayoutDirection) -> El {
    let rect = [0., 0., SWATCH_SIZE, SWATCH_SIZE];
    let shape = mark(Shape::new(), style, rect, direction, style.color(lane, 0.));
    el().size(SWATCH_SIZE, SWATCH_SIZE)
        .shape(shape)
        .inert()
        .a11y_hidden()
}

fn mark(
    buffer: Shape,
    style: &Style,
    rect: [f32; 4],
    direction: LayoutDirection,
    color: Color,
) -> Shape {
    match style.shape.resolve_outline(rect, direction) {
        Ok(ShapeOutline::Path(path)) => buffer.fill_path(&path, color),
        Ok(ShapeOutline::Rectangle { .. }) => buffer.rect(rect, color),
        Ok(ShapeOutline::RoundedRectangle { radii, .. }) => {
            let half = rect[2].min(rect[3]) * 0.5;
            buffer.rounded_rect_corners(rect, radii.map(|r| r.min(half)), color)
        }
        // Rune's paint callback cannot return an error for transient sizes.
        // The view validates the final segment geometry before publication.
        Err(_) => buffer,
    }
}
