// Copyright 2023-2026 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! SheetDefaults.kt, BottomSheet.kt and ModalBottomSheet.kt, Material3 1.6.0-alpha03.

use std::{
    cell::{Cell, RefCell},
    collections::BTreeSet,
    fmt,
    rc::Rc,
    time::Duration,
};

use rune::{Cx, Tx};

use crate::motion::{MotionError, MotionScheme, ScalarMotion};
use crate::theme::ThemeValues;

mod drag;
use SheetValue::{Expanded, Hidden, PartiallyExpanded};
use drag::Anchors;

/// Resting positions of a bottom sheet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SheetValue {
    #[default]
    Hidden,
    /// Half the content height is visible, up to half the parent height.
    PartiallyExpanded,
    Expanded,
}

/// A value required by [`SheetState::with_enabled_values`] was missing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SheetStateError {
    ExpandedDisabled,
    InitialValueDisabled,
}

impl fmt::Display for SheetStateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::ExpandedDisabled => "Expanded must be enabled",
            Self::InitialValueDisabled => "the initial sheet value must be enabled",
        })
    }
}

impl std::error::Error for SheetStateError {}

/// Shared, retained state for one inline or modal sheet. Clones address the same sheet.
///
/// Request a transition in a handler and schedule an application poll with
/// `Tx::request_poll`. Return [`poll`](Self::poll)'s result from the poll hook,
/// and consume [`take_dismissed`](Self::take_dismissed) there. Without nonempty
/// bounds, opening waits for measurement and hiding completes immediately.
/// A disabled or vetoed request leaves the existing transition alone.
///
/// Rune arbitrates vertical drags with descendants. Its scroll views can claim
/// the gesture; Rune has no Compose-style nested pre/post scroll or residual
/// fling callbacks. Hosts with a custom scroll pipeline can forward user input
/// through [`on_pre_scroll`](Self::on_pre_scroll) and its companion methods.
/// Slop and velocity estimation follow Rune. The view tracks
/// predictive back progress and calls [`back`](Self::back) on commit.
#[derive(Clone)]
pub struct SheetState(Rc<Inner>);

struct Inner {
    enabled: BTreeSet<SheetValue>,
    confirm: RefCell<Rc<dyn Fn(SheetValue) -> bool>>,
    frame: Cell<Frame>,
}

#[derive(Clone, Copy)]
enum Action {
    Show,
    Hide,
    Dismiss,
    Fling(f32),
}

#[derive(Clone, Copy)]
enum Activity {
    Idle,
    Dragging { last_y: f32 },
    NestedScroll,
    Moving { to: SheetValue, action: Action },
}

#[derive(Clone, Copy)]
struct Frame {
    anchors: Anchors,
    // SheetState.currentValue maps to Foundation's settledValue, whereas
    // isVisible observes its currentValue as each crossing is accepted.
    settled: SheetValue,
    accepted: SheetValue,
    activity: Activity,
    modal: bool,
    auto_show: bool,
    reduced: bool,
    scheme: MotionScheme,
    // Publish logical points, but evaluate the position spring in pixels so
    // its visibility threshold matches Compose at different densities.
    offset: f32,
    position: ScalarMotion,
    alpha: f32,
    scrim: ScalarMotion,
    dismissed: bool,
    dirty: bool,
}

impl Default for SheetState {
    fn default() -> Self {
        Self::new(Hidden)
    }
}

impl SheetState {
    /// Enables all three values, including partial expansion for short sheets.
    pub fn new(initial: SheetValue) -> Self {
        Self::with_enabled_values(initial, [Hidden, PartiallyExpanded, Expanded])
            .expect("all sheet values are enabled")
    }

    /// Both `Expanded` and `initial` must be in the set.
    pub fn with_enabled_values(
        initial: SheetValue,
        enabled_values: impl IntoIterator<Item = SheetValue>,
    ) -> Result<Self, SheetStateError> {
        let enabled: BTreeSet<_> = enabled_values.into_iter().collect();
        if !enabled.contains(&Expanded) {
            return Err(SheetStateError::ExpandedDisabled);
        }
        if !enabled.contains(&initial) {
            return Err(SheetStateError::InitialValueDisabled);
        }
        Ok(Self(Rc::new(Inner {
            enabled,
            confirm: RefCell::new(Rc::new(|_| true)),
            frame: Cell::new(Frame::new(initial)),
        })))
    }

    pub fn enabled_values(&self) -> &BTreeSet<SheetValue> {
        &self.0.enabled
    }

    /// Install a veto for programmatic and user transitions, shared by all
    /// clones. Crossing an anchor during motion can also invoke this callback.
    /// A rejected release settles back to its last resting value.
    #[must_use]
    pub fn confirm_value_change(self, confirm: impl Fn(SheetValue) -> bool + 'static) -> Self {
        self.0.confirm.replace(Rc::new(confirm));
        self
    }

    /// Last settled value, unchanged throughout a drag or animation.
    pub fn current_value(&self) -> SheetValue {
        self.0.frame.get().settled
    }

    /// Pending destination, or the nearest anchor while dragging.
    pub fn target_value(&self) -> SheetValue {
        self.0.frame.get().target()
    }

    /// Visibility follows the last accepted anchor crossing during motion.
    pub fn is_visible(&self) -> bool {
        self.0.frame.get().accepted != Hidden
    }

    pub fn has_expanded_state(&self) -> bool {
        self.0.frame.get().anchors.measured()
    }

    pub fn has_partially_expanded_state(&self) -> bool {
        self.has_expanded_state() && self.0.enabled.contains(&PartiallyExpanded)
    }

    /// Includes a queued transition waiting for its first poll.
    pub fn is_animation_running(&self) -> bool {
        matches!(self.0.frame.get().activity, Activity::Moving { .. })
    }

    /// Top of the sheet relative to its parent in logical points. Zero before
    /// first layout. Spatial motion can briefly overshoot the expanded anchor.
    pub fn offset(&self) -> f32 {
        self.0.frame.get().offset
    }

    /// Multiplier for the modal scrim color's alpha, zero for inline sheets.
    pub fn scrim_alpha(&self) -> f32 {
        self.0.frame.get().alpha
    }

    pub fn show(&self) {
        let to = if self.0.enabled.contains(&PartiallyExpanded) {
            PartiallyExpanded
        } else {
            Expanded
        };
        self.request(to, Action::Show);
    }

    pub fn expand(&self) {
        self.request(Expanded, Action::Show);
    }

    pub fn partial_expand(&self) {
        self.request(PartiallyExpanded, Action::Hide);
    }

    /// Programmatic hiding does not generate a dismissal event.
    pub fn hide(&self) {
        self.request(Hidden, Action::Hide);
    }

    /// User dismissal, for example from a scrim click.
    pub fn dismiss(&self) {
        self.request(Hidden, Action::Dismiss);
    }

    /// Back collapses an expanded sheet one step before dismissing it.
    pub fn back(&self) {
        if let Some((to, action)) = self.back_destination() {
            self.request(to, action);
        }
    }

    pub(super) fn can_go_back(&self) -> bool {
        self.back_destination().is_some()
    }

    fn back_destination(&self) -> Option<(SheetValue, Action)> {
        if !self.is_visible() {
            None
        } else if self.current_value() == Expanded && self.has_partially_expanded_state() {
            Some((PartiallyExpanded, Action::Hide))
        } else {
            self.0
                .enabled
                .contains(&Hidden)
                .then_some((Hidden, Action::Dismiss))
        }
    }

    pub fn activate_handle(&self) {
        match self.current_value() {
            Hidden => self.show(),
            PartiallyExpanded => self.expand(),
            Expanded => self.dismiss(),
        }
    }

    fn confirms(&self, to: SheetValue) -> bool {
        // The callback can read the state or replace itself through a clone.
        let confirm = self.0.confirm.borrow().clone();
        confirm(to)
    }

    fn request(&self, to: SheetValue, action: Action) {
        if !self.0.enabled.contains(&to) {
            return;
        }
        let accepted = self.confirms(to);
        let mut frame = self.0.frame.get();
        // A pre-layout entrance attempt (even a veto) or an accepted close
        // takes precedence over the modal's one automatic entrance.
        if accepted || to != Hidden {
            frame.auto_show = false;
        }
        if accepted {
            frame.activity = Activity::Moving { to, action };
            if to == Hidden && !frame.anchors.measured() {
                frame.finish();
            }
        } else if matches!(action, Action::Fling(_)) {
            frame.activity = Activity::Moving {
                to: frame.settled,
                action,
            };
        } else {
            self.0.frame.set(frame);
            return;
        }
        frame.dirty = true;
        self.0.frame.set(frame);
    }

    /// Consume a completed user dismissal exactly once. Interrupted and vetoed
    /// transitions do not produce an event.
    pub fn take_dismissed(&self) -> bool {
        let mut frame = self.0.frame.get();
        let dismissed = std::mem::take(&mut frame.dismissed);
        self.0.frame.set(frame);
        dismissed
    }

    /// On removal, cancel motion and input, discard measurements and rearm
    /// modal entrance. Preserve the last settled value for restoration.
    pub fn clear(&self) {
        self.0.frame.set(Frame::new(self.current_value()));
    }

    pub(super) fn sync<S: 'static>(
        &self,
        cx: &mut Cx<S>,
        parent_height: f32,
        sheet_height: f32,
        modal: bool,
    ) {
        let mut frame = self.0.frame.get();
        frame.scheme = *ThemeValues::current(cx).motion_scheme;
        frame.reduced = cx.is_reduced_motion();
        let anchors = Anchors::new(parent_height, sheet_height, cx.env().scale, &self.0.enabled);
        let mounting = modal && anchors.measured() && !frame.modal;
        let show = mounting && frame.auto_show && frame.settled == Hidden;
        if anchors != frame.anchors {
            frame.resize(anchors);
        }
        frame.modal = modal && anchors.measured();
        if mounting {
            frame.auto_show = false;
        }
        if !frame.modal || mounting {
            frame.alpha = f32::from(frame.modal && frame.settled != Hidden);
            frame.scrim = ScalarMotion::Rest(frame.alpha);
        }
        self.publish_movement(frame);
        if show {
            self.show();
        }
        let mut frame = self.0.frame.get();
        if frame.reduced && frame.anchors.measured() {
            frame.finish();
            frame.alpha = frame.scrim_target();
            frame.scrim = ScalarMotion::Rest(frame.alpha);
            self.0.frame.set(frame);
        }
    }

    /// A running trajectory schedules its own wakes. Only newly queued work
    /// and completions outside poll need the view to start another poll.
    pub(super) fn needs_poll_after_build(&self) -> bool {
        let frame = self.0.frame.get();
        frame.dirty && (frame.anchors.measured() || frame.dismissed)
    }

    /// Advance both trajectories on Rune's scaled clock. Returns whether to
    /// rebuild. An invalid sample leaves both previous trajectories intact.
    pub fn poll(&self, tx: &mut Tx) -> Result<bool, MotionError> {
        let mut frame = self.0.frame.get();
        if !frame.anchors.measured() {
            let changed =
                frame.dirty && (frame.dismissed || matches!(frame.activity, Activity::Idle));
            frame.dirty = false;
            self.0.frame.set(frame);
            return Ok(changed);
        }
        if !frame.dirty
            && matches!(frame.activity, Activity::Idle)
            && matches!(frame.scrim, ScalarMotion::Rest(_))
        {
            return Ok(false);
        }
        if !tx.window_visible() {
            frame.cancel_drag();
            self.0.frame.set(frame);
            return Ok(false);
        }
        let now = Duration::try_from_secs_f64(tx.t()).map_err(|_| MotionError::InvalidTime)?;
        let before = (frame.offset, frame.alpha, frame.settled);
        frame.advance(now)?;
        let changed = frame.dirty || before != (frame.offset, frame.alpha, frame.settled);
        frame.dirty = false;
        if frame.position.running(now) || frame.scrim.running(now) {
            tx.wake_after(Duration::ZERO);
        }
        self.publish_movement(frame);
        Ok(changed)
    }
}

impl Frame {
    fn new(settled: SheetValue) -> Self {
        Self {
            anchors: Anchors::default(),
            settled,
            accepted: settled,
            activity: Activity::Idle,
            modal: false,
            auto_show: true,
            reduced: false,
            scheme: MotionScheme::expressive(),
            offset: 0.0,
            position: ScalarMotion::Rest(0.0),
            alpha: 0.0,
            scrim: ScalarMotion::Rest(0.0),
            dismissed: false,
            dirty: false,
        }
    }

    fn target(&self) -> SheetValue {
        match self.activity {
            Activity::Idle => self.settled,
            Activity::Dragging { .. } | Activity::NestedScroll => self.anchors.closest(self.offset),
            Activity::Moving { to, .. } => to,
        }
    }

    fn scrim_target(&self) -> f32 {
        f32::from(self.modal && self.target() != Hidden)
    }

    fn resize(&mut self, anchors: Anchors) {
        let old = std::mem::replace(&mut self.anchors, anchors);
        if !old.measured() || !anchors.measured() || matches!(self.activity, Activity::Idle) {
            self.accepted = self.settled;
            self.offset = anchors.at(self.settled);
            // A lost measurement ends input. Opening can resume from the
            // settled anchor on remeasurement; closing needs no geometry.
            match self.activity {
                Activity::Moving { to: Hidden, .. } if !anchors.measured() => self.finish(),
                Activity::Moving { .. } if anchors.measured() => self.dirty = true,
                Activity::Dragging { .. } | Activity::NestedScroll => {
                    self.activity = Activity::Idle
                }
                _ => {}
            }
        } else if matches!(self.activity, Activity::Moving { .. }) && old.scale == anchors.scale {
            // Insets and content can change on successive frames. Retarget
            // from the running sample and velocity on the next scaled poll.
            return;
        } else {
            self.offset = anchors.clamp(self.offset);
            // A resize during a stationary drag can change the scrim target.
            self.dirty |= self.scrim.target() != self.scrim_target();
        }
        self.position = ScalarMotion::Rest(self.offset * anchors.scale);
    }

    fn finish(&mut self) {
        if let Activity::Moving { to, action } = self.activity {
            self.dismissed |= to == Hidden && matches!(action, Action::Dismiss | Action::Fling(_));
            self.settled = to;
            self.accepted = to;
            self.activity = Activity::Idle;
            self.offset = self.anchors.at(to);
            self.position = ScalarMotion::Rest(self.offset * self.anchors.scale);
            self.dirty = true;
        }
    }

    fn advance(&mut self, now: Duration) -> Result<(), MotionError> {
        if let Activity::Moving { to, action } = self.activity {
            let scale = self.anchors.scale;
            let end = self.anchors.at(to);
            let target = end * scale;
            let spatial = self.scheme.default_spatial;
            self.position = match action {
                Action::Fling(v) if matches!(self.position, ScalarMotion::Rest(from) if from != target) => {
                    ScalarMotion::start(
                        self.offset * scale,
                        target,
                        v * scale,
                        spatial,
                        now,
                        self.reduced,
                    )?
                }
                Action::Show | Action::Fling(_) => {
                    self.position.retarget(target, spatial, now, self.reduced)?
                }
                Action::Hide | Action::Dismiss => {
                    self.position
                        .retarget(target, self.scheme.fast_effects, now, self.reduced)?
                }
            };
            let offset = self.position.sample(now)?.0 / scale;
            if !offset.is_finite() {
                return Err(MotionError::UnrepresentableSample);
            }
            // SnapFlingBehavior stops at the first crossing. Programmatic
            // animateTo permits spatial spring overshoot.
            let fling = matches!(action, Action::Fling(_));
            let crossed = offset == end || (self.offset < end) != (offset < end);
            if !self.position.running(now) || (fling && crossed) {
                self.finish();
            } else {
                self.offset = if fling {
                    self.anchors.clamp(offset)
                } else {
                    offset
                };
            }
        }
        let target = self.scrim_target();
        if self.scrim.target() != target {
            self.scrim =
                self.scrim
                    .retarget(target, self.scheme.default_effects, now, self.reduced)?;
        }
        self.alpha = self.scrim.sample(now)?.0.clamp(0.0, 1.0);
        if !self.scrim.running(now) {
            self.scrim = ScalarMotion::Rest(target);
        }
        Ok(())
    }
}
