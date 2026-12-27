// Copyright 2022 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Thumb measurement and the two-anchor specialization of AnchoredDraggable.kt.

use std::{cell::Cell, rc::Rc, time::Duration};

use rune::{Cx, Direction, Drag, El, Phase, Spring, Tx};

use super::{Switch, SwitchDefaults as D};
use crate::components::button::ButtonInteractions;
use crate::interaction::{
    IndicationBinding, PressInteractionSource, ResolvedRipple, RippleError, RippleLayout,
    StateLayer,
};
use crate::motion::{MotionSpec, ScalarMotion};

const TRAVEL: f32 = D::TRACK_WIDTH_DP - D::TRACK_HEIGHT_DP;
const FLING_VELOCITY: f32 = 125.0;

/// Retain one per switch across builds. Clones share motion and interactions.
/// Poll from the app's poll hook, including for programmatic value changes.
#[derive(Clone, Default)]
pub struct SwitchState(Rc<Inner>);

#[derive(Default)]
struct Inner {
    // The track owns input and, when selected by the ripple theme, the inset
    // focus ring. An independent receiver draws the moving thumb indication.
    input: ButtonInteractions,
    thumb: IndicationBinding,
    ripple_diameter: Cell<Option<f32>>,
    motion: Cell<Option<Motion>>,
    generation: Cell<u64>,
}

#[derive(Clone, Copy, Default)]
enum Gesture {
    #[default]
    Idle,
    Dragging {
        id: u64,
        last: f32,
        offset: f32,
    },
    Released {
        offset: f32,
        velocity: f32,
    },
    Settling(bool),
    Settled(bool),
}

#[derive(Clone, Copy)]
pub(super) struct Motion {
    checked: bool,
    enabled: bool,
    interactive: bool,
    has_content: bool,
    scale: f32,
    reduced: bool,
    spec: MotionSpec,
    // A new contact can still become a tap or hand off to a scroller while
    // the previous drag settles. Only a winning horizontal drag replaces it.
    pending_down: bool,
    gesture: Gesture,
    // Compose animates both floats in pixels. Keep the unrounded samples for
    // interruptions and truncate only the measured size and horizontal inset.
    position: ScalarMotion,
    diameter: ScalarMotion,
    offset_px: f32,
    size_px: f32,
    target_size_px: f32,
}

impl SwitchState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Shared source for observing or supplying press, drag, hover and focus.
    /// Pair each start with its terminal and schedule a poll after external input.
    pub fn press_source(&self) -> &PressInteractionSource {
        self.0.input.press_source()
    }

    /// Call when a host consumes a key release before Rune delivers it.
    pub fn cancel_keyboard(&self, tx: &mut Tx) {
        self.0.input.cancel_keyboard(tx);
    }

    /// Cancel outstanding interactions and forget both trajectories on removal.
    pub fn clear(&self) {
        self.0.motion.take();
        self.detach();
    }

    fn detach(&self) {
        self.0.input.clear_with_source();
        self.0.thumb.detach();
        self.0.ripple_diameter.take();
    }

    pub(super) fn input(&self) -> &ButtonInteractions {
        &self.0.input
    }

    pub(super) fn thumb_overlay<S: 'static>(
        &self,
        cx: &Cx<S>,
        config: Option<ResolvedRipple>,
        diameter: f32,
    ) -> Result<Option<El>, RippleError> {
        // A press retains its initial center throughout the ripple's lifetime.
        // Keep its canvas centered on the thumb while the thumb itself resizes.
        let size = self
            .0
            .ripple_diameter
            .get()
            .filter(|_| {
                self.press_source().is_pressed()
                    || self.0.thumb.ripple().is_some_and(|r| r.is_animating())
            })
            .unwrap_or(diameter);
        self.0.thumb.sync_resolved(
            cx,
            self.press_source(),
            config,
            Some(RippleLayout::new([size; 2])),
        )?;
        self.0.ripple_diameter.set(Some(size));
        let inset = (diameter - size) * 0.5;
        Ok(self
            .0
            .thumb
            .overlay(None)?
            .map(|overlay| overlay.absolute(inset, inset).motion(Spring::NONE)))
    }

    pub(super) fn prepare<S: 'static>(
        &self,
        cx: &Cx<S>,
        switch: &Switch<'_>,
        has_action: bool,
        spec: MotionSpec,
    ) -> Result<Motion, RippleError> {
        spec.validate()?;
        let scale = cx.env().scale;
        if !scale.is_finite()
            || scale <= 0.0
            || !scale.recip().is_finite()
            || !(D::TRACK_WIDTH_DP * scale).is_finite()
        {
            return Err(RippleError::InvalidScale);
        }
        let checked = switch.checked;
        let enabled = switch.enabled;
        let has_content = switch.content.is_some();
        let mut previous = self.0.motion.get();
        let interactive = has_action && enabled;
        if previous.is_some_and(|old| {
            old.interactive != interactive || old.scale != scale || old.enabled != enabled
        }) {
            self.detach();
        }
        if let Some(old) = &mut previous
            && (old.checked != checked || !interactive)
        {
            old.cancel(self.press_source());
        }
        let offset_px = anchor(checked) * scale;
        let size_px = diameter(checked, has_content, enabled, self.press_source()) * scale;
        let retained = previous.filter(|old| old.scale == scale);
        let mut motion = Motion {
            checked,
            enabled,
            interactive,
            has_content,
            scale,
            reduced: cx.is_reduced_motion(),
            spec,
            pending_down: interactive && retained.is_some_and(|old| old.pending_down),
            gesture: retained.map_or_default(|old| old.gesture),
            position: retained.map_or(ScalarMotion::Rest(offset_px), |old| old.position),
            diameter: retained.map_or(ScalarMotion::Rest(size_px), |old| old.diameter),
            offset_px: retained.map_or(offset_px, |old| old.offset_px),
            size_px: retained.map_or(size_px, |old| old.size_px),
            target_size_px: size_px,
        };
        if motion.reduced {
            motion.size_px = motion.target_size_px;
            motion.diameter = ScalarMotion::Rest(motion.size_px);
            motion.offset_px = match motion.gesture {
                Gesture::Dragging { offset, .. } => offset * scale,
                Gesture::Settling(value) | Gesture::Settled(value) => anchor(value) * scale,
                Gesture::Released { offset, .. } => offset * scale,
                _ => offset_px,
            };
            motion.position = ScalarMotion::Rest(motion.offset_px);
        }
        Ok(motion)
    }

    pub(super) fn attach(&self, target: El, motion: Motion) -> El {
        self.0.motion.set(Some(motion));
        // Ignore the previous path's unmount if this state has already been
        // attached elsewhere during the same build.
        let generation = self.0.generation.get().wrapping_add(1);
        self.0.generation.set(generation);
        let state = self.clone();
        target.on_unmount_any(move |tx| {
            tx.live_only();
            if state.0.generation.get() == generation {
                state.clear();
            }
        })
    }

    /// Advances thumb geometry and both indication layers. Return the result
    /// from the app poll hook to rebuild for geometry or a settled drag request.
    /// Ripple-only frames redraw through live bindings.
    pub fn poll(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        let Some(mut motion) = self.0.motion.get() else {
            return Ok(false);
        };
        self.0.input.poll(tx)?;
        if !tx.window_visible() {
            motion.pending_down = false;
            motion.cancel(self.press_source());
            self.0.motion.set(Some(motion));
            return Ok(false);
        }
        motion.target_size_px = diameter(
            motion.checked,
            motion.has_content,
            motion.enabled,
            self.press_source(),
        ) * motion.scale;
        // Hover and focus can keep the indication active after the thumb rests.
        if matches!(motion.gesture, Gesture::Idle)
            && matches!(motion.position, ScalarMotion::Rest(_))
            && matches!(motion.diameter, ScalarMotion::Rest(_))
            && !motion.needs_poll()
        {
            self.0.thumb.poll(tx)?;
            return Ok(false);
        }
        let now = Duration::try_from_secs_f64(tx.t()).map_err(|_| RippleError::InvalidTime)?;
        let before = motion.geometry()?;
        let pending = motion.pending_change();
        motion.advance(now)?;
        let changed = motion.geometry()? != before || motion.pending_change() != pending;
        self.0.thumb.poll(tx)?;
        if motion.position.running(now) || motion.diameter.running(now) {
            tx.wake_after(Duration::ZERO);
        } else {
            motion.position = ScalarMotion::Rest(motion.offset_px);
            motion.diameter = ScalarMotion::Rest(motion.size_px);
        }
        self.0.motion.set(Some(motion));
        Ok(changed)
    }

    pub(super) fn take_pending_change(&self, value: bool, tx: &mut Tx) -> bool {
        let Some(mut motion) = self.0.motion.get() else {
            return false;
        };
        if motion.pending_change() != Some(value) {
            return false;
        }
        motion.gesture = Gesture::Idle;
        self.0.motion.set(Some(motion));
        // A refused request leaves `checked` unchanged. Retarget even then.
        tx.request_poll();
        tx.window_visible() && motion.interactive && motion.checked != value
    }

    pub(super) fn drag(&self, drag: &Drag, tx: &mut Tx) {
        tx.live_only();
        let Some(mut motion) = self.0.motion.get().filter(|m| m.interactive) else {
            return;
        };
        let source = self.press_source();
        let sign = if drag.direction() == Direction::Rtl {
            -1.0
        } else {
            1.0
        };
        let dx = drag.dx * sign;
        let velocity = drag.velocity()[0] * sign;
        let cancelled =
            drag.cancelled() || ![dx, drag.dy, velocity].into_iter().all(f32::is_finite);
        if !tx.window_visible() {
            motion.pending_down = false;
            motion.cancel(source);
        } else if cancelled || drag.phase == Phase::Down {
            if matches!(motion.gesture, Gesture::Dragging { .. }) {
                motion.cancel(source);
            }
            motion.pending_down = !cancelled;
        } else {
            if motion.pending_down {
                // Follow Rune's click/drag arbitration, consuming the slop only
                // once. An orthogonal swipe must never become a later toggle.
                if let Some(fraction) =
                    crate::interaction::drag_slop_fraction_with_mouse(drag, super::CLICK_SLOP)
                {
                    motion.pending_down = false;
                    self.0.input.cancel_pointer(tx);
                    if dx.abs() >= drag.dy.abs() {
                        motion.gesture = Gesture::Dragging {
                            id: source.drag_start(),
                            last: dx * fraction,
                            // An Up and the next drag may arrive before poll.
                            offset: match motion.gesture {
                                Gesture::Released { offset, .. } => offset,
                                _ => motion.offset_px / motion.scale,
                            },
                        };
                    }
                } else if drag.phase == Phase::Up {
                    // Rune dispatches on_press separately for a successful tap.
                    motion.pending_down = false;
                }
            }
            if let Gesture::Dragging { id, last, offset } = motion.gesture {
                // Consume incremental deltas. After reaching either end, even
                // a small reversal must immediately move the thumb back.
                let offset = (offset + (dx - last)).clamp(0.0, TRAVEL);
                motion.gesture = if drag.phase == Phase::Up {
                    source.drag_stop(id);
                    Gesture::Released { offset, velocity }
                } else {
                    Gesture::Dragging {
                        id,
                        last: dx,
                        offset,
                    }
                };
            }
        }
        self.0.motion.set(Some(motion));
        tx.request_poll();
    }
}

impl Motion {
    fn cancel(&mut self, source: &PressInteractionSource) {
        if let Gesture::Dragging { id, .. } = self.gesture {
            source.drag_cancel(id);
        }
        self.gesture = Gesture::Idle;
    }

    pub(super) fn pending_change(&self) -> Option<bool> {
        if let Gesture::Settled(value) = self.gesture {
            Some(value)
        } else {
            None
        }
    }

    pub(super) fn needs_poll(&self) -> bool {
        self.target_size_px != self.diameter.target()
            || match self.gesture {
                Gesture::Idle => self.position.target() != anchor(self.checked) * self.scale,
                Gesture::Released { .. } => true,
                Gesture::Settling(_) => self.reduced,
                _ => false,
            }
    }

    pub(super) fn geometry(&self) -> Result<[f32; 3], RippleError> {
        let size = self.size_px.trunc().max(0.0);
        let height = D::TRACK_HEIGHT_DP * self.scale;
        let start = (height * 0.5 + self.offset_px - self.size_px * 0.5).trunc();
        let top = ((height.round() - size) * 0.5).round();
        let result = [start, top, size].map(|v| v / self.scale);
        if result.into_iter().all(f32::is_finite) {
            Ok(result)
        } else {
            Err(RippleError::UnrepresentableSample)
        }
    }

    fn advance(&mut self, now: Duration) -> Result<(), RippleError> {
        self.diameter =
            self.diameter
                .retarget(self.target_size_px, self.spec, now, self.reduced)?;
        self.size_px = self.diameter.sample(now)?.0;
        self.position = match self.gesture {
            Gesture::Dragging { offset, .. } => ScalarMotion::Rest(offset * self.scale),
            Gesture::Released { offset, velocity } => {
                let value = settle(offset, velocity);
                self.gesture = Gesture::Settling(value);
                let target = anchor(value);
                if target == offset {
                    ScalarMotion::Rest(target * self.scale)
                } else {
                    ScalarMotion::start(
                        offset * self.scale,
                        target * self.scale,
                        velocity * self.scale,
                        self.spec,
                        now,
                        self.reduced,
                    )?
                }
            }
            Gesture::Settling(_) | Gesture::Settled(_) => self.position,
            _ => self.position.retarget(
                anchor(self.checked) * self.scale,
                self.spec,
                now,
                self.reduced,
            )?,
        };
        self.offset_px = self.position.sample(now)?.0;
        if let Gesture::Settling(value) = self.gesture {
            // SnapFlingBehavior stops on first crossing. Programmatic changes
            // use animateTo, which intentionally permits spring overshoot.
            let end = TRAVEL * self.scale;
            self.offset_px = self.offset_px.clamp(0.0, end);
            if !self.position.running(now) || self.offset_px == self.position.target() {
                self.position = ScalarMotion::Rest(self.position.target());
                self.gesture = if value == self.checked {
                    Gesture::Idle
                } else {
                    Gesture::Settled(value)
                };
            }
        }
        Ok(())
    }
}

fn diameter(
    checked: bool,
    has_content: bool,
    enabled: bool,
    source: &PressInteractionSource,
) -> f32 {
    if enabled && (source.is_pressed() || source.is_active(StateLayer::Dragged)) {
        D::PRESSED_THUMB_DIAMETER_DP
    } else if checked || has_content {
        D::CHECKED_THUMB_DIAMETER_DP
    } else {
        D::UNCHECKED_THUMB_DIAMETER_DP
    }
}

fn anchor(checked: bool) -> f32 {
    if checked { TRAVEL } else { 0.0 }
}

fn settle(offset: f32, velocity: f32) -> bool {
    if offset == 0.0 || offset == TRAVEL {
        offset == TRAVEL
    } else if velocity.abs() >= FLING_VELOCITY {
        velocity > 0.0
    } else {
        offset > TRAVEL / 2.0 || (offset == TRAVEL / 2.0 && velocity >= 0.0)
    }
}
