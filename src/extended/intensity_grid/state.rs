// SPDX-License-Identifier: Apache-2.0

use std::cell::RefCell;
use std::rc::Rc;

use rune::{Live, Provided, Shape as Buffer, Tx};

use super::inspection::{Inspection, Position};
use super::layout::{Bounds, Measurement};
use super::{IntensityGrid, IntensityGridError, Style};
use crate::extended::visualization::motion::{Clock, Transition, mix};
use crate::extended::visualization::{Host, paint};
use crate::{MotionRole, MotionScheme, ScrollViewport, SurfaceScope};

/// Retain one state per mounted grid and window. Clones share the same state.
#[derive(Clone)]
pub struct IntensityGridState(pub(super) Rc<Inner>);

pub(super) struct Inner {
    pub host: Host,
    pub change: SurfaceScope,
    pub viewport: ScrollViewport,
    pub scene: RefCell<Option<Scene>>,
    pub ring: Live<[f32; 4]>,
    pub opacity: Live<f32>,
}

impl Default for IntensityGridState {
    fn default() -> Self {
        Self(Rc::new(Inner {
            host: Host::default(),
            change: SurfaceScope::new(),
            viewport: ScrollViewport::new(),
            scene: RefCell::default(),
            ring: Live::new([0.; 4]),
            opacity: Live::new(0.),
        }))
    }
}

impl IntensityGridState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Release the displayed data, inspection and pending motion on removal.
    pub fn clear(&self) {
        self.0.host.clear();
        self.0.scene.take();
        self.0.opacity.set(0.);
    }

    /// Advance visible motion. Live drawing and bindings handle paint-only
    /// updates, so these frames do not request an application rebuild.
    pub fn poll(&self, tx: &mut Tx) -> Result<bool, IntensityGridError> {
        let inner = &self.0;
        if !inner.host.visible(tx) {
            return Ok(false);
        }
        let mut slot = inner.scene.borrow_mut();
        let Some(scene) = slot.as_mut() else {
            return Ok(false);
        };
        if std::mem::take(&mut scene.reveal_pending) && scene.inspection.keyboard() {
            scene.reveal(&inner.host.key, tx);
        }
        let clock = Clock::new(tx, &scene.scheme)?;
        let levels = clock.tween(&scene.levels, tx, |a, b, t| {
            a.iter()
                .zip(b)
                .map(|(x, y)| match (x, y) {
                    (Some(x), Some(y)) => Some(mix(x, y, t)),
                    _ => *y,
                })
                .collect()
        })?;
        let ring = clock.tween(&scene.ring, tx, |a, b, t| {
            std::array::from_fn(|i| mix(&a[i], &b[i], t))
        })?;
        let opacity = clock.tween(&scene.opacity, tx, mix)?;
        // All local samples are valid before the shared readout and grid publish.
        inner.host.poll(tx, &scene.scheme)?;
        let redraw = levels.is_some();
        scene.levels.publish(levels, clock.now);
        scene.ring.publish(ring, clock.now);
        scene.opacity.publish(opacity, clock.now);
        scene.publish(inner, redraw);
        Ok(false)
    }
}

pub(super) struct Scene {
    axes: [Vec<String>; 2],
    pub mask: Option<Vec<bool>>,
    reveal_pending: bool,
    pub bounds: Bounds,
    pub style: Style,
    pub inspection: Inspection,
    pub detail: Option<Position>,
    scheme: Provided<MotionScheme>,
    levels: Transition<Vec<Option<f32>>>,
    ring: Transition<[f32; 4]>,
    opacity: Transition<f32>,
}

impl Scene {
    pub fn row_key(&self, host: &str, r: usize) -> String {
        let row = &self.axes[0][r];
        format!("{host}:row:{}:{row}", row.len())
    }

    pub fn cell_key(&self, row: &str, c: usize) -> String {
        format!("{row}:cell:{}", self.axes[1][c])
    }

    pub fn reveal(&self, host: &str, tx: &mut Tx) {
        if self.bounds.size[0] > self.bounds.viewport {
            let (r, c) = self.inspection.cursor;
            tx.scroll_into_view(self.cell_key(&self.row_key(host, r), c));
        }
    }

    pub fn sync(
        inner: &Inner,
        grid: &IntensityGrid<'_>,
        measurement: &Measurement,
        style: Style,
        target: Vec<Option<f32>>,
        scheme: Provided<MotionScheme>,
        reduced: bool,
    ) {
        let mut slot = inner.scene.borrow_mut();
        let mut redraw;
        let bounds = measurement.bounds;
        let labels = [grid.rows, grid.columns];
        let compatible = slot.as_ref().is_some_and(|scene| {
            scene
                .axes
                .iter()
                .zip(labels)
                .all(|(keys, axis)| keys.iter().eq(axis.iter().map(|label| &label.key)))
        });
        if let Some(scene) = slot.as_mut().filter(|_| compatible) {
            redraw = scene.style != style || scene.bounds != bounds;
            if scene.bounds != bounds {
                scene.reveal_pending = true;
                scene.detail = None;
                scene.opacity = Transition::new(0.);
                scene.ring = Transition::new([0.; 4]);
            }
            scene.bounds = bounds;
            scene.scheme = scheme;
            scene.style = style;
            if scene.levels.target != target {
                // An observation appearing or disappearing is a topology change
                // for that cell only. Never tween it through measured zero.
                for (current, next) in scene.levels.current.iter_mut().zip(&target) {
                    if current.is_some() != next.is_some() {
                        *current = *next;
                        redraw = true;
                    }
                }
                if scene.levels.current == target {
                    scene.levels = Transition::new(target);
                } else {
                    scene.levels.retarget(target, MotionRole::DefaultEffects);
                }
            }
        } else {
            let mut inspection = Inspection::default();
            if let Some(old) = slot.as_ref() {
                inspection = old.inspection;
                inspection.remap(&old.axes, grid);
            }
            *slot = Some(Self {
                axes: labels.map(|axis| axis.iter().map(|label| label.key.clone()).collect()),
                mask: None,
                reveal_pending: true,
                bounds,
                style,
                inspection,
                detail: None,
                scheme,
                levels: Transition::new(target),
                ring: Transition::new([0.; 4]),
                opacity: Transition::new(0.),
            });
            redraw = true;
        }
        let scene = slot.as_mut().expect("nonempty grid");
        if !grid.enabled {
            scene.inspection = Inspection::default();
        }
        if scene.mask.as_deref() != grid.mask {
            scene.mask = grid.mask.map(<[bool]>::to_vec);
            scene.reveal_pending = true;
            scene.detail = None;
            scene.opacity = Transition::new(0.);
        }
        scene.inspection.reconcile(bounds, grid.mask);
        scene.reveal_pending &= scene.inspection.keyboard() && bounds.size[0] > bounds.viewport;
        let selected = scene.inspection.selected();
        if let Some(cell) = selected {
            let rect = measurement.layout.rect(cell);
            if scene.opacity.target == 0. {
                scene.ring = Transition::new(rect);
            } else if scene.ring.target != rect {
                scene.ring.retarget(rect, MotionRole::DefaultSpatial);
            }
            scene.detail = Some(cell);
        }
        let opacity = f32::from(selected.is_some());
        if scene.opacity.target != opacity {
            scene.opacity.retarget(opacity, MotionRole::FastEffects);
        }
        if reduced {
            redraw |= scene.levels.current != scene.levels.target;
            scene.levels.finish();
        }
        if reduced || !grid.enabled {
            scene.ring.finish();
            scene.opacity.finish();
        }
        scene.publish(inner, redraw);
    }

    pub fn pending(&self) -> bool {
        self.reveal_pending
            || self.levels.pending()
            || self.ring.pending()
            || self.opacity.pending()
    }

    fn publish(&self, inner: &Inner, redraw: bool) {
        inner.ring.set(self.ring.current);
        inner.opacity.set(self.opacity.current);
        if redraw {
            inner.host.revision.bump();
        }
    }

    pub fn paint(&self, mut buffer: Buffer, size: [f32; 2], scale: f32) -> Buffer {
        let layout = self.bounds.layout(size, scale);
        let columns = self.bounds.columns;
        for (i, level) in self.levels.current.iter().enumerate() {
            if let Some(level) = level {
                let rect = layout.rect((i / columns, i % columns));
                buffer = paint::mark(
                    buffer,
                    &self.style.shape,
                    rect,
                    self.bounds.direction,
                    self.style.color(*level),
                );
            }
        }
        buffer
    }
}
