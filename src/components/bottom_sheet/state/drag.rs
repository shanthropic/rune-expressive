// Copyright 2023-2026 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Vertical specialization of Foundation's AnchoredDraggable and sheet fling behavior.

use std::collections::BTreeSet;

use rune::{Drag, El, Phase, Tx};

use super::{Action, Activity, Expanded, Frame, Hidden, PartiallyExpanded, SheetState, SheetValue};
use crate::motion::ScalarMotion;

const POSITION_THRESHOLD: f32 = 56.0;
const VELOCITY_THRESHOLD: f32 = 125.0;
const DAMPENING_ZONE: f32 = 125.0;
// Rune supplies velocity in logical window points/s but no platform ViewConfiguration.
// Use Android's default maximum in the same units.
const MAX_FLING_VELOCITY: f32 = 8000.0;

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Anchors {
    parent: f32,
    height: f32,
    pub(super) scale: f32,
    partial: bool,
    hidden: bool,
}

impl Anchors {
    pub(super) fn new(
        parent: f32,
        height: f32,
        scale: f32,
        enabled: &BTreeSet<SheetValue>,
    ) -> Self {
        if !scale.is_finite()
            || scale <= 0.0
            || !scale.recip().is_finite()
            || !parent.is_finite()
            || parent <= 0.0
            || !(parent * scale).is_finite()
        {
            return Self::default();
        }
        Self {
            parent,
            height: if height.is_finite() {
                height.clamp(0.0, parent)
            } else {
                0.0
            },
            scale,
            partial: enabled.contains(&PartiallyExpanded),
            hidden: enabled.contains(&Hidden),
        }
    }

    pub(super) fn measured(self) -> bool {
        self.height > 0.0
    }

    pub(super) fn at(self, value: SheetValue) -> f32 {
        match value {
            Hidden => self.parent,
            PartiallyExpanded => self.parent - self.height * 0.5,
            Expanded => self.parent - self.height,
        }
    }

    fn bottom(self) -> SheetValue {
        if self.hidden {
            Hidden
        } else if self.partial {
            PartiallyExpanded
        } else {
            Expanded
        }
    }

    pub(super) fn clamp(self, offset: f32) -> f32 {
        offset.clamp(self.at(Expanded), self.at(self.bottom()))
    }

    fn bounds(self, offset: f32) -> (SheetValue, SheetValue) {
        if self.partial && offset <= self.at(PartiallyExpanded) {
            (Expanded, PartiallyExpanded)
        } else if self.partial {
            (PartiallyExpanded, self.bottom())
        } else {
            (Expanded, self.bottom())
        }
    }

    pub(super) fn closest(self, offset: f32) -> SheetValue {
        let (upper, lower) = self.bounds(offset);
        // Ties go to the last anchor inserted by BottomSheet.kt (higher on screen).
        if offset - self.at(upper) <= self.at(lower) - offset {
            upper
        } else {
            lower
        }
    }

    // AnchoredDragScope.dragTo compares the distance from the accepted anchor
    // to half the span around the new offset. At a midpoint the direction of
    // travel decides the crossing, independently of closest()'s tie break.
    fn crossing(self, accepted: SheetValue, offset: f32, forward: bool) -> Option<SheetValue> {
        let offset = self.clamp(offset);
        if offset == self.at(accepted) {
            return None;
        }
        let (upper, lower) = self.bounds(offset);
        let span = self.at(lower) - self.at(upper);
        let next = if offset == self.at(upper) {
            upper
        } else if offset == self.at(lower) {
            lower
        } else if (offset - self.at(accepted)).abs() < span * 0.5 {
            return None;
        } else if forward {
            lower
        } else {
            upper
        };
        (next != accepted).then_some(next)
    }

    fn release_velocity(self, offset: f32, velocity: f32) -> f32 {
        let mut safe = velocity.clamp(-MAX_FLING_VELOCITY, MAX_FLING_VELOCITY);
        if self.hidden && safe > 0.0 {
            let distance = (self.parent - offset).max(0.0);
            if distance < DAMPENING_ZONE {
                let factor = distance / DAMPENING_ZONE;
                safe *= factor * factor;
                // Even a tiny sheet can still be flung to the bottom.
                if velocity >= VELOCITY_THRESHOLD {
                    safe = safe.max(VELOCITY_THRESHOLD);
                }
            }
        }
        safe
    }

    fn settle(self, offset: f32, velocity: f32) -> SheetValue {
        let (upper, lower) = self.bounds(offset);
        if velocity == 0.0 || offset == self.at(upper) || offset == self.at(lower) {
            return self.closest(offset);
        }
        // Foundation measures a slow release from the anchor behind the
        // instantaneous travel direction, even after crossing a middle anchor.
        let (from, to) = if velocity > 0.0 {
            (upper, lower)
        } else {
            (lower, upper)
        };
        if velocity.abs() >= VELOCITY_THRESHOLD
            || (self.at(from) - offset).abs() >= POSITION_THRESHOLD
        {
            to
        } else {
            from
        }
    }
}

impl SheetState {
    pub(super) fn publish_movement(&self, mut frame: Frame) {
        // Publish only validated samples, and let the callback see the new
        // offset with the previous accepted anchor, as in dragTo.
        let previous = self.0.frame.get();
        self.store(frame);
        if !frame.anchors.measured() || matches!(frame.activity, Activity::Idle) {
            return;
        }
        let forward = if frame.anchors != previous.anchors {
            // Resizing can move the anchors beneath a stationary pointer.
            frame.offset > frame.anchors.at(frame.accepted)
        } else if frame.offset != previous.offset {
            frame.offset > previous.offset
        } else {
            return;
        };
        let Some(next) = frame
            .anchors
            .crossing(frame.accepted, frame.offset, forward)
        else {
            return;
        };
        if self.confirms(next) == Some(true) {
            frame.accepted = next;
            self.store(frame);
        }
    }

    /// Custom child scroll pipelines only: offer upward user input before the
    /// child. Positive Y points down. Returns the consumed delta in logical
    /// points. Forward only while gestures are enabled, never from a native
    /// scroll offset observer or a momentum callback. Request a poll after
    /// changes in a `live_only` handler.
    pub fn on_pre_scroll(&self, available_y: f32) -> f32 {
        if available_y < 0.0 {
            self.on_post_scroll(available_y)
        } else {
            0.0
        }
    }

    /// Offer remaining user input in either direction after the child.
    /// Subtract the returned consumption from the delta passed up the tree.
    pub fn on_post_scroll(&self, available_y: f32) -> f32 {
        let mut frame = self.0.frame.get();
        if !frame.accepts_nested_input() || !available_y.is_finite() || available_y == 0.0 {
            return 0.0;
        }
        let consumed = frame.drag_by(available_y);
        if consumed != 0.0 {
            frame.activity = Activity::NestedScroll;
            self.publish_movement(frame);
        }
        consumed
    }

    /// Offer release velocity (logical points/s) before the child flings.
    /// A sheet below its expanded anchor takes the entire upward component.
    pub fn on_pre_fling(&self, available_y: f32, tx: &mut Tx) -> f32 {
        if !tx.window_visible() {
            self.cancel_nested_scroll(tx);
            return 0.0;
        }
        let frame = self.0.frame.get();
        if available_y.is_finite()
            && available_y < 0.0
            && frame.accepts_nested_input()
            && frame.offset > frame.anchors.at(Expanded)
        {
            self.release(&frame, available_y, tx);
            available_y
        } else {
            0.0
        }
    }

    /// Settle with velocity left after the child. Forward zero too: a released
    /// drag between anchors still needs to settle. Rune runs the animation in
    /// subsequent polls, so residual velocity cannot be returned synchronously.
    pub fn on_post_fling(&self, available_y: f32, tx: &mut Tx) {
        if !tx.window_visible() {
            self.cancel_nested_scroll(tx);
            return;
        }
        let mut frame = self.0.frame.get();
        if !frame.accepts_nested_input() || !available_y.is_finite() {
            return;
        }
        if available_y == 0.0 {
            // A pre-fling can still be in flight when the child returns zero.
            if !matches!(frame.activity, Activity::NestedScroll) {
                return;
            }
            if frame.offset == frame.anchors.at(frame.settled) {
                frame.activity = Activity::Idle;
                frame.accepted = frame.settled;
                self.store(frame);
                return;
            }
        }
        self.release(&frame, available_y, tx);
    }

    /// On cancellation or disabling gestures mid-scroll, return to the last
    /// settled anchor instead of forwarding a release velocity.
    pub fn cancel_nested_scroll(&self, tx: &mut Tx) {
        let mut frame = self.0.frame.get();
        if matches!(frame.activity, Activity::NestedScroll) {
            frame.cancel_drag();
            self.store(frame);
            if tx.window_visible() {
                tx.request_poll();
            }
        }
    }

    fn release(&self, frame: &Frame, velocity: f32, tx: &mut Tx) {
        let velocity = frame.anchors.release_velocity(frame.offset, velocity);
        let target = frame.anchors.settle(frame.offset, velocity);
        self.request(target, Action::Fling(velocity));
        tx.request_poll();
    }

    pub(in crate::components::bottom_sheet) fn bind_drag(&self, el: El) -> El {
        if self.current_value() == Hidden || !self.has_expanded_state() || self.0.enabled.len() == 1
        {
            return el;
        }
        let state = self.clone();
        el.claims_drag_axis(false)
            .touch_drag_axis(false)
            .on_drag_any(move |drag, tx| state.drag(drag, tx))
    }

    fn drag(&self, drag: &mut Drag, tx: &mut Tx) {
        tx.live_only();
        let mut frame = self.0.frame.get();
        let velocity = drag.velocity()[1];
        if drag.cancelled()
            || !tx.window_visible()
            || ![drag.dx, drag.dy, velocity].into_iter().all(f32::is_finite)
        {
            // A pending press can be taken by a child scroll view. Only the
            // owner of a direct drag can cancel it; leave nested input alone.
            if drag.data > 0.0 && matches!(frame.activity, Activity::Dragging { .. }) {
                frame.cancel_drag();
                self.store(frame);
                if tx.window_visible() {
                    tx.request_poll();
                }
            }
            drag.data = -1.0;
            return;
        } else if drag.phase == Phase::Down {
            drag.data = 0.0;
            if frame.animation_target().is_none()
                || frame.settled == Hidden
                || !frame.anchors.measured()
            {
                return;
            }
            // Catch the position the user pressed, including a stationary
            // hold. Rune sends Down for a descendant only after axis handoff.
            drag.data = 1.0;
            frame.activity = Activity::Dragging { last_y: drag.dy };
            frame.position = ScalarMotion::Rest(frame.offset * frame.anchors.scale);
            frame.dirty = true;
        } else {
            if drag.data < 0.0 || frame.settled == Hidden || !frame.anchors.measured() {
                return;
            }
            if drag.data == 0.0 {
                let Some(fraction) = crate::interaction::drag_slop_fraction(drag) else {
                    return;
                };
                if drag.dy.abs() < drag.dx.abs() {
                    drag.data = -1.0;
                    return;
                }
                drag.data = 1.0;
                frame.activity = Activity::Dragging {
                    last_y: drag.dy * fraction,
                };
            }
            let Activity::Dragging { last_y } = frame.activity else {
                // An explicit request interrupted the gesture.
                return;
            };
            frame.drag_by(drag.dy - last_y);
            frame.activity = Activity::Dragging { last_y: drag.dy };
        }
        self.publish_movement(frame);
        let frame = self.0.frame.get();
        if drag.phase == Phase::Up && matches!(frame.activity, Activity::Dragging { .. }) {
            self.release(&frame, velocity, tx);
        } else {
            tx.request_poll();
        }
    }
}

impl Frame {
    fn accepts_nested_input(&self) -> bool {
        self.anchors.measured()
            && self.anchors.bottom() != Expanded
            && self.settled != Hidden
            && !matches!(self.activity, Activity::Dragging { .. })
    }

    // Consume deltas incrementally so a reversal at either bound takes
    // effect immediately, independently of excess finger travel.
    fn drag_by(&mut self, delta: f32) -> f32 {
        // Do not charge a child for correcting spatial spring overshoot.
        let before = self.anchors.clamp(self.offset);
        self.offset = self.anchors.clamp(before + delta);
        self.position = ScalarMotion::Rest(self.offset * self.anchors.scale);
        self.dirty = true;
        self.offset - before
    }

    pub(super) fn cancel_drag(&mut self) -> bool {
        if matches!(
            self.activity,
            Activity::Dragging { .. } | Activity::NestedScroll
        ) {
            self.activity = Activity::Moving {
                to: self.settled,
                action: Action::Fling(0.0),
            };
            self.dirty = true;
            return true;
        }
        false
    }
}
