use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use rune::{El, IntersectionSpec, Live, LiveRev, Provided, Tx};

use super::{
    StackedBarsError,
    data::Data,
    defaults::{DETAIL_GAP, Style},
    inspection::Inspection,
    layout::{Frame, Layout},
    motion::{Clock, Transition, mix},
};
use crate::{MeasurementToken, MotionError, MotionRole, MotionScheme, SurfaceScope};

/// Retain one state per mounted chart. Clones share the same chart.
#[derive(Clone)]
pub struct StackedBarsState(pub(super) Rc<Inner>);

pub(super) struct Inner {
    pub card: SurfaceScope,
    pub detail: SurfaceScope,
    pub key: String,
    pub data: RefCell<Option<Data>>,
    pub scene: RefCell<Option<Scene>>,
    inspection: RefCell<Inspection>,
    generation: Cell<u64>,
    mount: Cell<u64>,
    visible: Cell<bool>,
    pub revision: LiveRev,
    pub ring: Live<[f32; 4]>,
    pub offset: Live<[f32; 2]>,
    pub opacity: Live<f32>,
    pub rise: Live<[f32; 2]>,
    pub fade: Live<f32>,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Bounds {
    pub size: [f32; 2],
    pub gap: f32,
    pub count: usize,
    pub rtl: bool,
    pub lower: bool,
    pub tip_width: f32,
    pub inline_height: Option<f32>,
}
impl Bounds {
    pub fn layout(self, size: [f32; 2]) -> Layout {
        Layout::new(size, self.count, self.gap, self.rtl, self.lower)
    }
    pub fn validate(self, frame: &Frame, style: &Style) -> Result<(), StackedBarsError> {
        let layout = self.layout(self.size);
        let mut valid = true;
        layout.segments(frame, |_, _, rect| {
            valid &= style.shape.resolve_outline(rect, layout.direction).is_ok();
        });
        if valid {
            Ok(())
        } else {
            Err(StackedBarsError::InvalidGeometry)
        }
    }
    fn overlay(self, frame: &Frame, index: usize) -> [f32; 5] {
        let [x, y, w, h] = self.layout(self.size).ring(frame, index);
        let right = x + w + DETAIL_GAP;
        let left = x - DETAIL_GAP - self.tip_width;
        let end = (self.size[0] - self.tip_width).max(0.);
        let tip = if self.inline_height.is_some() {
            0.
        } else if right <= end {
            right
        } else {
            left.clamp(0., end)
        };
        [x, y, w, h, tip]
    }
}

pub(super) struct Scene {
    pub bounds: Bounds,
    pub style: Style,
    pub bars: Transition<Frame>,
    pub emphasis: Transition<Vec<f32>>,
    pub detail: Option<usize>,
    selected: Option<usize>,
    overlay: Transition<[f32; 5]>,
    opacity: Transition<f32>,
    rise: Transition<f32>,
    fade: Transition<f32>,
    scheme: Provided<MotionScheme>,
    stagger: Duration,
}

impl Scene {
    pub fn new(bounds: Bounds, frame: Frame, style: Style, scheme: Provided<MotionScheme>) -> Self {
        let mut bars = Transition::new(frame.zeroed());
        bars.retarget(frame, MotionRole::SlowSpatial);
        Self {
            bounds,
            style,
            bars,
            emphasis: Transition::new(vec![0.; bounds.count]),
            detail: None,
            selected: None,
            overlay: Transition::new([0.; 5]),
            opacity: Transition::new(0.),
            rise: Transition::new(0.),
            fade: Transition::new(1.),
            scheme,
            stagger: Duration::from_millis(
                (bounds.count.saturating_sub(1) as u64)
                    .saturating_mul(8)
                    .min(144),
            ),
        }
    }

    pub fn update_data(&mut self, target: Frame, compatible: bool, total_changed: bool) {
        if !compatible || target != self.bars.target {
            if !compatible {
                self.bars = Transition::new(target.zeroed());
                self.detail = None;
            }
            self.bars.retarget(target, MotionRole::DefaultSpatial);
            self.stagger = Duration::ZERO;
        }
        if total_changed {
            self.rise = Transition::new(MeasurementToken::Space100.dp());
            self.rise.retarget(0., MotionRole::FastSpatial);
            self.fade = Transition::new(0.);
            self.fade.retarget(1., MotionRole::FastEffects);
        }
    }

    // Color-only updates repaint even when every motion track is at rest.
    pub fn update_style(
        &mut self,
        bounds: Bounds,
        style: Style,
        scheme: Provided<MotionScheme>,
    ) -> bool {
        let redraw =
            self.style != style || self.bounds.layout(bounds.size) != bounds.layout(bounds.size);
        self.style = style;
        self.scheme = scheme;
        if bounds.count != self.bounds.count {
            self.emphasis = Transition::new(vec![0.; bounds.count]);
        }
        if self.bounds != bounds {
            self.detail = None;
        }
        self.bounds = bounds;
        redraw
    }

    pub fn select(&mut self, index: Option<usize>, reduced: bool) -> bool {
        let dim = (0..self.bounds.count)
            .map(|i| f32::from(index.is_some_and(|j| j != i)))
            .collect::<Vec<_>>();
        if self.emphasis.target != dim {
            self.emphasis.retarget(dim, MotionRole::FastEffects);
        }
        let alpha = f32::from(index.is_some());
        if alpha != self.opacity.target {
            self.opacity.retarget(alpha, MotionRole::FastEffects);
        }
        if let Some(i) = index {
            let next = self.bounds.overlay(&self.bars.target, i);
            if self.detail.is_none() || self.selected.is_none() {
                self.overlay = Transition::new(next)
            } else if next != self.overlay.target {
                self.overlay.retarget(next, MotionRole::DefaultSpatial)
            }
            self.detail = Some(i);
        }
        self.selected = index;
        if reduced {
            let redraw = self.bars.current != self.bars.target
                || self.emphasis.current != self.emphasis.target;
            self.bars.finish();
            self.emphasis.finish();
            self.overlay.finish();
            self.opacity.finish();
            self.rise.finish();
            self.fade.finish();
            return redraw;
        }
        false
    }

    pub fn ring_corners(&self) -> [f32; 4] {
        let [_, _, w, h, _] = self.overlay.target;
        // Rune's live border supports native corners only. For path shapes
        // the focus outline follows the rectangular inspection bounds.
        self.style
            .shape
            .rune_element_corners([w, h])
            .unwrap_or_default()
    }

    fn pending(&self) -> bool {
        self.bars.pending()
            || self.emphasis.pending()
            || self.overlay.pending()
            || self.opacity.pending()
            || self.rise.pending()
            || self.fade.pending()
    }
    pub fn publish(&self, inner: &Inner) {
        let [x, y, w, h, tip] = self.overlay.current;
        inner.ring.set([x, y, w, h]);
        inner.offset.set([
            if self.bounds.inline_height.is_some() {
                0.
            } else {
                tip
            },
            0.,
        ]);
        inner.opacity.set(self.opacity.current);
        inner.rise.set([0., self.rise.current]);
        inner.fade.set(self.fade.current);
    }
}

impl Default for StackedBarsState {
    fn default() -> Self {
        Self::new()
    }
}
impl StackedBarsState {
    pub fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self(Rc::new(Inner {
            card: SurfaceScope::new(),
            detail: SurfaceScope::new(),
            key: format!("stacked-bars-{}", NEXT.fetch_add(1, Ordering::Relaxed)),
            data: RefCell::default(),
            scene: RefCell::default(),
            inspection: RefCell::default(),
            generation: Cell::new(0),
            mount: Cell::new(0),
            visible: Cell::new(false),
            revision: LiveRev::new(),
            ring: Live::new([0.; 4]),
            offset: Live::new([0.; 2]),
            opacity: Live::new(0.),
            rise: Live::new([0.; 2]),
            fade: Live::new(1.),
        }))
    }
    pub(super) fn inspection(&self) -> &RefCell<Inspection> {
        &self.0.inspection
    }
    pub(super) fn pick(&self, x: f32, width: f32) -> Option<usize> {
        let bounds = self.0.scene.borrow().as_ref()?.bounds;
        bounds.layout([width, bounds.size[1]]).pick(x)
    }
    /// Release data and stop pending motion when removing this chart.
    pub fn clear(&self) {
        self.0.mount.set(self.0.mount.get().wrapping_add(1));
        self.0.visible.set(false);
        self.0.data.take();
        self.0.scene.take();
        self.0.inspection.take();
        self.0
            .generation
            .set(self.0.generation.get().wrapping_add(1));
    }
    pub(super) fn attach(&self, mut card: El) -> El {
        let generation = self.0.generation.get().wrapping_add(1);
        self.0.generation.set(generation);
        if self.0.visible.get() && self.0.scene.borrow().as_ref().is_some_and(Scene::pending) {
            card = card.child(crate::motion::poll_after_build());
        }
        let state = self.clone();
        let mounted = self.clone();
        // A reset can leave the card at the same layout path. Remount its
        // observer so an already visible chart receives a fresh first entry.
        card.key(format!("{}-card-{}", self.0.key, self.0.mount.get()))
            .on_intersection_any(IntersectionSpec::new(), move |entry, tx| {
                tx.live_only();
                state.0.visible.set(entry.is_intersecting);
                if entry.is_intersecting {
                    tx.request_poll();
                }
            })
            .on_unmount_any(move |tx| {
                tx.live_only();
                if mounted.0.generation.get() == generation {
                    mounted.clear()
                }
            })
    }
    /// Advance live presentation from the app poll hook. Returns whether the view needs rebuilding.
    pub fn poll(&self, tx: &mut Tx) -> Result<bool, StackedBarsError> {
        if !self.0.visible.get() || !tx.window_visible() {
            return Ok(false);
        }
        let mut scene = self.0.scene.borrow_mut();
        let Some(s) = scene.as_mut() else {
            return Ok(false);
        };
        let now = Duration::try_from_secs_f64(tx.t()).map_err(|_| MotionError::InvalidTime)?;
        let clock = Clock {
            now,
            scheme: &s.scheme,
        };
        // Validate every motion lane before committing any presentation change.
        let bars = clock.bars(&s.bars, tx, s.bounds.count, s.stagger)?;
        let dim = clock.tween(&s.emphasis, tx, |a, b, t| {
            a.iter().zip(b).map(|(x, y)| mix(x, y, t)).collect()
        })?;
        let overlay = clock.tween(&s.overlay, tx, |a, b, t| {
            std::array::from_fn(|i| mix(&a[i], &b[i], t))
        })?;
        let alpha = clock.tween(&s.opacity, tx, mix)?;
        let rise = clock.tween(&s.rise, tx, mix)?;
        let fade = clock.tween(&s.fade, tx, mix)?;
        let redraw = bars
            .as_ref()
            .is_some_and(|sample| sample.value != s.bars.current)
            || dim
                .as_ref()
                .is_some_and(|sample| sample.value != s.emphasis.current);
        s.bars.publish(bars, now.saturating_sub(s.stagger));
        s.emphasis.publish(dim, now);
        s.overlay.publish(overlay, now);
        s.opacity.publish(alpha, now);
        s.rise.publish(rise, now);
        s.fade.publish(fade, now);
        if redraw {
            self.0.revision.bump();
        }
        s.publish(&self.0);
        Ok(false)
    }
}
