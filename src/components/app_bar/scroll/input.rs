// Copyright 2021 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Input adapter for `AppBar.kt`. Rune can intercept wheel deltas, but its
//! general viewport observer reports positions after native scroll arbitration.

use std::{cell::RefCell, rc::Rc, time::Duration};

use rune::{
    Drag, El, GesturePhase, Key, KeyHandler, Mods, Phase, ScrollPos, ScrollSource, Transition, Tx,
    WheelHandler,
};

use super::{Behavior, Motion, State};

const SCROLL_IDLE: Duration = Duration::from_millis(120);

#[derive(Clone, Copy)]
pub(super) struct Viewport {
    raw_y: f32,
    max: f32,
    // A bar can enlarge its own viewport enough to erase the last bit of
    // overflow. Don't keep collapsing and reopening it on every wheel tick.
    keep_open: bool,
}

impl Viewport {
    fn y(self) -> f32 {
        self.raw_y.clamp(0.0, self.max)
    }

    fn can_collapse(self) -> bool {
        self.max > 0.0 && !self.keep_open
    }
}

#[derive(Clone, Copy)]
pub(super) enum Gesture {
    Idle,
    Pending,
    Dragging { last: f32 },
}

pub(super) fn bind_drag(shared: &Rc<RefCell<State>>, element: El) -> El {
    let reverse = shared.borrow().behavior == Behavior::ExitAlways;
    bind_drag_axis(shared, element, false, reverse)
}

pub(super) fn bind_drag_axis(
    shared: &Rc<RefCell<State>>,
    element: El,
    horizontal: bool,
    reverse: bool,
) -> El {
    let state = shared.borrow();
    if state.behavior == Behavior::Pinned || state.range == 0.0 {
        return element;
    }
    let shared = Rc::clone(shared);
    element
        .on_drag_any(move |drag, tx| {
            let mut state = shared.borrow_mut();
            let before = state.offset;
            state.drag(drag, tx, horizontal, reverse);
            if state.offset == before {
                tx.live_only();
            } else {
                tx.instant();
            }
        })
        .touch_drag_axis(horizontal)
        .claims_drag_axis(horizontal)
}

// Rune replays unchanged geometry to a new synchronous observer, but not to a
// new stateful handler. Keep the first position until the stateful report or
// the next poll. Mount runs before scroll reports, so wake once after layout.
fn bind_baseline(shared: &Rc<RefCell<State>>, viewport: El) -> El {
    let shared = Rc::clone(shared);
    let generation = rune::commit_generation();
    viewport
        .chain_scroll_offset(move |pos| {
            let mut state = shared.borrow_mut();
            if state.viewport.is_none() && state.bound_wheel.is_some() {
                state.replay.get_or_insert(pos);
            }
        })
        .child(
            rune::el()
                .key(format!("material-bar-viewport-{generation}"))
                .absolute(0.0, 0.0)
                .size(0.0, 0.0)
                .transition(Transition::none())
                .inert()
                .a11y_hidden()
                .on_mount_any(|tx| {
                    tx.live_only();
                    if tx.window_visible() {
                        tx.wake_after(Duration::ZERO);
                    }
                }),
        )
}

pub(super) fn bind_wheel(shared: &Rc<RefCell<State>>, mut viewport: El) -> El {
    let mut state = shared.borrow_mut();
    if state.viewport.is_none() {
        viewport = bind_baseline(shared, viewport);
    }
    let enabled = state.needs_wheel();
    state.bound_wheel = Some(enabled);
    if !enabled {
        return viewport;
    }
    let shared = Rc::clone(shared);
    viewport.chain_on_wheel_handler(WheelHandler::any(move |event, tx| {
        // Preserve zoom gestures, two-finger canvas pans and horizontal input.
        if event.touch
            || event.mods.ctrl
            || event.mods.cmd
            || event.mods.shift
            || !event.dy.is_finite()
            || !event.dx.is_finite()
        {
            return false;
        }
        let mut state = shared.borrow_mut();
        if !state.accepts_input(tx) {
            return false;
        }
        if (event.cancelled || event.phase == GesturePhase::Began)
            && matches!(state.motion, Motion::Wheel)
        {
            state.motion = Motion::Idle;
        }
        if event.cancelled {
            return false;
        }
        if event.dy.abs() <= event.dx.abs() {
            // Rune commonly sends a zero-delta end after the last movement.
            if event.phase == GesturePhase::Ended && matches!(state.motion, Motion::Wheel) {
                state.release(0.0);
                tx.request_poll();
            }
            return false;
        }
        if state.behavior == Behavior::ExitAlways || state.viewport.is_some_and(|v| v.max == 0.0) {
            // A bottom bar only observes child movement. At the start there
            // may be none; reveal it and leave this event to native scrolling.
            if event.dy > 0.0 && state.recover_at_start(tx) {
                tx.release_wheel_owner();
                tx.instant();
                return true;
            }
            return false;
        }
        if event.dy < 0.0 && state.viewport.is_some_and(|v| !v.can_collapse()) {
            return false;
        }
        let waiting = matches!(state.motion, Motion::Waiting(_));
        let taken = if state.behavior == Behavior::ExitUntilCollapsed
            && event.dy > 0.0
            && state.viewport.is_some_and(|v| v.y() == 0.0)
        {
            // A wheel delta offered at the top has no child consumption and
            // otherwise produces no viewport report.
            state.post_scroll(0.0, event.dy)
        } else {
            state.pre_scroll(event.dy)
        };
        if taken == 0.0 {
            return false;
        }
        if waiting {
            tx.cancel_wake(state.wake_key);
        }
        // Foundation skips the default post-fling for mouse wheels. Rune's
        // precise deltas can also come from a free-spinning mouse wheel. Only
        // settle on an actual trackpad release, never on a gap between steps.
        if !event.notch && event.ticks.is_none() && !event.page {
            if event.phase == GesturePhase::Ended {
                state.release(0.0);
                tx.request_poll();
            } else {
                state.motion = Motion::Wheel;
            }
        }
        tx.instant();
        true
    }))
}

pub(super) fn bind_keys(shared: &Rc<RefCell<State>>, viewport: El) -> El {
    if shared.borrow().behavior == Behavior::Pinned {
        return viewport;
    }
    let shared = Rc::clone(shared);
    viewport.chain_on_key_handler(KeyHandler::any(move |event, tx| {
        // Leave navigation inside child controls and modified shortcuts alone.
        if !tx.key_on_focused()
            || event.mods != Mods::default()
            || !matches!(event.key, Key::Home | Key::PageUp | Key::Up)
        {
            return false;
        }
        let mut state = shared.borrow_mut();
        if !state.accepts_input(tx) || !state.recover_at_start(tx) {
            return false;
        }
        tx.instant();
        true
    }))
}

impl State {
    pub(super) fn set_can_scroll(&mut self, enabled: bool) {
        if self.can_scroll == enabled {
            return;
        }
        self.can_scroll = enabled;
        if !enabled && matches!(self.motion, Motion::Waiting(_) | Motion::Wheel) {
            self.motion = Motion::Idle;
        }
        if enabled && let Some(viewport) = self.viewport {
            self.at_start = viewport.y() == 0.0;
            self.content = -viewport.y();
        }
    }

    // A setter or an accessibility change can affect routing even if the
    // viewport geometry and bar visuals stayed identical.
    pub(super) fn refresh_wheel(&mut self) -> bool {
        let Some(previous) = self.bound_wheel else {
            return false;
        };
        let enabled = self.needs_wheel();
        self.bound_wheel = Some(enabled);
        previous != enabled
    }

    // Rune's web host decides whether to claim the gesture before dispatching
    // any callbacks. Remove unneeded listeners even if they would decline it.
    fn needs_wheel(&self) -> bool {
        if !self.can_scroll
            || self.range == 0.0
            || (self.behavior == Behavior::ExitAlways && self.screen_reader)
        {
            return false;
        }
        match self.behavior {
            Behavior::Pinned => false,
            Behavior::ExitAlways => {
                self.offset < 0.0 && self.viewport.is_some_and(|v| v.y() == 0.0)
            }
            Behavior::EnterAlways | Behavior::ExitUntilCollapsed => {
                self.offset < 0.0 || self.viewport.is_none_or(Viewport::can_collapse)
            }
        }
    }

    fn follows_viewport(&self, tx: &Tx) -> bool {
        self.can_scroll && !(self.behavior == Behavior::ExitAlways && tx.system_screen_reader())
    }

    fn accepts_input(&self, tx: &Tx) -> bool {
        tx.window_visible()
            && self.follows_viewport(tx)
            && !matches!(self.gesture, Gesture::Dragging { .. })
    }

    fn recover_at_start(&mut self, tx: &mut Tx) -> bool {
        if self.offset == 0.0 || !self.viewport.is_some_and(|v| v.y() == 0.0) {
            return false;
        }
        self.recover(tx);
        true
    }

    fn recover(&mut self, tx: &mut Tx) {
        if matches!(self.motion, Motion::Waiting(_)) {
            tx.cancel_wake(self.wake_key);
        }
        self.offset = 0.0;
        self.motion = Motion::Idle;
    }

    pub(super) fn viewport(&mut self, pos: ScrollPos, tx: &mut Tx) -> bool {
        let before = self.visual();
        let had_wheel = self.needs_wheel();
        self.screen_reader = tx.system_screen_reader();
        if let Some(first) = self.replay.take()
            && first != pos
        {
            self.observe(first, tx);
        }
        self.observe(pos, tx);
        self.refresh_wheel() || self.visual() != before || self.needs_wheel() != had_wheel
    }

    pub(super) fn observe(&mut self, pos: ScrollPos, tx: &mut Tx) {
        let raw_y = pos.offset[1];
        let max = pos.max[1];
        if !raw_y.is_finite() || !max.is_finite() || max < 0.0 {
            return;
        }
        let last = self.viewport;
        let lost_range = max == 0.0 && last.is_none_or(|v| v.max > 0.0);
        let viewport = Viewport {
            raw_y,
            max,
            keep_open: (lost_range && self.offset < 0.0)
                || (max <= self.range && last.is_some_and(|v| v.keep_open)),
        };
        self.viewport = Some(viewport);
        if !self.follows_viewport(tx) {
            return;
        }
        let y = viewport.y();
        self.at_start = y == 0.0;
        let delta = last.map_or(y, Viewport::y) - y;
        if self.behavior != Behavior::Pinned && !matches!(self.gesture, Gesture::Dragging { .. }) {
            // A nonelastic pan stops reporting at zero. Elastic pulls also
            // report negative Y when starting at zero. Only the outward leg
            // signals intent; never apply the return spring as scroll travel.
            let scrolling = matches!(pos.source, ScrollSource::Direct | ScrollSource::Momentum);
            let pulled = scrolling && raw_y < 0.0 && last.is_none_or(|v| raw_y < v.raw_y);
            if lost_range || pulled || (self.at_start && delta > 0.0) {
                self.recover(tx);
            } else if scrolling && last.is_none_or(|v| v.raw_y != raw_y) {
                let collapse = delta < 0.0 && viewport.can_collapse();
                let expand = delta > 0.0 && self.behavior != Behavior::ExitUntilCollapsed;
                if (collapse || expand) && self.shift(delta) != 0.0 {
                    self.wait_for_idle(tx);
                }
            }
        }
        // Keep the initial restored overlap until the actual position changes.
        if last.map_or(pos.source != ScrollSource::None, |v| v.y() != y) {
            self.content = -y;
        }
    }

    fn wait_for_idle(&mut self, tx: &mut Tx) {
        // Rune doesn't emit a common scroll-ended event. One keyed wake
        // follows the last delta in a burst without accumulating deadlines.
        // Accumulate even tiny toolbar deltas until the gesture ends. Release
        // then normalizes any remainder below the animation threshold.
        let partial = if self.toolbar {
            self.offset < 0.0 && self.offset > -self.range
        } else {
            (0.01..1.0).contains(&self.fraction())
        };
        self.motion = if self.snap && partial {
            let due = tx.clock() + SCROLL_IDLE.as_secs_f64();
            if tx.window_visible() {
                tx.wake_at_key(self.wake_key, due);
            }
            Motion::Waiting(due)
        } else {
            tx.cancel_wake(self.wake_key);
            Motion::Idle
        };
    }

    fn finish_drag(&mut self, velocity: f32, tx: &mut Tx) {
        self.gesture = Gesture::Idle;
        // A viewport that already fit may never emit another report. Check
        // here too, before a fling or snap can hide the last drag target.
        if self.follows_viewport(tx) && self.viewport.is_some_and(|v| v.max == 0.0) {
            self.recover(tx);
        } else {
            self.release(velocity);
        }
    }

    pub(super) fn cancel_drag(&mut self, tx: &mut Tx) {
        if matches!(self.gesture, Gesture::Dragging { .. }) {
            // Draggable.kt ends a cancelled drag with zero velocity.
            self.finish_drag(0.0, tx);
        } else {
            self.gesture = Gesture::Idle;
        }
    }

    fn drag(&mut self, drag: &Drag, tx: &mut Tx, horizontal: bool, reverse: bool) {
        let velocity = drag.velocity()[usize::from(!horizontal)];
        let (main, cross) = if horizontal {
            (drag.dx, drag.dy)
        } else {
            (drag.dy, drag.dx)
        };
        if drag.cancelled()
            || !tx.window_visible()
            || ![drag.dx, drag.dy, velocity].into_iter().all(f32::is_finite)
        {
            self.cancel_drag(tx);
            tx.request_poll();
            return;
        }
        if drag.phase == Phase::Down {
            self.cancel_drag(tx);
            self.gesture = Gesture::Pending;
            return;
        }
        if matches!(self.gesture, Gesture::Pending) {
            // Match Rune's press arbitration and remove slop exactly once.
            if let Some(fraction) = crate::interaction::drag_slop_fraction(drag) {
                if main.abs() < cross.abs() {
                    self.gesture = Gesture::Idle;
                    return;
                }
                if matches!(self.motion, Motion::Waiting(_)) {
                    tx.cancel_wake(self.wake_key);
                }
                self.motion = Motion::Idle;
                self.gesture = Gesture::Dragging {
                    last: main * fraction,
                };
            } else if drag.phase == Phase::Up {
                self.gesture = Gesture::Idle;
            }
        }
        if let Gesture::Dragging { last } = self.gesture {
            // Both app bars and floating toolbars reverse only drag deltas,
            // passing the physical axis velocity through on release.
            let delta = main - last;
            self.shift(if reverse { -delta } else { delta });
            if drag.phase == Phase::Up {
                self.finish_drag(velocity, tx);
                tx.request_poll();
            } else {
                self.gesture = Gesture::Dragging { last: main };
            }
        }
    }
}
