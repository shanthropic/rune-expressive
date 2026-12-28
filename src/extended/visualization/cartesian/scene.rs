// SPDX-License-Identifier: Apache-2.0

use rune::{Color, El, Provided, Shape as Buffer, Spring, Tx, el};

use super::axes::Layout;
use super::{
    Bounds, ChartPoint, Column, Inner, Inspection, TrendChartError as Error, View, valid_color,
};
use crate::extended::trend_chart::{TrendChartDefaults as Trend, curve};
use crate::extended::visualization::motion::{Clock, Transition, mix};
use crate::extended::visualization::paint::{dimmed, mark};
use crate::{LayoutDirection, MotionError, MotionRole, MotionScheme, Shape};

#[derive(PartialEq)]
pub(super) struct Style {
    color: Color,
    surface: Color,
    outline: Color,
    focus: Color,
    direction: LayoutDirection,
    shape: Shape,
    plot: Plot,
}

#[derive(PartialEq)]
enum Plot {
    Columns { track: Color },
    Trend { area: Color, guide: Color },
}

impl Style {
    pub fn new(view: &View<'_>, surface: Color, color: Option<Color>, trend: bool) -> Self {
        let scheme = &view.theme.color_scheme;
        let (plot, shape, default) = if trend {
            (
                Plot::Trend {
                    area: Trend::area_color(scheme),
                    guide: Trend::guide_color(scheme),
                },
                Trend::MARKER_SHAPE,
                Trend::color(scheme),
            )
        } else {
            (
                Plot::Columns {
                    track: Column::track_color(scheme),
                },
                Column::SHAPE,
                Column::color(scheme),
            )
        };
        Self {
            color: color.unwrap_or(default),
            surface,
            outline: scheme.outline,
            focus: scheme.primary,
            direction: view.direction,
            shape: view.theme.shape(shape),
            plot,
        }
    }

    fn columns(&self) -> bool {
        matches!(self.plot, Plot::Columns { .. })
    }
}

impl Bounds {
    fn column(&self, i: usize, value: f32) -> [f32; 4] {
        let y = self.y(value);
        [
            self.origin + self.bands.left(i),
            y,
            self.bands.width,
            self.bottom - y,
        ]
    }
}

impl Layout {
    pub fn validate(&self, frame: &[Option<f32>], style: &Style) -> Result<(), Error> {
        let valid = match style.plot {
            Plot::Trend { area, guide } => valid_color(area) && valid_color(guide),
            Plot::Columns { track } => valid_color(track) && valid_color(style.outline),
        };
        if !valid
            || ![style.color, style.surface, style.focus]
                .into_iter()
                .all(valid_color)
        {
            return Err(Error::InvalidGeometry);
        }
        let bounds = self.measured();
        if bounds.bottom <= bounds.top || !bounds.bottom.is_finite() || bounds.bands.width <= 0. {
            return Err(Error::InvalidGeometry);
        }
        let check = |rect| {
            style
                .shape
                .resolve_outline(rect, style.direction)
                .map_err(|_| Error::InvalidGeometry)
        };
        for (i, &value) in frame.iter().enumerate() {
            let Some(value) = value else { continue };
            if style.columns() {
                check(bounds.column(i, 1.))?;
                let fill = bounds.column(i, value);
                if fill[3] > 0. {
                    check(fill)?;
                }
            } else {
                let size = Trend::MARKER_SIZE;
                check([
                    bounds.center(i) - size * 0.5,
                    bounds.y(value) - size * 0.5,
                    size,
                    size,
                ])?;
            }
        }
        Ok(())
    }
}

pub(super) struct Target {
    pub layout: Layout,
    pub scheme: Provided<MotionScheme>,
    pub values: Vec<Option<f32>>,
    pub style: Style,
    pub inspection: Inspection,
    pub resting: usize,
    pub selected: usize,
}

pub(super) struct Scene {
    pub keys: Vec<String>,
    pub resting: usize,
    pub layout: Layout,
    style: Style,
    scheme: Provided<MotionScheme>,
    values: Transition<Vec<Option<f32>>>,
    dim: Transition<Vec<f32>>,
    position: Transition<f32>,
    selected: usize,
    keyboard: bool,
}

impl Scene {
    pub fn synchronize(
        retained: &mut Option<Self>,
        points: &[ChartPoint],
        target: Target,
        reduced: bool,
    ) -> bool {
        let Target {
            layout,
            scheme,
            values,
            style,
            inspection,
            resting,
            selected,
        } = target;
        let position = selected as f32;
        let keyboard = inspection.keyboard();
        let dim = if style.columns() {
            (0..points.len())
                .map(|i| f32::from(inspection.index().is_some() && i != selected))
                .collect()
        } else {
            Vec::new()
        };
        // Interpolation requires both the same interval order and the same
        // breaks. A new run must never grow out of an invented observation.
        if let Some(scene) = retained
            && scene.keys.iter().eq(points.iter().map(|p| &p.label.key))
            && scene
                .values
                .target
                .iter()
                .zip(&values)
                .all(|(a, b)| a.is_some() == b.is_some())
        {
            let mut redraw = scene.style != style
                || scene.layout != layout
                || scene.keyboard != keyboard
                || scene.selected != selected;
            scene.layout = layout;
            scene.scheme = scheme;
            scene.style = style;
            scene.keyboard = keyboard;
            scene.selected = selected;
            scene.resting = resting;
            if scene.values.target != values {
                scene.values.retarget(values, MotionRole::DefaultSpatial);
            }
            if scene.position.target != position {
                scene
                    .position
                    .retarget(position, MotionRole::DefaultSpatial);
            }
            if scene.dim.target != dim {
                scene.dim.retarget(dim, MotionRole::FastEffects);
            }
            if reduced {
                redraw |= scene.values.current != scene.values.target
                    || scene.dim.current != scene.dim.target
                    || scene.position.current != scene.position.target;
                scene.values.finish();
                scene.dim.finish();
                scene.position.finish();
            }
            return redraw;
        }
        let values = if retained.is_none()
            && style.columns()
            && !reduced
            && values.iter().flatten().any(|&v| v > 0.)
        {
            let mut entrance = Transition::new(values.iter().map(|v| v.map(|_| 0.)).collect());
            entrance.retarget(values, MotionRole::SlowSpatial);
            entrance
        } else {
            Transition::new(values)
        };
        *retained = Some(Self {
            keys: points.iter().map(|p| p.label.key.clone()).collect(),
            resting,
            layout,
            style,
            scheme,
            values,
            dim: Transition::new(dim),
            position: Transition::new(position),
            selected,
            keyboard,
        });
        true
    }

    pub fn pending(&self) -> bool {
        self.values.pending() || self.position.pending() || self.dim.pending()
    }

    pub fn poll(&mut self, inner: &Inner, tx: &mut Tx) -> Result<(), MotionError> {
        let clock = Clock::new(tx, &self.scheme)?;
        let values = clock.tween(&self.values, tx, |a, b, t| {
            a.iter()
                .zip(b)
                .map(|(&x, &y)| x.zip(y).map(|(x, y)| mix(&x, &y, t).clamp(0., 1.)))
                .collect()
        })?;
        let position = clock.tween(&self.position, tx, mix)?;
        let dim = clock.tween(&self.dim, tx, |a, b, t| {
            a.iter().zip(b).map(|(x, y)| mix(x, y, t)).collect()
        })?;
        inner.host.poll(tx, &self.scheme)?;
        let redraw = values
            .as_ref()
            .is_some_and(|s| s.value != self.values.current)
            || dim.as_ref().is_some_and(|s| s.value != self.dim.current)
            || (!self.style.columns()
                && position
                    .as_ref()
                    .is_some_and(|s| s.value != self.position.current));
        self.values.publish(values, clock.now);
        self.position.publish(position, clock.now);
        self.dim.publish(dim, clock.now);
        self.publish(inner);
        if redraw {
            inner.host.revision.bump();
        }
        Ok(())
    }

    fn ring_rect(&self) -> [f32; 4] {
        let bounds = self.layout.measured();
        let [x, y, w, h] = bounds.column(0, 1.);
        let travel = bounds.bands.pitch * self.position.current;
        let x = if self.layout.rtl {
            x - travel
        } else {
            x + travel
        };
        let pad = Column::PLOT_INSET * 0.5;
        [x - pad, y - pad, w + pad * 2., h + pad * 2.]
    }

    pub fn publish(&self, inner: &Inner) {
        if self.style.columns() {
            inner.ring.set(self.ring_rect());
        }
    }

    pub fn ring(&self, inner: &Inner) -> Option<El> {
        if !self.style.columns() || (self.values.target[self.selected].is_none() && !self.keyboard)
        {
            return None;
        }
        let [_, _, w, h] = self.ring_rect();
        // Rune's border only supports native radii; custom and cut tracks
        // retain their fills and use a rectangular inspection outline.
        let corners = self
            .style
            .shape
            .rune_element_corners([w, h])
            .unwrap_or_default();
        let (width, color) = if self.keyboard {
            (2., self.style.focus)
        } else {
            (1., self.style.outline)
        };
        Some(
            el().absolute(0., 0.)
                .unmirrored()
                .inert()
                .a11y_hidden()
                .motion(Spring::NONE)
                .live_rect(&inner.ring)
                .corners(corners)
                .border(width, color),
        )
    }

    pub fn paint(&self, mut buffer: Buffer, size: [f32; 2]) -> Buffer {
        let bounds = self.layout.bounds(size);
        if bounds.bands.width <= 0. || bounds.bottom <= bounds.top {
            return buffer;
        }
        let style = &self.style;
        match style.plot {
            Plot::Columns { track } => {
                for (i, &value) in self.values.current.iter().enumerate() {
                    let Some(value) = value else { continue };
                    buffer = mark(
                        buffer,
                        &style.shape,
                        bounds.column(i, 1.),
                        style.direction,
                        track,
                    );
                    let fill = bounds.column(i, value);
                    if fill[3] > 0. {
                        let color = dimmed(style.color, self.dim.current[i], style.surface);
                        buffer = mark(buffer, &style.shape, fill, style.direction, color);
                    }
                }
                buffer
            }
            Plot::Trend { area, guide } => curve::Trend {
                values: &self.values.current,
                bounds,
                shape: &style.shape,
                direction: style.direction,
                color: style.color,
                surface: style.surface,
                area,
                guide: if self.keyboard { style.focus } else { guide },
            }
            .paint(buffer, self.position.current, self.selected),
        }
    }
}
