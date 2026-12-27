// Copyright 2021 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Input adapter for `AppBar.kt`. Rune can intercept wheel deltas, but its
//! general viewport observer reports positions after native scroll arbitration.

use std::{cell::RefCell, rc::Rc, time::Duration};

use rune::{Drag, El, Phase, ScrollPos, ScrollSource, Tx, WheelHandler};

use super::{Behavior, Motion, State};

const SCROLL_IDLE: Duration = Duration::from_millis(120);

#[derive(Clone, Copy)]
pub(super) enum Gesture {
    Idle,
    Pending,
    Dragging { last_y: f32 },
}

pub(super) fn bind_drag(shared: &Rc<RefCell<State>>, element: El) -> El {
    let state = shared.borrow();
    if state.behavior == Behavior::Pinned || state.range == 0.0 {
        return element;
    }
    let shared = Rc::clone(shared);
    element
        .on_drag_any(move |drag, tx| {
            let mut state = shared.borrow_mut();
            let before = state.offset;
            state.drag(drag, tx);
            if state.offset == before {
                tx.live_only();
            } else {
                tx.instant();
            }
        })
        .touch_drag_axis(false)
        .claims_drag_axis(false)
}

pub(super) fn bind_wheel(shared: &Rc<RefCell<State>>, viewport: El) -> El {
    if !matches!(
        shared.borrow().behavior,
        Behavior::EnterAlways | Behavior::ExitUntilCollapsed
    ) {
        return viewport;
    }
    let shared = Rc::clone(shared);
    viewport.chain_on_wheel_handler(WheelHandler::any(move |event, tx| {
        // A Rune wheel handler owns the whole event when it returns true.
        // Preserve zoom gestures, two-finger canvas pans and horizontal input.
        if event.cancelled
            || event.touch
            || event.mods.ctrl
            || event.mods.cmd
            || event.dy.abs() <= event.dx.abs()
        {
            return false;
        }
        let mut state = shared.borrow_mut();
        let taken = if state.behavior == Behavior::ExitUntilCollapsed
            && event.dy > 0.0
            && state.viewport_y == Some(0.0)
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
        state.wait_for_idle(tx);
        tx.instant();
        true
    }))
}

impl State {
    pub(super) fn viewport(&mut self, pos: ScrollPos, tx: &mut Tx) -> bool {
        let y = pos.offset[1];
        let max = pos.max[1];
        if !y.is_finite() || !max.is_finite() || max < 0.0 {
            return false;
        }
        let before = self.visual();
        // Exclude elastic travel so the return spring cannot reverse the bar.
        let y = y.clamp(0.0, max);
        let last = self.viewport_y.replace(y);
        if !self.can_scroll || (self.behavior == Behavior::ExitAlways && tx.system_screen_reader())
        {
            return false;
        }
        self.at_start = y == 0.0;
        if last == Some(y) {
            return self.visual() != before;
        }
        let delta = last.unwrap_or(0.0) - y;
        if matches!(pos.source, ScrollSource::Direct | ScrollSource::Momentum) {
            match self.behavior {
                Behavior::Pinned => {}
                Behavior::EnterAlways | Behavior::ExitAlways => {
                    self.shift(delta);
                }
                Behavior::ExitUntilCollapsed => {
                    if delta < 0.0 {
                        self.shift(delta);
                    } else if y == 0.0 && delta > 0.0 {
                        // Native touch scrolling cannot offer the remaining
                        // downward delta once a nonelastic viewport hits zero.
                        self.offset = 0.0;
                    }
                }
            }
            if self.offset != before.0 {
                self.wait_for_idle(tx);
            }
        }
        // Rebuilds and range corrections must not feed a bar's own resize back
        // into its height. Initial layout only supplies the at-start indicator.
        if last.is_some() || pos.source != ScrollSource::None {
            self.content = -y;
        }
        self.visual() != before
    }

    fn wait_for_idle(&mut self, tx: &mut Tx) {
        // Rune doesn't emit a common scroll-ended event. One keyed wake
        // follows the last delta in a burst without accumulating deadlines.
        self.motion = if self.snap && (0.01..1.0).contains(&self.fraction()) {
            let due = tx.clock() + SCROLL_IDLE.as_secs_f64();
            tx.wake_at_key(self.wake_key, due);
            Motion::Waiting(due)
        } else {
            tx.cancel_wake(self.wake_key);
            Motion::Idle
        };
    }

    pub(super) fn cancel_drag(&mut self) {
        if matches!(self.gesture, Gesture::Dragging { .. }) {
            // Draggable.kt ends a cancelled drag with zero velocity. This also
            // preserves a full collapse when Rune retires the now-inert bar.
            self.release(0.0);
        }
        self.gesture = Gesture::Idle;
    }

    fn drag(&mut self, drag: &Drag, tx: &mut Tx) {
        let velocity = drag.velocity()[1];
        if drag.cancelled()
            || !tx.window_visible()
            || ![drag.dx, drag.dy, velocity].into_iter().all(f32::is_finite)
        {
            self.cancel_drag();
            tx.request_poll();
            return;
        }
        if drag.phase == Phase::Down {
            self.cancel_drag();
            self.gesture = Gesture::Pending;
            return;
        }
        if matches!(self.gesture, Gesture::Pending) {
            // Match Rune's press arbitration and remove slop exactly once.
            let (distance, slop) = if drag.touch() {
                (drag.dx.hypot(drag.dy), 8.0)
            } else {
                (drag.dx.abs().max(drag.dy.abs()), 4.0)
            };
            if distance > slop && drag.dy.abs() >= drag.dx.abs() {
                if matches!(self.motion, Motion::Waiting(_)) {
                    tx.cancel_wake(self.wake_key);
                }
                self.motion = Motion::Idle;
                self.gesture = Gesture::Dragging {
                    last_y: drag.dy * (slop / distance),
                };
            } else if distance > slop || drag.phase == Phase::Up {
                self.gesture = Gesture::Idle;
            }
        }
        if let Gesture::Dragging { last_y } = self.gesture {
            // AppBar.kt reverses only the bottom bar's drag deltas. Both
            // onDragStopped callbacks pass through the vertical velocity.
            let delta = drag.dy - last_y;
            self.shift(if self.behavior == Behavior::ExitAlways {
                -delta
            } else {
                delta
            });
            if drag.phase == Phase::Up {
                self.gesture = Gesture::Idle;
                self.release(velocity);
                tx.request_poll();
            } else {
                self.gesture = Gesture::Dragging { last_y: drag.dy };
            }
        }
    }
}
