// SPDX-License-Identifier: Apache-2.0

use rune::text::{RichLayoutOptions, measure_with};
use rune::{Cx, Direction, LineHeightMode, TextStyle};

use super::{
    IntensityGrid, IntensityGridCellLayout, IntensityGridDefaults as Defaults,
    IntensityGridError as Error, Style,
};
use crate::extended::visualization::{Cells, View};
use crate::layout::MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP as MIN_TARGET;
use crate::{LayoutDirection, MeasurementToken as Space, TextStyleScope, TypographyRole as Role};

pub(super) const LABEL_GAP: f32 = Space::Space100.dp();
pub(super) const SWATCH: f32 = Space::Space150.dp();

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Bounds {
    pub size: [f32; 2],
    pub viewport: f32,
    square: Option<(f32, f32)>,
    pub direction: LayoutDirection,
    pub scale: f32,
    pub gutter: f32,
    pub rows: usize,
    pub columns: usize,
}

impl Bounds {
    pub fn layout(self, [width, height]: [f32; 2], scale: f32) -> Layout {
        let gutter = self.gutter.min(width);
        let size = [width - gutter, height];
        Layout {
            left: if self.direction == LayoutDirection::Ltr {
                gutter
            } else {
                0.
            },
            cells: match self.square {
                Some((side, gap)) => Cells::position(
                    size,
                    [self.columns, self.rows],
                    [side; 2],
                    gap,
                    self.direction,
                ),
                None => Cells::new(
                    size,
                    self.rows,
                    self.columns,
                    Defaults::GAP_DP,
                    scale,
                    self.direction,
                    false,
                ),
            },
        }
    }
}

/// Rune mirrors the label gutter. The paint callback, input and absolute
/// overlays use physical coordinates, so they share this single translation.
pub(super) struct Layout {
    left: f32,
    cells: Cells,
}

impl Layout {
    pub fn rect(&self, (row, column): (usize, usize)) -> [f32; 4] {
        let [x, y, w, h] = self.cells.rect(row, column);
        [x + self.left, y, w, h]
    }

    pub fn pick(&self, x: f32, y: f32) -> Option<(usize, usize)> {
        self.cells.pick(x - self.left, y)
    }
}

pub(super) struct Measurement {
    pub bounds: Bounds,
    pub layout: Layout,
    pub column_labels: Vec<(String, f32, f32)>,
    pub axis_height: f32,
    pub details: Vec<Detail>,
    pub detail_height: f32,
}

pub(super) struct Detail {
    pub text: String,
    pub accessible: Option<String>,
}

struct Fonts {
    axis: TextStyle,
    detail: TextStyle,
    options: RichLayoutOptions,
}

impl Fonts {
    fn new<S: 'static>(cx: &Cx<S>, view: &View<'_>) -> Result<Self, Error> {
        let font = |role| {
            let style = view.theme.text_style(role);
            TextStyleScope::current(cx)
                .merge(style.as_override())
                .resolve_scaled_font(style.font, cx.system_text_scale(), cx.env().scale)
                .map_err(|_| Error::TextLayout)
        };
        let direction = match view.direction {
            LayoutDirection::Ltr => Direction::Ltr,
            LayoutDirection::Rtl => Direction::Rtl,
        };
        Ok(Self {
            axis: font(Role::LabelSmall)?,
            detail: font(Role::LabelMediumEmphasized)?,
            options: RichLayoutOptions::new()
                .line_height_mode(LineHeightMode::Absolute)
                .direction(direction)
                .wrap_anywhere(),
        })
    }

    fn measure(
        &self,
        text: &str,
        font: TextStyle,
        limit: Option<f32>,
    ) -> Result<(f32, f32), Error> {
        let (w, h) = measure_with(text, &[], font, limit, self.options);
        if !w.is_finite() || !h.is_finite() {
            return Err(Error::TextLayout);
        }
        Ok((w.ceil(), h.ceil()))
    }
}

impl Measurement {
    pub fn new<S: 'static>(
        cx: &Cx<S>,
        view: &View<'_>,
        grid: &IntensityGrid<'_>,
        style: &Style,
    ) -> Result<Self, Error> {
        let fonts = Fonts::new(cx, view)?;
        let width = view.width(cx);
        let scale = cx.env().scale;
        let rows = grid.rows.len();
        let columns = grid.columns.len();
        // Keep a usable field even when a translation needs several lines.
        let limit = (width / 3.).min(width - LABEL_GAP - MIN_TARGET);
        let mut label_height = 0_f32;
        let mut label_width = 0_f32;
        if grid.show_rows && limit >= fonts.axis.size {
            for label in grid.rows {
                let (w, h) = fonts.measure(label.display(), fonts.axis, Some(limit))?;
                label_width = label_width.max(w.min(limit));
                label_height = label_height.max(h);
            }
        }
        let gutter = if label_width > 0. {
            label_width + LABEL_GAP
        } else {
            0.
        };
        if !width.is_finite() || !scale.is_finite() || scale <= 0. {
            return Err(Error::InvalidGeometry);
        }
        let mut field_width = width;
        let (side, gap, inset) = match grid.layout {
            IntensityGridCellLayout::Fill => {
                (grid.row_height.max(label_height), Defaults::GAP_DP, 0.)
            }
            IntensityGridCellLayout::Square => {
                // The horizontal viewport clips at both edges. Leave room for
                // the outer focus outline even at the first and last dates.
                let inset = Defaults::GAP_DP;
                let available = (width - gutter - 2. * inset) * scale;
                let minimum = Defaults::MIN_SQUARE_DP
                    .min(grid.row_height)
                    .max(label_height);
                let min_side = (minimum * scale).ceil().max(1.);
                // Compress gaps before overflowing. Keep visible separation
                // between neighboring cells even on a dense calendar.
                let mut gap = (Defaults::GAP_DP * scale).round();
                if columns > 1 {
                    let room = (available - min_side * columns as f32) / (columns - 1) as f32;
                    gap = gap
                        .min(room.floor())
                        .max((Space::Space25.dp() * scale).round());
                }
                let gaps = gap * (columns - 1) as f32;
                let fit = ((available - gaps) / columns as f32).floor();
                let side = fit.min((grid.row_height * scale).round()).max(min_side);
                field_width =
                    width.max(gutter + 2. * inset + (side * columns as f32 + gaps) / scale);
                (side / scale, gap / scale, inset)
            }
        };
        let height = (rows as f32 * side + (rows - 1) as f32 * gap + 2. * inset).max(view.minimum);
        if !(field_width * scale).is_finite()
            || !(height * scale).is_finite()
            || !height.is_finite()
        {
            return Err(Error::InvalidGeometry);
        }
        let bounds = Bounds {
            size: [field_width, height],
            viewport: width,
            square: (grid.layout == IntensityGridCellLayout::Square).then_some((side, gap)),
            direction: view.direction,
            scale,
            gutter,
            rows,
            columns,
        };
        let layout = bounds.layout(bounds.size, scale);
        style
            .shape
            .resolve_outline([0., 0., SWATCH, SWATCH], view.direction)
            .map_err(|_| Error::InvalidGeometry)?;

        // Reserve the largest wrapped detail before installing any input.
        let mut details = Vec::with_capacity(grid.values.len());
        let mut detail_height = 0_f32;
        for (index, value) in grid.values.iter().enumerate() {
            if grid.mask.is_some_and(|mask| !mask[index]) {
                details.push(Detail {
                    text: String::new(),
                    accessible: None,
                });
                continue;
            }
            let (r, c) = (index / columns, index % columns);
            let rect = layout.rect((r, c));
            style
                .shape
                .resolve_outline(rect, view.direction)
                .map_err(|_| Error::InvalidGeometry)?;
            let value = match value {
                Some(v) => {
                    let mut text = (grid.format_value)(*v);
                    if text.trim().is_empty() {
                        return Err(Error::InvalidLabel);
                    }
                    if !grid.unit.is_empty() {
                        text.push(' ');
                        text.push_str(&grid.unit);
                    }
                    text
                }
                None => grid.missing_text.clone(),
            };
            let row = &grid.rows[r].label;
            let column = &grid.columns[c].label;
            let text = (grid.format_cell)(r, c, &value);
            let accessible = grid
                .format_accessible
                .as_ref()
                .map(|format| format(row, column, grid.values[index]));
            if text.trim().is_empty() || accessible.as_ref().is_some_and(|s| s.trim().is_empty()) {
                return Err(Error::InvalidLabel);
            }
            let (_, h) = fonts.measure(&text, fonts.detail, Some(width))?;
            detail_height = detail_height.max(h);
            details.push(Detail { text, accessible });
        }
        let mut result = Self {
            bounds,
            layout,
            details,
            detail_height,
            column_labels: Vec::new(),
            axis_height: 0.,
        };
        if grid.show_columns {
            result.fit_columns(grid, &fonts)?;
        }
        Ok(result)
    }

    fn fit_columns(&mut self, grid: &IntensityGrid<'_>, fonts: &Fonts) -> Result<(), Error> {
        let bounds = self.bounds;
        let width = bounds.size[0] - bounds.gutter;
        let mut labels = Vec::with_capacity(bounds.columns);
        let mut widest = 0_f32;
        let grouped = !grid.column_groups.is_empty();
        let count = if grouped {
            grid.column_groups.len()
        } else {
            bounds.columns
        };
        for index in 0..count {
            let (i, label) = if grouped {
                let group = &grid.column_groups[index];
                (group.start, group.label.as_str())
            } else {
                (index, grid.columns[index].display())
            };
            let (w, h) = fonts.measure(label, fonts.axis, None)?;
            let [x, _, cell_width, _] = self.layout.rect((0, i));
            let center = x - self.layout.left + cell_width * 0.5;
            let start = if bounds.direction == LayoutDirection::Ltr {
                center
            } else {
                width - center
            };
            // Group labels align with the leading edge of their first column.
            let offset = if grouped { cell_width } else { w };
            let start = (start - offset * 0.5).clamp(0., (width - w).max(0.));
            labels.push((start, w, h, label));
            if w <= width {
                widest = widest.max(w);
            }
        }

        // Work from logical start, reserving room for the last endpoint.
        // Only text is thinned: cells and semantic indices remain unchanged.
        let last = labels.len() - 1;
        let gap = Defaults::GAP_DP;
        let stride = (((widest + gap) / width * count as f32).ceil() as usize).max(1);
        let mut after = 0.;
        for (i, &(start, w, h, label)) in labels.iter().enumerate() {
            if w > width || start < after {
                continue;
            }
            if i != 0
                && i != last
                && ((!grouped && !i.is_multiple_of(stride))
                    || (labels[last].1 <= width && start + w + gap > labels[last].0))
            {
                continue;
            }
            self.column_labels
                .push((label.to_owned(), bounds.gutter + start, w));
            self.axis_height = self.axis_height.max(h);
            after = start + w + gap;
        }
        Ok(())
    }
}
