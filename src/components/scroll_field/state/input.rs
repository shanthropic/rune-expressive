// Copyright 2026 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

use rune::{Drag, El, GesturePhase, Key, Phase, Tx, WheelEvent};

use super::{Config, Gesture, LAST_PAGE, Motion, ScrollFieldState};
use crate::interaction::drag_slop_fraction_with_mouse;

const CLICK_SLOP: f32 = 4.0;
// Browser and high-resolution wheel streams can end without an Ended event.
const WHEEL_IDLE_SECONDS: f64 = 0.1;
const SNAP_NEAREST: Motion = Motion::SnapPending(0.0);

impl ScrollFieldState {
    pub(super) fn bind_input<S: 'static>(&self, root: El, config: Config) -> El {
        let drag = self.clone();
        let wheel = self.clone();
        let key = self.clone();
        let step = self.clone();
        let set = self.clone();
        // Taps require a pointer location. An on_press handler would also
        // advertise a location-free Click action on the adjustable field.
        root.on_drag_any(move |event, tx| drag.drag(event, config, tx))
            .touch_drag_axis(false)
            .claims_drag_axis(false)
            .on_wheel_any(move |event, tx| wheel.wheel(event, config, tx))
            // Down advances a vertical pager. Intercept it before Rune's
            // native range stepping, which uses the opposite direction.
            .on_key_any(move |event, tx| {
                let direction = match event.key {
                    Key::Down => 1,
                    Key::Up => -1,
                    _ => return false,
                };
                key.step(direction, tx);
                true
            })
            .on_step(move |_: &mut S, delta, tx| step.step(delta, tx))
            .on_set_value(move |_: &mut S, value, tx| {
                let page = value.round() as i32;
                if value.is_finite() && page != set.0.pager.get().target {
                    set.animate_page(page, tx);
                }
            })
    }

    fn step(&self, delta: i32, tx: &mut Tx) {
        let target = self.0.pager.get().target.saturating_add(delta);
        self.animate_page(target, tx);
    }

    fn drag(&self, drag: &Drag, config: Config, tx: &mut Tx) {
        tx.live_only();
        let mut pager = self.0.pager.get();
        let source = &self.0.source;
        let velocity = -drag.velocity()[1];
        if drag.cancelled()
            || !tx.window_visible()
            || ![drag.dx, drag.dy, velocity].into_iter().all(f32::is_finite)
        {
            if matches!(pager.gesture, Gesture::Dragging { .. }) {
                pager.motion = SNAP_NEAREST;
            }
            pager.cancel_drag(source);
        } else if drag.phase == Phase::Down {
            pager.cancel_drag(source);
            pager.gesture = if pager.scrolling() {
                // Catch the moving pager at its displayed position. This press
                // owns the drag immediately, even if it ends without moving.
                pager.motion = Motion::Idle;
                pager.target = pager.current();
                Gesture::Dragging {
                    id: source.drag_start(),
                    last: 0.0,
                }
            } else {
                Gesture::Pending
            };
        } else {
            if matches!(pager.gesture, Gesture::Pending) {
                if let Some(fraction) = drag_slop_fraction_with_mouse(drag, CLICK_SLOP) {
                    pager.gesture = if drag.dy.abs() >= drag.dx.abs() {
                        pager.motion = Motion::Idle;
                        Gesture::Dragging {
                            id: source.drag_start(),
                            last: drag.dy * fraction,
                        }
                    } else {
                        Gesture::Idle
                    };
                } else if drag.phase == Phase::Up {
                    if (0.0..drag.w).contains(&drag.x) && (0.0..drag.h).contains(&drag.y) {
                        let offset = (drag.y - config.height * 0.5) / config.pitch();
                        let page = (pager.position + f64::from(offset)).round() as i32;
                        if (0..=LAST_PAGE).contains(&page) {
                            self.animate_scroll_to_option(self.option(page), tx);
                            return;
                        }
                    }
                    pager.gesture = Gesture::Idle;
                }
            }
            if let Gesture::Dragging { id, last } = pager.gesture {
                pager.move_by((f64::from(last) - f64::from(drag.dy)) / f64::from(config.pitch()));
                if drag.phase == Phase::Up {
                    pager.gesture = Gesture::Idle;
                    if pager.release(config, velocity, -drag.dy).is_ok() {
                        source.drag_stop(id);
                    } else {
                        // Treat unrepresentable velocities like cancelled input.
                        source.drag_cancel(id);
                        pager.motion = SNAP_NEAREST;
                    }
                } else {
                    pager.gesture = Gesture::Dragging { id, last: drag.dy };
                }
            }
        }
        self.publish(pager, tx);
    }

    fn wheel(&self, event: WheelEvent, config: Config, tx: &mut Tx) -> bool {
        let mut pager = self.0.pager.get();
        if !tx.window_visible()
            || matches!(pager.gesture, Gesture::Dragging { .. })
            || !event.dx.is_finite()
            || !event.dy.is_finite()
        {
            return false;
        }
        let ended = event.cancelled || event.phase == GesturePhase::Ended;
        if event.cancelled || event.dy.abs() <= event.dx.abs() {
            if ended && matches!(pager.motion, Motion::Wheel(_)) {
                pager.motion = SNAP_NEAREST;
                self.publish(pager, tx);
            }
            return false;
        }
        tx.live_only();
        if event.notch || event.page || event.ticks.is_some() {
            let ticks = event.ticks.unwrap_or_else(|| event.dy.signum());
            if !ticks.is_finite() || ticks == 0.0 {
                return false;
            }
            if ticks.fract() == 0.0 {
                self.step((-ticks) as i32, tx);
                return true;
            }
            pager.move_by(-f64::from(ticks));
        } else {
            pager.move_by(-f64::from(event.dy) / f64::from(config.pitch()));
        }
        // Precise streams can include momentum. Apply it once and then snap.
        pager.motion = if ended {
            SNAP_NEAREST
        } else {
            let deadline = tx.clock() + WHEEL_IDLE_SECONDS;
            tx.wake_at_key(self.0.wheel_wake, deadline);
            Motion::Wheel(deadline)
        };
        self.publish(pager, tx);
        true
    }
}
