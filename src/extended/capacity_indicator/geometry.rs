// SPDX-License-Identifier: Apache-2.0

use super::{
    CapacityIndicator, CapacityIndicatorDefaults as Defaults, CapacityIndicatorError as Error,
    CapacityIndicatorLayout as Layout,
};
use crate::extended::visualization::{Cells, View, paint};
use crate::{LayoutDirection, Shape};
use rune::{Color, Shape as Buffer};

const ROWS: usize = Defaults::GRID_ROWS;
const COLUMNS: usize = Defaults::GRID_COLUMNS;
const COUNT: usize = COLUMNS * ROWS;
type Rect = [f32; 4];

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Cell {
    owner: usize,
    scale: f32,
}

impl Cell {
    fn rect(self, cells: &Cells, index: usize) -> Rect {
        let [x, y, w, h] = cells.rect(index % ROWS, index / ROWS);
        let offset = w * (1. - self.scale) * 0.5;
        [x + offset, y + offset, w * self.scale, h * self.scale]
    }
}

/// The final owner is always the noninteractive remainder. A full budget
/// leaves that owner an empty interval in either representation.
#[derive(Clone, PartialEq)]
pub(super) enum Frame {
    Linear(Vec<f64>),
    Grid(Vec<Cell>),
}

impl Frame {
    pub fn new(layout: Layout, ends: &[u64], capacity: u64) -> Self {
        let boundaries = ends.iter().copied().chain([capacity]);
        match layout {
            Layout::Linear => {
                Self::Linear(boundaries.map(|b| b as f64 / capacity as f64).collect())
            }
            Layout::Grid => {
                let mut cells = Vec::with_capacity(COUNT);
                let capacity = u128::from(capacity);
                for (owner, b) in boundaries.enumerate() {
                    // Round cumulative endpoints once, never individual widths.
                    let end = (u128::from(b) * COUNT as u128 + capacity / 2) / capacity;
                    cells.resize(end as usize, Cell { owner, scale: 1. });
                }
                Self::Grid(cells)
            }
        }
    }

    pub fn lanes(&self, target: &Self) -> usize {
        match (self, target) {
            (Self::Grid(a), Self::Grid(b)) => a.iter().zip(b).filter(|(a, b)| a != b).count(),
            _ => 1,
        }
    }

    pub fn interpolate(&self, target: &Self, progress: &[f32]) -> Self {
        match (self, target) {
            (Self::Linear(from), Self::Linear(to)) => {
                let t = f64::from(progress[0]);
                Self::Linear(
                    from.iter()
                        .zip(to)
                        .map(|(a, b)| a * (1. - t) + b * t)
                        .collect(),
                )
            }
            (Self::Grid(from), Self::Grid(to)) => {
                let mut samples = progress.iter();
                let mut cells = from.clone();
                for (cell, end) in cells.iter_mut().zip(to) {
                    if cell == end {
                        continue;
                    }
                    let t = *samples.next().expect("one sample per changing cell");
                    // Change owners at zero size. A reversal from a partially
                    // drawn cell can grow directly back to its previous size.
                    if cell.owner == end.owner {
                        cell.scale += (1. - cell.scale) * t;
                    } else if t < 0.5 {
                        cell.scale *= 1. - 2. * t;
                    } else {
                        cell.owner = end.owner;
                        cell.scale = 2. * t - 1.;
                    }
                }
                Self::Grid(cells)
            }
            _ => unreachable!("layout switches replace both endpoints"),
        }
    }
}

#[derive(PartialEq)]
pub(super) struct Style {
    pub layout: Layout,
    colors: Vec<Color>,
    shapes: [Shape; 4],
    background: Color,
    outline: Color,
    focus: Color,
    direction: LayoutDirection,
    gap: f32,
    scale: f32,
}

impl Style {
    pub fn new(
        indicator: &CapacityIndicator<'_>,
        view: &View<'_>,
        background: Color,
        scale: f32,
    ) -> Self {
        let scheme = &view.theme.color_scheme;
        let shapes = &view.theme.shapes;
        let colors = indicator
            .segments
            .iter()
            .enumerate()
            .map(|(i, s)| paint::accent(scheme, i, s.color))
            .chain([Defaults::remainder_color(scheme)])
            .collect();
        Self {
            layout: indicator.layout,
            colors,
            shapes: std::array::from_fn(|i| match indicator.layout {
                Layout::Linear => Defaults::linear_shape(shapes, i & 1 != 0, i & 2 != 0),
                Layout::Grid => Defaults::cell_shape(shapes),
            }),
            background,
            outline: scheme.outline,
            focus: scheme.primary,
            direction: view.direction,
            gap: indicator.gap,
            scale,
        }
    }

    pub fn validate(&self, size: [f32; 2], frame: &Frame) -> Result<(), Error> {
        if self.gap < 0.
            || self.scale <= 0.
            || !self.scale.recip().is_finite()
            || ![size[0], size[1], self.gap]
                .iter()
                .all(|v| (v * self.scale).is_finite())
            || self
                .colors
                .iter()
                .chain([&self.background, &self.outline, &self.focus])
                .any(|c| {
                    ![c.r, c.g, c.b].into_iter().all(f32::is_finite) || !(0.0..=1.).contains(&c.a)
                })
        {
            return Err(Error::InvalidGeometry);
        }
        let mut valid = true;
        self.marks(size, self.scale, frame, |_, shape, rect| {
            valid &= shape.resolve_outline(rect, self.direction).is_ok();
        });
        if valid {
            Ok(())
        } else {
            Err(Error::InvalidGeometry)
        }
    }

    fn cells(&self, size: [f32; 2], scale: f32) -> Cells {
        Cells::new(size, ROWS, COLUMNS, self.gap, scale, self.direction, true)
    }

    pub fn swatch(&self, index: usize, first: bool, last: bool, side: f32) -> rune::El {
        paint::swatch(
            self.shape(first, last),
            self.direction,
            self.colors[index],
            side,
        )
    }

    fn shape(&self, first: bool, last: bool) -> &Shape {
        &self.shapes[usize::from(first) + 2 * usize::from(last)]
    }

    fn marks(
        &self,
        [w, h]: [f32; 2],
        scale: f32,
        frame: &Frame,
        mut visit: impl FnMut(usize, &Shape, Rect),
    ) {
        match frame {
            Frame::Linear(ends) => {
                let height = Defaults::LINEAR_HEIGHT_DP.min(h);
                let mut start = 0.;
                for (owner, &fraction) in ends.iter().enumerate() {
                    let end = (fraction * f64::from(w)) as f32;
                    if end <= start {
                        continue;
                    }
                    let [before, after] = paint::insets(end - start, start, w - end, self.gap);
                    let shape = self.shape(start == 0., end == w);
                    let left = if self.direction == LayoutDirection::Rtl {
                        w - end + after
                    } else {
                        start + before
                    };
                    let width = end - start - before - after;
                    visit(owner, shape, [left, (h - height) * 0.5, width, height]);
                    start = end;
                }
            }
            Frame::Grid(frame) => {
                let cells = self.cells([w, h], scale);
                for (i, cell) in frame.iter().enumerate() {
                    let rect = cell.rect(&cells, i);
                    if rect[2] > 0. {
                        visit(cell.owner, &self.shapes[0], rect);
                    }
                }
            }
        }
    }

    pub fn pick(&self, size: [f32; 2], frame: &Frame, x: f32, y: f32) -> Option<usize> {
        let selected = match frame {
            Frame::Linear(_) => {
                // Extend the 40 dp visual vertically to the full touch target.
                let mut hit = None;
                self.marks(size, self.scale, frame, |owner, _, [left, _, width, _]| {
                    if (left..left + width).contains(&x) && (0.0..size[1]).contains(&y) {
                        hit = Some(owner);
                    }
                });
                hit
            }
            Frame::Grid(frame) => {
                let cells = self.cells(size, self.scale);
                let (row, col) = cells.pick(x, y)?;
                let index = col * ROWS + row;
                let cell = frame[index];
                let [left, top, w, h] = cell.rect(&cells, index);
                ((left..left + w).contains(&x) && (top..top + h).contains(&y)).then_some(cell.owner)
            }
        };
        selected.filter(|&i| i < self.colors.len() - 1)
    }

    pub fn draw(
        &self,
        mut buffer: Buffer,
        size: [f32; 2],
        scale: f32,
        frame: &Frame,
        dim: &[f32],
        selection: Option<(usize, bool)>,
    ) -> Buffer {
        self.marks(size, scale, frame, |owner, shape, mut rect| {
            let color = paint::dimmed(self.colors[owner], dim[owner], self.background);
            let mut fill = |bounds, color| {
                buffer = paint::mark(
                    std::mem::take(&mut buffer),
                    shape,
                    bounds,
                    self.direction,
                    color,
                );
            };
            if let Some((selected, keyboard)) = selection
                && selected == owner
            {
                // Keep the mark's outer bounds stable and separate the ring
                // from the fill even when the accent matches the focus color.
                let stroke = (rect[2].min(rect[3]) / 8.).min(if keyboard { 2. } else { 1. });
                fill(rect, if keyboard { self.focus } else { self.outline });
                rect = inset(rect, stroke);
                fill(rect, self.background);
                rect = inset(rect, stroke.min(1.));
            }
            fill(rect, color);
        });
        buffer
    }
}

fn inset([x, y, w, h]: Rect, amount: f32) -> Rect {
    [x + amount, y + amount, w - 2. * amount, h - 2. * amount]
}
