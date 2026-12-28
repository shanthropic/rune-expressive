// Copyright 2023 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Direct manipulation and the independent position and crossfade tracks.

use std::{cell::Cell, rc::Rc, time::Duration};

use rune::{El, PointerButton, ScrollPos, ScrollSource, Tx};

use super::{PullToRefreshDefaults, PullToRefreshError};
use crate::components::loading_indicator::ContainedLoadingIndicator;
use crate::motion::{MotionError, MotionRole, MotionScheme, MotionSpec, ScalarMotion, SpringSpec};

// Animatable<Float>.animateTo uses animation-core's default SpringSpec.
// Only the crossfade follows the theme's DefaultEffects slot.
const POSITION: MotionSpec = MotionSpec::Spring(SpringSpec {
    damping_ratio: 1.0,
    stiffness: 1500.0,
});
const DRAG_MULTIPLIER: f32 = 0.5;

/// One retained gesture and indicator per refresh box. Clones share state.
#[derive(Clone, Default)]
pub struct PullToRefreshState(pub(super) Rc<Inner>);

#[derive(Default)]
pub(super) struct Inner {
    pub data: Cell<Data>,
    pub pull: ContainedLoadingIndicator,
    pub loading: ContainedLoadingIndicator,
    pub loading_mounted: Cell<bool>,
}

#[derive(Clone, Copy, PartialEq)]
struct Crossing {
    frame: u64,
    clock: f64,
}

#[derive(Clone, Copy, PartialEq)]
enum Activity {
    Idle,
    Pulling {
        raw: f32, // unadjusted distance, in logical points
        pending: Option<Crossing>,
    },
    Requested, // allow the callback's next build to choose the destination
    Settling(f32),
}

#[derive(Clone, Copy, Default)]
struct Viewport {
    // Rune initially reports false even on hosts that never send focus events.
    focused: Option<bool>,
    offset_y: f32,
    max_y: f32,
    inherited: f32,
    mouse_origin: Option<f32>,
    mouse_travel: Option<(u64, f32)>,
}

#[derive(Clone, Copy)]
pub(super) struct Data {
    enabled: bool,
    refreshing: Option<bool>,
    threshold: f32,
    reduced: bool,
    effects: MotionSpec,
    activity: Activity,
    viewport: Viewport,
    distance: ScalarMotion,
    fade: ScalarMotion,
    pub fraction: f32,
    pub mix: f32,
}

impl Default for Data {
    fn default() -> Self {
        Self {
            enabled: true,
            refreshing: None,
            threshold: PullToRefreshDefaults::POSITIONAL_THRESHOLD_DP,
            reduced: false,
            effects: MotionScheme::expressive().get(MotionRole::DefaultEffects),
            activity: Activity::Idle,
            viewport: Viewport::default(),
            distance: ScalarMotion::Rest(0.0),
            fade: ScalarMotion::Rest(0.0),
            fraction: 0.0,
            mix: 0.0,
        }
    }
}

impl PullToRefreshState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Zero at rest, one at the threshold, up to two during a resisted pull.
    pub fn distance_fraction(&self) -> f32 {
        self.0.data.get().fraction
    }

    /// Whether the indicator's position is settling. The indeterminate shape
    /// cycle and the crossfade do not suppress new pulls on their own.
    pub fn is_animating(&self) -> bool {
        matches!(self.0.data.get().activity, Activity::Settling(_))
    }

    /// Whether releasing the current drag would request a refresh. A viewport
    /// crossing can show full progress while waiting for confirmation.
    pub fn is_armed(&self) -> bool {
        self.0.data.get().armed()
    }

    /// Set a nonnegative fraction immediately, interrupting any current drag
    /// or position animation. Request a rebuild after an external edit.
    pub fn snap_to(&self, fraction: f32) -> Result<(), MotionError> {
        if !fraction.is_finite() || fraction < 0.0 {
            return Err(MotionError::InvalidValue);
        }
        let mut data = self.0.data.get();
        data.snap(fraction);
        self.0.data.set(data);
        Ok(())
    }

    /// Move the indicator without starting work or firing a callback.
    pub fn animate_to_threshold(&self, tx: &mut Tx) {
        self.animate_to(1.0, tx);
    }

    /// Retract the indicator, interrupting a drag or a previous animation.
    pub fn animate_to_hidden(&self, tx: &mut Tx) {
        self.animate_to(0.0, tx);
    }

    fn animate_to(&self, target: f32, tx: &mut Tx) {
        let mut data = self.0.data.get();
        data.activity = Activity::Settling(target);
        self.0.data.set(data);
        tx.request_poll();
    }

    /// Host-owned nested scroll: offer direct upward motion before scrolling
    /// the child. Subtract the signed return value from the available dp.
    pub fn on_pre_scroll(&self, available_y: f32) -> f32 {
        if available_y < 0.0 {
            self.on_post_scroll(available_y)
        } else {
            0.0
        }
    }

    /// Offer direct motion left over after scrolling the child (positive
    /// down). Never feed momentum or programmatic travel. Rebuild on change.
    pub fn on_post_scroll(&self, available_y: f32) -> f32 {
        let mut data = self.0.data.get();
        let Some(before) = data.pull_distance() else {
            return 0.0;
        };
        let sum = before + available_y;
        if !sum.is_finite() {
            return 0.0;
        }
        let after = sum.max(0.0);
        if after != before {
            data.drag(after, None);
            self.0.data.set(data);
        }
        after - before
    }

    /// End a host-owned pull. Returns consumed vertical velocity in dp/s:
    /// a visible pull consumes a downward fling and passes an upward fling
    /// through. Only a release strictly beyond the threshold fires the task.
    pub fn on_pre_fling(
        &self,
        velocity_y: f32,
        tx: &mut Tx,
        on_refresh: impl FnOnce(&mut Tx),
    ) -> f32 {
        let data = self.0.data.get();
        if !velocity_y.is_finite() || !matches!(data.activity, Activity::Pulling { .. }) {
            return 0.0;
        }
        if data.armed() && self.request_refresh(tx) {
            on_refresh(tx);
        } else {
            self.animate_to_hidden(tx);
        }
        velocity_y.max(0.0)
    }

    /// Disarm a drag without requesting work, for example on host cancellation.
    pub fn cancel(&self, tx: &mut Tx) {
        if matches!(self.0.data.get().activity, Activity::Pulling { .. }) {
            self.animate_to_hidden(tx);
        }
    }

    pub(super) fn request_refresh(&self, tx: &mut Tx) -> bool {
        let mut data = self.0.data.get();
        if !data.enabled || data.refreshing == Some(true) || data.activity == Activity::Requested {
            return false;
        }
        data.activity = Activity::Requested;
        self.0.data.set(data);
        tx.request_poll();
        true
    }

    // Corroborate mouse travel when both points are inside the box. Neither
    // observer claims the drag. Rune does not send pointer moves for touch pans
    // and does not populate Tx::pressing in scroll observers.
    pub(super) fn observe_pointer<S: 'static>(&self, root: El) -> El {
        let down = self.clone();
        let moves = self.clone();
        root.on_any_press(move |_: &mut S, button, point, tx| {
            let mut data = down.0.data.get();
            let inside = button == PointerButton::Primary
                && (0.0..=point.w).contains(&point.x)
                && (0.0..=point.h).contains(&point.y);
            // A new down can catch a return before its first report.
            if inside && matches!(data.activity, Activity::Pulling { .. }) {
                data.viewport.rebase(data.threshold);
                data.snap(0.0);
            } else {
                tx.live_only();
            }
            data.viewport.mouse_origin = (inside && !point.touch())
                .then(|| point.window_y + data.viewport.distance_to_top(data.threshold));
            data.viewport.mouse_travel = None;
            down.0.data.set(data);
        })
        .on_pointer_move_any(move |point, tx| {
            tx.live_only();
            let mut data = moves.0.data.get();
            if let Some(origin) = data.viewport.mouse_origin {
                if point.pressing {
                    data.viewport.mouse_travel = Some((tx.frame_id(), point.window_y - origin));
                } else {
                    data.viewport.mouse_origin = None;
                    data.viewport.mouse_travel = None;
                }
                moves.0.data.set(data);
            }
        })
    }

    /// Share Rune's `on_scroll_offset_state` with other components. A return
    /// value of `true` means rebuild. Enable `always_bounce_y(true)`
    /// for short lists and `scroll_mouse_drag(true)` for mouse panning. Forward
    /// every report, including rebounds during settling. Without the box's
    /// mouse observations, a crossing needs another direct report or a held
    /// frame before release. Keep calling [`Self::poll`] while mounted.
    pub fn on_viewport(
        &self,
        pos: ScrollPos,
        tx: &mut Tx,
        on_refresh: impl FnOnce(&mut Tx),
    ) -> bool {
        let old = self.0.data.get();
        let mut data = old;
        let y = pos.offset[1];
        let interrupted = !tx.window_visible()
            || data.viewport.focused == Some(false)
            || !y.is_finite()
            || pos.source == ScrollSource::Programmatic;
        data.viewport.offset_y = if y.is_finite() { y } else { 0.0 };
        data.viewport.max_y = pos.max[1].max(0.0);
        if !interrupted && let Some(before) = old.pull_distance() {
            match pos.source {
                ScrollSource::Direct => {
                    data.viewport_drag(before, tx);
                    self.0.data.set(data);
                    return old.fraction != data.fraction || old.armed() != data.armed();
                }
                ScrollSource::None if y == old.viewport.offset_y && before > 0.0 => {
                    self.0.data.set(data);
                    return false;
                }
                _ => {}
            }
        }
        // Keep following residual stretch even while the indicator settles.
        data.viewport.rebase(data.threshold);
        self.0.data.set(data);
        if interrupted || pos.source == ScrollSource::None {
            self.cancel(tx);
        } else if matches!(
            pos.source,
            ScrollSource::EdgeReturn | ScrollSource::Momentum
        ) {
            self.on_pre_fling(0.0, tx, on_refresh);
            return data.armed();
        }
        false
    }

    /// Advance settling and crossfade on `Tx::t` and poll the live loading
    /// shape. Return the change flag from the application poll hook.
    pub fn poll(&self, tx: &mut Tx) -> Result<bool, PullToRefreshError> {
        let old = self.0.data.get();
        if !tx.window_visible() {
            self.cancel(tx);
            self.0.loading.poll(tx)?;
            return Ok(false);
        }
        let mut next = old;
        // The stateful observer only reports geometry changes, and runs after
        // poll. Allow one complete frame for any rebound to disprove a held
        // crossing, without requiring a slow pull to keep moving.
        if let Activity::Pulling { pending, .. } = &mut next.activity
            && let Some(crossing) = pending
            && crossing.frame != 0
            && tx.frame_id() != 0
        {
            if tx.clock() <= crossing.clock {
                // A zero-duration follow-up cannot advance Rune's rebound.
                crossing.frame = tx.frame_id();
            }
            if tx.frame_id().saturating_sub(crossing.frame) > 1 {
                *pending = None;
            } else {
                tx.wake_after(Duration::ZERO);
            }
        }
        if let Activity::Requested = old.activity {
            // If the callback suppressed its rebuild, give the application a
            // build before starting a return animation on the following poll.
            next.activity = Activity::Settling(0.0);
            self.0.data.set(next);
            tx.wake_after(Duration::ZERO);
            return Ok(true);
        }
        let mut moving = false;
        if next.needs_start() || !matches!(next.fade, ScalarMotion::Rest(_)) || self.is_animating()
        {
            let now = Duration::try_from_secs_f64(tx.t()).map_err(|_| MotionError::InvalidTime)?;
            next.advance(now)?;
            moving = matches!(next.activity, Activity::Settling(_)) || next.fade.running(now);
        }
        self.0.pull.poll(tx)?;
        self.0.loading.poll(tx)?;
        self.0.data.set(next);
        if moving {
            tx.wake_after(Duration::ZERO);
        }
        Ok(next.fraction != old.fraction || next.mix != old.mix || next.armed() != old.armed())
    }

    /// Stop both indicators and discard the gesture and animations on removal.
    pub fn clear(&self) {
        self.0.data.set(Data::default());
        self.0.pull.clear();
        self.0.loading.clear();
        self.0.loading_mounted.set(false);
    }
}

impl Viewport {
    // Rune resumes a caught bottom rebound from its uncompressed pan origin.
    fn distance_to_top(self, threshold: f32) -> f32 {
        let offset = self.offset_y.max(0.0);
        let edge = offset.min(self.max_y);
        edge + unstretch(offset - edge, threshold)
    }

    fn rebase(&mut self, threshold: f32) {
        self.inherited = unstretch((-self.offset_y).max(0.0), threshold);
        self.mouse_origin = None;
        self.mouse_travel = None;
    }
}

impl Data {
    pub(super) fn sync(
        mut self,
        refreshing: bool,
        enabled: bool,
        threshold: f32,
        focused: bool,
        reduced: bool,
        effects: MotionSpec,
    ) -> Result<Self, MotionError> {
        effects.validate()?;
        self.effects = effects;
        self.reduced = reduced;
        self.threshold = threshold;
        self.enabled = enabled;
        if focused || self.viewport.focused.is_some() {
            self.viewport.focused = Some(focused);
        }
        if !enabled || refreshing || self.viewport.focused == Some(false) {
            self.viewport.rebase(threshold);
        }
        let target = f32::from(refreshing);
        match self.refreshing.replace(refreshing) {
            None => {
                self.snap(target);
                self.fade = ScalarMotion::Rest(target);
                self.mix = target;
            }
            Some(old) if old != refreshing || self.activity == Activity::Requested => {
                self.activity = Activity::Settling(target);
            }
            _ => {
                if let Activity::Pulling { raw, pending } = self.activity {
                    if enabled && self.viewport.focused != Some(false) {
                        self.drag(raw, pending);
                    } else {
                        self.activity = Activity::Settling(0.0);
                    }
                }
            }
        }
        if reduced {
            if let Activity::Settling(goal) = self.activity {
                self.snap(goal);
            }
            self.fade = ScalarMotion::Rest(target);
            self.mix = target;
        }
        Ok(self)
    }

    fn pull_distance(self) -> Option<f32> {
        if !self.enabled || self.refreshing == Some(true) {
            return None;
        }
        match self.activity {
            Activity::Idle => Some(0.0),
            Activity::Pulling { raw, .. } => Some(raw),
            Activity::Requested | Activity::Settling(_) => None,
        }
    }

    fn armed(self) -> bool {
        matches!(self.activity, Activity::Pulling { raw, pending: None } if raw * DRAG_MULTIPLIER > self.threshold)
    }

    fn viewport_drag(&mut self, before: f32, tx: &mut Tx) {
        // A caught rebound becomes the next pan's raw origin. Count only
        // fresh travel, reducing the inherited stretch on upward motion.
        let stretch = unstretch((-self.viewport.offset_y).max(0.0), self.threshold);
        if stretch < self.viewport.inherited {
            // A reversal starts counting fresh mouse travel at the new low.
            if let Some(origin) = &mut self.viewport.mouse_origin {
                *origin -= self.viewport.inherited - stretch;
            }
            self.viewport.inherited = stretch;
        }
        let mut raw = stretch - self.viewport.inherited;
        let frame = tx.frame_id();
        let mouse = self
            .viewport
            .mouse_travel
            .take()
            .filter(|&(at, _)| at == frame);
        if let Some((_, dy)) = mouse {
            raw = raw.min(dy.max(0.0));
        }
        if raw == before {
            return;
        }
        // Direct outranks momentum and edge return in the same frame. The
        // last move and lift can include a fling step, so require independent
        // evidence before accepting a new crossing.
        let mut pending = None;
        if raw * DRAG_MULTIPLIER > self.threshold && mouse.is_none() && !self.armed() {
            if let Activity::Pulling {
                pending: Some(crossing),
                ..
            } = self.activity
            {
                // Frame zero is reserved for transactions outside Runtime::frame.
                pending = (crossing.frame == frame && frame != 0).then_some(crossing);
            } else {
                pending = Some(Crossing {
                    frame,
                    clock: tx.clock(),
                });
                tx.request_poll();
            }
        }
        self.drag(raw, pending);
    }

    fn snap(&mut self, fraction: f32) {
        self.fraction = fraction;
        self.distance = ScalarMotion::Rest(fraction);
        self.activity = Activity::Idle;
    }

    fn drag(&mut self, raw: f32, pending: Option<Crossing>) {
        let progress = raw * DRAG_MULTIPLIER / self.threshold;
        let extra = (progress - 1.0).clamp(0.0, 2.0);
        self.snap(progress.min(1.0) + (extra - extra * extra / 4.0));
        if raw > 0.0 {
            self.activity = Activity::Pulling { raw, pending };
        }
    }

    pub(super) fn needs_start(self) -> bool {
        self.fade.target() != f32::from(self.refreshing == Some(true))
            || matches!(self.activity, Activity::Settling(goal) if self.distance.target() != goal || matches!(self.distance, ScalarMotion::Rest(_)))
    }

    fn advance(&mut self, now: Duration) -> Result<(), MotionError> {
        if let Activity::Settling(target) = self.activity {
            self.distance = self
                .distance
                .retarget(target, POSITION, now, self.reduced)?;
            self.fraction = self.distance.sample(now)?.0.max(0.0);
            if !self.distance.running(now) {
                self.snap(target);
            }
        }
        let target = f32::from(self.refreshing == Some(true));
        self.fade = self
            .fade
            .retarget(target, self.effects, now, self.reduced)?;
        self.mix = self.fade.sample(now)?.0.clamp(0.0, 1.0);
        if !self.fade.running(now) {
            self.fade = ScalarMotion::Rest(target);
        }
        Ok(())
    }
}

// ScrollPos exposes elastic displacement, not the remaining input delta.
// Invert Rune 6e57ad7's touch/mouse stretch before applying Material's own
// resistance. Match the framework's 99% ceiling near the asymptote.
fn unstretch(pulled: f32, threshold: f32) -> f32 {
    if pulled == 0.0 {
        return 0.0;
    }
    // ScrollPos narrows Rune's f64 offset to f32. Preserve equality at the
    // trigger so that round-tripping (e.g. 200 dp) cannot arm a strict >.
    let trigger = f64::from(threshold) / f64::from(DRAG_MULTIPLIER);
    let scaled = trigger * 0.55;
    if pulled == (scaled / (1.0 + scaled / 300.0)) as f32 && trigger <= f64::from(f32::MAX) {
        return trigger as f32;
    }
    let stretch = f64::from(pulled).min(300.0 * 0.99);
    (stretch / (0.55 * (1.0 - stretch / 300.0))) as f32
}
