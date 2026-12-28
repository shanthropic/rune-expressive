// Copyright 2021 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Retained nested scrolling and settling from Material3 1.6.0-alpha03 `AppBar.kt`.
//! Public offsets are in Rune points (dp); decay and snap run in device pixels.

mod fling;
mod input;

use std::{
    cell::RefCell,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

use rune::{Cx, El, ScrollPos, Tx, WakeKey};

use self::fling::Fling;
use self::input::{Gesture, Viewport};
use crate::motion::{MotionError, MotionRole, MotionScheme, MotionSpec, ScalarMotion};
use crate::theme::ThemeValues;

/// Retain one controller per top bar. Clones share offsets, input and motion.
/// Attach it with the bar's `scroll_behavior`, wrap the scrolling content in
/// [`Self::bind_viewport`] and call [`Self::poll`] from the app poll hook.
#[derive(Clone)]
pub struct TopAppBarState(Rc<RefCell<State>>);

/// Retain one controller per flexible bottom bar. Clones share offsets, input
/// and motion. Use [`Self::bind_viewport`] on the content and [`Self::poll`]
/// in the app poll hook. Omit the behavior for touch exploration on hosts
/// where Rune cannot report screen-reader activity.
#[derive(Clone)]
pub struct BottomAppBarState(Rc<RefCell<State>>);

impl TopAppBarState {
    /// Keep the height fixed and track content overlap for the container color.
    pub fn pinned() -> Self {
        Self(State::new(Behavior::Pinned))
    }

    /// Collapse on upward input and expand immediately on downward input.
    pub fn enter_always() -> Self {
        Self(State::new(Behavior::EnterAlways))
    }

    /// Collapse first, then let the child scroll. Expand when downward input
    /// remains after the child reaches its start.
    pub fn exit_until_collapsed() -> Self {
        Self(State::new(Behavior::ExitUntilCollapsed))
    }

    /// Content overlap in `0..=1`, independent of the bar's own drag offset.
    pub fn overlapped_fraction(&self) -> f32 {
        self.0.borrow().overlap()
    }

    /// Chain wheel pre-scroll and read the initial viewport position. Use this
    /// alongside a shared `on_scroll_offset_handler` that calls
    /// [`Self::on_viewport`] on both bars. [`Self::bind_viewport`] already
    /// installs it for a single bar.
    pub fn bind_wheel(&self, viewport: El) -> El {
        input::bind_wheel(&self.0, viewport)
    }
}

impl BottomAppBarState {
    /// Follow the child's consumed scroll in either direction, without
    /// intercepting its input.
    pub fn exit_always() -> Self {
        Self(State::new(Behavior::ExitAlways))
    }

    // FloatingToolbar.kt uses the same consumed-Y behavior and spline decay
    // but a different snap spec and a configurable physical drag axis.
    pub(in crate::components) fn sync_toolbar<S: 'static>(
        &self,
        cx: &Cx<S>,
        range: f32,
        snap: MotionSpec,
    ) -> bool {
        let mut state = self.0.borrow_mut();
        let before = state.visual();
        let hidden = state.fraction() == 1.0;
        state.sync(cx, range);
        state.toolbar = true;
        state.spec = snap;
        if hidden && matches!(state.gesture, Gesture::Idle) {
            state.offset = -state.range;
        }
        // The slots read visibility before their combined size is known.
        // If resizing moved the bar to an endpoint, update focus and portals
        // on the next poll even if no further scroll events arrive.
        state.reported = before;
        state.visual() != before
    }

    pub(in crate::components) fn bind_toolbar_drag(
        &self,
        element: El,
        horizontal: bool,
        reverse: bool,
    ) -> El {
        input::bind_drag_axis(&self.0, element, horizontal, reverse)
    }
}

macro_rules! scroll_api {
    ($name:ident) => {
        impl $name {
            /// Called by the bar each build. Custom layouts supply the full
            /// positive collapse distance in dp, independent of the offset.
            pub fn sync<S: 'static>(&self, cx: &mut Cx<S>, collapse_range_dp: f32) {
                self.0.borrow_mut().sync(cx, collapse_range_dp);
            }

            /// Most negative allowed offset in dp. The bar sets it during layout.
            pub fn height_offset_limit(&self) -> f32 {
                -self.0.borrow().range
            }

            /// Amount added to the expanded height in dp, always nonpositive.
            pub fn height_offset(&self) -> f32 {
                self.0.borrow().offset
            }

            /// Immediately set a clamped offset, interrupting settling and drag.
            /// Nonfinite offsets are ignored. Request a rebuild after external edits.
            pub fn set_height_offset(&self, dp: f32) {
                let mut state = self.0.borrow_mut();
                if dp.is_finite() && state.behavior != Behavior::Pinned {
                    state.gesture = Gesture::Idle;
                    state.motion = Motion::Idle;
                    state.offset = dp.clamp(-state.range, 0.0);
                }
            }

            /// Zero when expanded, one when fully collapsed.
            pub fn collapsed_fraction(&self) -> f32 {
                self.0.borrow().fraction()
            }

            /// Cumulative content travel in dp. Upward motion is negative.
            pub fn content_offset(&self) -> f32 {
                self.0.borrow().content
            }

            /// Restore the content offset independently of the bar's height.
            pub fn set_content_offset(&self, dp: f32) {
                if dp.is_finite() {
                    self.0.borrow_mut().content = dp;
                }
            }

            /// Gate nested scroll input, equivalent to `canScroll`. Direct
            /// dragging of the bar remains available. Rebuild the viewport
            /// after changing this setting to update Rune's wheel routing.
            pub fn set_can_scroll(&self, enabled: bool) {
                self.0.borrow_mut().set_can_scroll(enabled);
            }

            /// Enable or disable the post-release snap (enabled by default).
            pub fn set_snap_enabled(&self, enabled: bool) {
                self.0.borrow_mut().snap = enabled;
            }

            /// Enable or disable spline decay before the snap (enabled by default).
            pub fn set_fling_enabled(&self, enabled: bool) {
                self.0.borrow_mut().fling = enabled;
            }

            /// For a host-owned scroll pipeline, pass the vertical content delta
            /// in dp before scrolling the child (negative up). Subtract the return
            /// value from the offered delta. Material takes the whole vertical
            /// delta when pre-scroll changes the bar, even at a clamped endpoint.
            pub fn on_pre_scroll(&self, available_y: f32) -> f32 {
                self.0.borrow_mut().pre_scroll(available_y)
            }

            /// After the child scrolls, report its consumed delta and the
            /// unconsumed remainder, in dp (negative up). Returns the additional
            /// vertical consumption reported by the Material behavior.
            pub fn on_post_scroll(&self, consumed_y: f32, available_y: f32) -> f32 {
                self.0.borrow_mut().post_scroll(consumed_y, available_y)
            }

            /// End a host-owned nested scroll. Pass the child's leftover vertical
            /// velocity in dp/s, or zero to snap without a fling. Settling runs
            /// asynchronously; Rune has no residual-velocity return channel.
            /// Unrepresentable velocities leave the previous trajectory intact.
            pub fn on_post_fling(&self, available_velocity_y: f32, tx: &mut Tx) {
                let mut state = self.0.borrow_mut();
                let waiting = matches!(state.motion, Motion::Waiting(_));
                if !state.release(available_velocity_y) {
                    return;
                }
                if available_velocity_y > 0.0
                    && (state.behavior != Behavior::ExitAlways
                        || state.offset == 0.0
                        || state.offset == -state.range)
                {
                    state.content = 0.0;
                }
                if waiting {
                    tx.cancel_wake(state.wake_key);
                }
                tx.request_poll();
            }

            /// Attach to a Rune vertical scroll viewport. This uses the one
            /// stateful scroll-offset handler. To share a viewport, forward its
            /// reports to each controller's [`Self::on_viewport`] instead.
            ///
            /// Collapsible top bars chain wheel pre-scroll. Wheel steps accumulate
            /// until the bar reaches its limit. A phased trackpad gesture can snap
            /// on release. Rune reports native movement after consumption and
            /// supplies viewport momentum. The adapter estimates the end of native
            /// movement after 120 ms of inactivity and expands when content returns
            /// to the start, pulls past it or loses its scroll range.
            /// With no range, wheel input passes through and a released bar drag
            /// returns to expanded so a hidden toolbar stays reachable. If
            /// collapsing removed the last overflow, scrolling leaves the bar
            /// expanded until the range exceeds the bar's collapse distance.
            ///
            /// A nonelastic viewport already at the start reports no further
            /// downward touch travel. Scroll away and back, wheel toward the
            /// start, or give the viewport `.focusable(true).keyboard_focus_only()`
            /// and press Home, Page Up or Up while it has focus. For
            /// exact nested consumption use the explicit pre-scroll, post-scroll
            /// and post-fling calls instead.
            pub fn bind_viewport(&self, viewport: El) -> El {
                let state = self.clone();
                let viewport = input::bind_wheel(&self.0, viewport);
                input::bind_keys(&self.0, viewport).on_scroll_offset_handler(move |_, pos, tx| {
                    if state.on_viewport(pos, tx) {
                        tx.instant();
                    } else {
                        tx.live_only();
                    }
                })
            }

            /// Observe one Rune viewport report. Returns whether the bar or its
            /// input bindings need a rebuild. Multiple bars can share one
            /// `on_scroll_offset_handler`. Reports alone cannot detect keys or
            /// wheel input that leaves the viewport at the same position. The
            /// first report establishes a baseline. When sharing an observer,
            /// replay the retained position to any replacement controller.
            pub fn on_viewport(&self, pos: ScrollPos, tx: &mut Tx) -> bool {
                self.0.borrow_mut().viewport(pos, tx)
            }

            /// Called by the bar to enable vertical direct manipulation. Pinned
            /// bars leave their input handlers unchanged.
            pub fn bind_drag(&self, element: El) -> El {
                input::bind_drag(&self.0, element)
            }

            /// Advance settling on Rune's scaled clock. Return the change flag
            /// from the application poll hook to rebuild the bar.
            pub fn poll(&self, tx: &mut Tx) -> Result<bool, MotionError> {
                let mut state = self.0.borrow_mut();
                if !tx.window_visible() {
                    state.cancel_drag(tx);
                    if matches!(state.motion, Motion::Waiting(_)) {
                        tx.cancel_wake(state.wake_key);
                    } else if matches!(state.motion, Motion::Wheel) {
                        state.motion = Motion::Idle;
                    }
                    return Ok(false);
                }
                let mut next = *state;
                next.advance(tx)?;
                let reported = next.reported;
                next.reported = next.visual();
                let wheel_changed = next.refresh_wheel();
                *state = next;
                Ok(next.reported != reported || wheel_changed)
            }

            /// Forget input, motion and offsets when removing the bar. Preserve
            /// its behavior and the caller's scroll, snap and fling settings.
            pub fn clear(&self) {
                let mut state = self.0.borrow_mut();
                state.gesture = Gesture::Idle;
                state.motion = Motion::Idle;
                state.viewport = None;
                state.replay = None;
                state.bound_wheel = None;
                state.at_start = true;
                state.content = 0.0;
                state.offset = 0.0;
                state.reported = (0.0, 0.0);
            }
        }
    };
}

scroll_api!(TopAppBarState);
scroll_api!(BottomAppBarState);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Behavior {
    Pinned,
    EnterAlways,
    ExitUntilCollapsed,
    ExitAlways,
}

#[derive(Clone, Copy)]
enum Motion {
    Idle,
    // Unphased wheels never send an end event. Don't arm a timer for them.
    Wheel,
    Waiting(f64),
    PendingSnap,
    Fling(Fling),
    Snap(ScalarMotion),
}

#[derive(Clone, Copy)]
struct State {
    behavior: Behavior,
    toolbar: bool,
    wake_key: WakeKey,
    range: f32,
    offset: f32,
    content: f32,
    viewport: Option<Viewport>,
    replay: Option<ScrollPos>,
    bound_wheel: Option<bool>,
    screen_reader: bool,
    at_start: bool,
    reported: (f32, f32),
    scale: f32,
    reduced: bool,
    spec: MotionSpec,
    can_scroll: bool,
    snap: bool,
    fling: bool,
    motion: Motion,
    gesture: Gesture,
}

impl State {
    fn new(behavior: Behavior) -> Rc<RefCell<Self>> {
        // Separate timer namespace from button presses and small app keys.
        static NEXT: AtomicU64 = AtomicU64::new(0x4D42_4152_0000_0001);
        Rc::new(RefCell::new(Self {
            behavior,
            toolbar: false,
            wake_key: WakeKey::new(NEXT.fetch_add(1, Ordering::Relaxed)),
            range: f32::MAX,
            offset: 0.0,
            content: 0.0,
            viewport: None,
            replay: None,
            bound_wheel: None,
            screen_reader: false,
            at_start: true,
            reported: (0.0, 0.0),
            scale: 1.0,
            reduced: false,
            spec: MotionScheme::expressive().get(behavior.snap_role()),
            can_scroll: true,
            snap: true,
            fling: true,
            motion: Motion::Idle,
            gesture: Gesture::Idle,
        }))
    }

    fn sync<S: 'static>(&mut self, cx: &Cx<S>, range: f32) {
        let scale = cx.env().scale;
        if !range.is_finite()
            || !(range * scale).is_finite()
            || scale <= 0.0
            || !scale.recip().is_finite()
        {
            return;
        }
        self.spec = ThemeValues::current(cx).motion(self.behavior.snap_role());
        self.reduced = cx.is_reduced_motion();
        let range = range.max(0.0);
        if self.reduced || self.scale != scale || self.range != range {
            // A running trajectory is expressed in the previous device pixels.
            // Keep its destination anchored when the layout or density changes.
            match self.motion {
                Motion::Snap(track) => {
                    self.offset = if track.target() == 0.0 { 0.0 } else { -range };
                    self.motion = Motion::Idle;
                }
                Motion::Fling(_) | Motion::PendingSnap => {
                    if self.snap {
                        self.offset = if self.fraction() < 0.5 { 0.0 } else { -range };
                    }
                    self.motion = Motion::Idle;
                }
                _ => {}
            }
        }
        self.scale = scale;
        self.range = range;
        if range == 0.0 {
            // The bar will drop its drag handler, so no release can follow.
            self.gesture = Gesture::Idle;
            self.motion = Motion::Idle;
        }
        self.offset = self.offset.clamp(-range, 0.0);
        self.reported = self.visual();
    }

    fn fraction(&self) -> f32 {
        if self.range > 0.0 {
            -self.offset / self.range
        } else {
            0.0
        }
    }

    fn overlap(&self) -> f32 {
        if self.content == 0.0
            && !self.at_start
            && matches!(self.behavior, Behavior::Pinned | Behavior::EnterAlways)
        {
            // The scrollable-state overload also handles a restored list whose
            // first layout starts away from the leading edge.
            1.0
        } else if self.range > 0.0 {
            1.0 - ((self.range - self.content.abs()).max(0.0) / self.range)
        } else {
            0.0
        }
    }

    fn visual(&self) -> (f32, f32) {
        (
            self.offset,
            if self.behavior == Behavior::ExitAlways {
                0.0
            } else {
                self.overlap()
            },
        )
    }

    fn shift(&mut self, delta: f32) -> f32 {
        let old = self.offset;
        self.offset = (old + delta).clamp(-self.range, 0.0);
        self.offset - old
    }

    fn pre_scroll(&mut self, available: f32) -> f32 {
        if !self.can_scroll
            || !available.is_finite()
            || available == 0.0
            || !(self.behavior == Behavior::EnterAlways
                || (self.behavior == Behavior::ExitUntilCollapsed && available < 0.0))
        {
            return 0.0;
        }
        if self.shift(available) != 0.0 {
            self.motion = Motion::Idle;
            available
        } else {
            0.0
        }
    }

    fn post_scroll(&mut self, consumed: f32, available: f32) -> f32 {
        let content = self.content + consumed;
        if !self.can_scroll || !content.is_finite() || !available.is_finite() {
            return 0.0;
        }
        self.content = content;
        let delta = match self.behavior {
            Behavior::ExitAlways => consumed,
            Behavior::ExitUntilCollapsed if available < 0.0 || consumed < 0.0 => consumed,
            Behavior::ExitUntilCollapsed if available > 0.0 => available,
            _ => return 0.0,
        };
        let change = self.shift(delta);
        if change != 0.0 {
            self.motion = Motion::Idle;
        }
        if self.behavior == Behavior::ExitAlways {
            0.0
        } else {
            change
        }
    }

    fn release(&mut self, velocity: f32) -> bool {
        let px = velocity * self.scale;
        if !px.is_finite() {
            return false;
        }
        // Both components skip animation below one percent. A floating
        // toolbar also gates keyboard focus on its displacement, so restore
        // the exact resting position when settling a tiny displacement.
        if self.toolbar && self.snap && self.fraction() < 0.01 {
            self.offset = 0.0;
        }
        self.motion = if self.behavior == Behavior::Pinned
            || self.fraction() < 0.01
            || self.fraction() == 1.0
        {
            Motion::Idle
        } else if self.fling && !self.reduced && px.abs() > 1.0 {
            let Some(fling) = Fling::new(px, self.scale) else {
                return false;
            };
            Motion::Fling(fling)
        } else {
            Motion::PendingSnap
        };
        true
    }

    fn advance(&mut self, tx: &mut Tx) -> Result<(), MotionError> {
        self.screen_reader = tx.system_screen_reader();
        if let Some(pos) = self.replay.take() {
            self.observe(pos, tx);
        }
        if let Motion::Waiting(due) = self.motion {
            if tx.clock() < due {
                tx.wake_at_key(self.wake_key, due);
                return Ok(());
            }
            self.release(0.0);
        }
        if matches!(self.motion, Motion::Idle | Motion::Wheel) {
            return Ok(());
        }
        let now = Duration::try_from_secs_f64(tx.t()).map_err(|_| MotionError::InvalidTime)?;
        if matches!(self.motion, Motion::PendingSnap) {
            self.start_snap(now)?;
        }
        if let Motion::Fling(ref mut fling) = self.motion {
            let (delta, done) = fling.step(now);
            let before = self.offset * self.scale;
            let sample = before + delta;
            if !sample.is_finite() {
                return Err(MotionError::UnrepresentableSample);
            }
            self.offset = (sample / self.scale).clamp(-self.range, 0.0);
            let consumed = (before - self.offset * self.scale).abs();
            // AppBar.kt compares signed travel against absolute consumption on
            // both bars. That can stop an upward fling on its first large step.
            if done || (delta - consumed).abs() > 0.5 {
                self.start_snap(now)?;
            }
        }
        if let Motion::Snap(track) = self.motion {
            let dp = track.sample(now)?.0 / self.scale;
            if !dp.is_finite() {
                return Err(MotionError::UnrepresentableSample);
            }
            self.offset = dp.clamp(-self.range, 0.0);
            if !track.running(now) {
                self.offset = if track.target() == 0.0 {
                    0.0
                } else {
                    -self.range
                };
                self.motion = Motion::Idle;
            }
        }
        if !matches!(self.motion, Motion::Idle) {
            tx.wake_after(Duration::ZERO);
        }
        Ok(())
    }

    fn start_snap(&mut self, now: Duration) -> Result<(), MotionError> {
        self.motion = if self.snap && self.offset < 0.0 && self.offset > -self.range {
            let target = if self.fraction() < 0.5 {
                0.0
            } else {
                -self.range
            };
            Motion::Snap(ScalarMotion::start(
                self.offset * self.scale,
                target * self.scale,
                0.0,
                self.spec,
                now,
                self.reduced,
            )?)
        } else {
            Motion::Idle
        };
        Ok(())
    }
}

impl Behavior {
    fn snap_role(self) -> MotionRole {
        if self == Self::ExitAlways {
            MotionRole::FastSpatial
        } else {
            MotionRole::DefaultEffects
        }
    }
}
