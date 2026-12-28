// SPDX-License-Identifier: Apache-2.0

use rune::{Color, LineCap, Path, Shape as Buffer, ShapeGradient, StrokeStyle};

use super::TrendChartDefaults as Defaults;
use crate::extended::visualization::{cartesian::Bounds, paint::mark};
use crate::{LayoutDirection, MeasurementToken as Space, Shape};

pub(in crate::extended) struct Trend<'a> {
    pub values: &'a [Option<f32>],
    pub bounds: Bounds,
    pub shape: &'a Shape,
    pub direction: LayoutDirection,
    pub color: Color,
    pub surface: Color,
    pub area: Color,
    pub guide: Color,
}

// Equal spacing makes the harmonic mean of adjacent secants a monotone
// derivative. Flat intervals and reversals share a horizontal tangent.
fn tangent(left: f32, right: f32) -> f32 {
    if left == 0. || right == 0. || left.signum() != right.signum() {
        0.
    } else {
        2. * left * right / (left + right)
    }
}

impl Trend<'_> {
    fn marker(&self, buffer: Buffer, x: f32, y: f32, selected: bool) -> Buffer {
        let dot = |buffer, size: f32, color| {
            mark(
                buffer,
                self.shape,
                [x - size * 0.5, y - size * 0.5, size, size],
                self.direction,
                color,
            )
        };
        let size = Defaults::MARKER_SIZE;
        let buffer = if selected {
            dot(buffer, size + 2. * Defaults::LINE_WIDTH, self.surface)
        } else {
            buffer
        };
        dot(buffer, size, self.color)
    }

    fn controls(&self, i: usize, a: f32, b: f32) -> [f32; 2] {
        let slope = b - a;
        let left = i.checked_sub(1).and_then(|j| self.values[j]);
        let right = self.values.get(i + 2).copied().flatten();
        let start = left.map_or(slope, |v| tangent(a - v, slope));
        let end = right.map_or(slope, |v| tangent(slope, v - b));
        let range = |v: f32| v.clamp(a.min(b), a.max(b));
        [range(a + start / 3.), range(b - end / 3.)]
    }

    fn run(&self, buffer: Buffer, start: usize, end: usize) -> Buffer {
        let x = |i| self.bounds.center(i);
        let y = |v| self.bounds.y(v);
        let value = |i: usize| self.values[i].expect("measured run");
        if start == end {
            return self.marker(buffer, x(start), y(value(start)), false);
        }
        let mut path = Path::new().move_to([x(start), y(value(start))]);
        if end == start + 1 {
            path = path.line_to([x(end), y(value(end))]);
        } else {
            for i in start..end {
                let [first, second] = self.controls(i, value(i), value(i + 1));
                let step = (x(i + 1) - x(i)) / 3.;
                path = path.cubic_to(
                    [x(i) + step, y(first)],
                    [x(i + 1) - step, y(second)],
                    [x(i + 1), y(value(i + 1))],
                );
            }
        }
        let zero = self.bounds.bottom;
        let fill = path
            .clone()
            .line_to([x(end), zero])
            .line_to([x(start), zero])
            .close();
        let gradient = ShapeGradient::linear(
            [0., self.bounds.top],
            [0., zero],
            [(0., self.area), (1., Color { a: 0., ..self.area })],
        );
        buffer.fill_path_gradient(&fill, gradient).stroke_path(
            &path,
            Defaults::LINE_WIDTH,
            LineCap::Round,
            self.color,
        )
    }

    fn sample(&self, i: usize, t: f32) -> Option<f32> {
        let a = self.values[i]?;
        if t == 0. {
            return Some(a);
        }
        let b = self.values.get(i + 1).copied().flatten()?;
        // The cubic's horizontal controls are at thirds, so its parameter
        // equals the fractional distance between the two interval centers.
        let [c, d] = self.controls(i, a, b);
        let s = 1. - t;
        Some(
            (s * s * s * a + 3. * s * s * t * c + 3. * s * t * t * d + t * t * t * b)
                .clamp(a.min(b), a.max(b)),
        )
    }

    pub fn paint(&self, mut buffer: Buffer, position: f32, selected: usize) -> Buffer {
        let mut i = 0;
        while i < self.values.len() {
            if self.values[i].is_some() {
                let start = i;
                while self.values.get(i + 1).is_some_and(Option::is_some) {
                    i += 1;
                }
                buffer = self.run(buffer, start, i);
            }
            i += 1;
        }
        let last = self.values.len() - 1;
        let index = (position as usize).min(last);
        let t = if index < last { position.fract() } else { 0. };
        let from = self.bounds.center(index);
        let to = self.bounds.center((index + 1).min(last));
        let x = from + (to - from) * t;
        let dash = Space::Space50.dp();
        buffer = buffer.stroke_styled(
            vec![[x, self.bounds.top], [x, self.bounds.bottom]],
            false,
            Defaults::GUIDE_WIDTH,
            StrokeStyle::new().with_dash_array([dash, dash]),
            self.guide,
        );
        if self.values[selected].is_some()
            && let Some(value) = self.sample(index, t)
        {
            buffer = self.marker(buffer, x, self.bounds.y(value), true);
        }
        buffer
    }
}
