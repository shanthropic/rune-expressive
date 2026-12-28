// SPDX-License-Identifier: Apache-2.0

use super::{ColumnChartDefaults as Defaults, data::Data};
use crate::LayoutDirection;
use crate::extended::visualization::{Bands, paint::insets};

pub(super) fn plot_height(lower: bool) -> f32 {
    2.0 * Defaults::PLOT_INSET
        + Defaults::PLOT_HEIGHT
        + Defaults::BASELINE
        + if lower { Defaults::LOWER_HEIGHT } else { 0.0 }
}

/// Each row contains normalized contributions in stacking order, then the
/// independently scaled lower value. Missing and zero share only their geometry.
#[derive(Clone, PartialEq)]
pub(super) struct Frame {
    stride: usize,
    values: Vec<f32>,
}

impl Frame {
    pub(super) fn new(data: &Data) -> Self {
        let upper = data.totals.iter().copied().fold(0., f64::max);
        let lower = data
            .bars
            .iter()
            .filter_map(|bar| bar.below)
            .fold(0., f64::max);
        let normalize = |value: f64, max: f64| if max > 0. { (value / max) as f32 } else { 0. };
        let stride = data.bars.first().map_or(1, |bar| bar.values.len() + 1);
        let mut values = Vec::with_capacity(stride * data.bars.len());
        for bar in &data.bars {
            values.extend(bar.values.iter().map(|&v| normalize(v, upper)));
            values.push(normalize(bar.below.unwrap_or_default(), lower));
        }
        Self { stride, values }
    }

    pub(super) fn zeroed(&self) -> Self {
        Self {
            stride: self.stride,
            values: vec![0.; self.values.len()],
        }
    }

    pub(super) fn interpolate(&self, target: &Self, progress: &[f32]) -> Self {
        debug_assert_eq!(self.stride, target.stride);
        let mut result = target.clone();
        for (index, row) in result.values.chunks_exact_mut(target.stride).enumerate() {
            // Constrain spatial overshoot to keep both scales inside the plot.
            let t = progress[index].clamp(0., 1.);
            if t == 1. {
                continue;
            }
            for (lane, value) in row.iter_mut().enumerate() {
                let from = self
                    .values
                    .get(index * self.stride + lane)
                    .copied()
                    .unwrap_or_default();
                *value = from * (1. - t) + *value * t;
            }
        }
        result
    }

    fn column(&self, index: usize) -> (&[f32], f32) {
        let start = index * self.stride;
        // The new layout can paint before the first sample of a longer period.
        if start >= self.values.len() {
            return (&[], 0.);
        }
        let split = start + self.stride - 1;
        (&self.values[start..split], self.values[split])
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Layout {
    count: usize,
    bands: Bands,
    upper: f32,
    lower: f32,
    pub(super) baseline: [f32; 4],
    pub(super) direction: LayoutDirection,
}

impl Layout {
    pub(super) fn new([w, h]: [f32; 2], count: usize, gap: f32, rtl: bool, lower: bool) -> Self {
        let bands = Bands::new(w, Defaults::PLOT_INSET, count, gap, rtl);
        let x = Defaults::PLOT_INSET.min(w * 0.5);
        let y = Defaults::PLOT_INSET.min(h * 0.5);
        let available = (w - 2. * x).max(0.);
        let height = (h - 2. * y).max(0.);
        let line = height.min(Defaults::BASELINE);
        let lower = if lower {
            (height - line) * Defaults::LOWER_HEIGHT
                / (Defaults::PLOT_HEIGHT + Defaults::LOWER_HEIGHT)
        } else {
            0.
        };
        let upper = height - line - lower;
        Self {
            count,
            bands,
            upper,
            lower,
            baseline: [x, y + upper, available, line],
            direction: if rtl {
                LayoutDirection::Rtl
            } else {
                LayoutDirection::Ltr
            },
        }
    }

    pub(super) fn pick(&self, x: f32) -> Option<usize> {
        self.bands.pick(x)
    }

    fn bounds(&self, frame: &Frame, index: usize) -> [f32; 4] {
        let (values, below) = frame.column(index);
        let x = self.bands.left(index);
        let top = self.baseline[1] - self.upper * values.iter().sum::<f32>().min(1.);
        let bottom = self.baseline[1] + self.baseline[3] + below * self.lower;
        [x, top, self.bands.width, bottom - top]
    }

    pub(super) fn ring(&self, frame: &Frame, index: usize) -> [f32; 4] {
        let [x, y, w, h] = self.bounds(frame, index);
        let dx = self.baseline[0].min(3.);
        let dy = (self.baseline[1] - self.upper).min(3.);
        [x - dx, y - dy, w + 2. * dx, h + 2. * dy]
    }

    /// Emit upper rectangles followed by the lower rectangle (lane = series count).
    pub(super) fn segments(&self, frame: &Frame, mut draw: impl FnMut(usize, usize, [f32; 4])) {
        if self.bands.width <= 0. {
            return;
        }
        for index in 0..self.count {
            let (values, below) = frame.column(index);
            let [x, top, width, _] = self.bounds(frame, index);
            let mut bottom = self.baseline[1];
            for (lane, &fraction) in values.iter().enumerate() {
                let next = (bottom - fraction * self.upper).max(top);
                let [above, below] = insets(
                    bottom - next,
                    next - top,
                    self.baseline[1] - bottom,
                    Defaults::SEGMENT_GAP,
                );
                let y = next + above;
                let height = bottom - below - y;
                if height > 0. {
                    draw(index, lane, [x, y, width, height]);
                }
                bottom = next;
            }
            let height = below * self.lower;
            if height > 0. {
                draw(
                    index,
                    values.len(),
                    [x, self.baseline[1] + self.baseline[3], width, height],
                );
            }
        }
    }
}
