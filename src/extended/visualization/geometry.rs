// SPDX-License-Identifier: Apache-2.0

use crate::{LayoutDirection, MeasurementToken};

/// Equal-width columns. The leading and trailing edges of the plot have the same inset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bands {
    pub width: f32,
    pub pitch: f32,
    start: f32,
    count: usize,
    rtl: bool,
}

impl Bands {
    pub fn new(width: f32, inset: f32, count: usize, gap: f32, rtl: bool) -> Self {
        let start = inset.min(width * 0.5);
        let available = (width - 2. * start).max(0.);
        let gaps = count.saturating_sub(1) as f32;
        let minimum = MeasurementToken::Space50.dp();
        let gap = if count > 1 {
            gap.min(((available - minimum * count as f32) / gaps).max(0.))
        } else {
            0.
        };
        let width = ((available - gap * gaps) / count.max(1) as f32).max(0.);
        Self {
            width,
            pitch: width + gap,
            start,
            count,
            rtl,
        }
    }

    fn mirror(&self, index: usize) -> usize {
        if self.rtl {
            self.count - 1 - index
        } else {
            index
        }
    }

    pub fn left(&self, index: usize) -> f32 {
        self.start + self.mirror(index) as f32 * self.pitch
    }

    pub fn center(&self, index: usize) -> f32 {
        self.left(index) + self.width * 0.5
    }

    /// A scrub can leave the plot; keep reporting the nearest endpoint.
    pub fn pick(&self, x: f32) -> Option<usize> {
        if self.count == 0 || self.pitch <= 0. || !x.is_finite() {
            return None;
        }
        let nearest = ((x - (self.start + self.width * 0.5)) / self.pitch).round() as usize;
        Some(self.mirror(nearest.min(self.count - 1)))
    }
}

/// A field of cells uses the same physical rectangles for painting and hit testing.
/// Quantize gaps and square sides to the device grid when at least one pixel fits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cells {
    count: [usize; 2],
    start: [f32; 2],
    pitch: [f32; 2],
    side: [f32; 2],
    rtl: bool,
}

impl Cells {
    pub fn new(
        size: [f32; 2],
        rows: usize,
        columns: usize,
        gap: f32,
        scale: f32,
        direction: LayoutDirection,
        square: bool,
    ) -> Self {
        let count = [columns, rows];
        let n = count.map(|v| v.max(1) as f32);
        let mut gap = (gap * scale).round();
        for i in 0..2 {
            if n[i] > 1. {
                gap = gap.min(((size[i] * scale - n[i]) / (n[i] - 1.)).floor());
            }
        }
        let gap = gap.max(0.) / scale;
        let mut side = std::array::from_fn(|i| ((size[i] - gap * (n[i] - 1.)) / n[i]).max(0.));
        if square {
            let fit = side[0].min(side[1]);
            let pixels = (fit * scale).floor();
            side = [if pixels >= 1. { pixels / scale } else { fit }; 2];
        }
        Self::position(size, count, side, gap, direction)
    }

    // A scrollable square field measures its side and gap in device pixels
    // before reserving its viewport. Preserve that measurement at paint time.
    pub fn position(
        size: [f32; 2],
        count: [usize; 2],
        side: [f32; 2],
        gap: f32,
        direction: LayoutDirection,
    ) -> Self {
        let n = count.map(|v| v.max(1) as f32);
        let pitch = side.map(|v| v + gap);
        let start = std::array::from_fn(|i| ((size[i] - (pitch[i] * n[i] - gap)) * 0.5).max(0.));
        Self {
            count,
            start,
            pitch,
            side,
            rtl: direction == LayoutDirection::Rtl,
        }
    }

    fn mirror(&self, col: usize) -> usize {
        if self.rtl {
            self.count[0] - 1 - col
        } else {
            col
        }
    }

    pub fn rect(&self, row: usize, column: usize) -> [f32; 4] {
        [
            self.start[0] + self.mirror(column) as f32 * self.pitch[0],
            self.start[1] + row as f32 * self.pitch[1],
            self.side[0],
            self.side[1],
        ]
    }

    pub fn pick(&self, x: f32, y: f32) -> Option<(usize, usize)> {
        let index = |v: f32, i: usize| {
            let offset = v - self.start[i];
            let cell = (offset / self.pitch[i]) as usize;
            (offset >= 0.
                && cell < self.count[i]
                && offset - cell as f32 * self.pitch[i] < self.side[i])
                .then_some(cell)
        };
        Some((index(y, 1)?, self.mirror(index(x, 0)?)))
    }
}
