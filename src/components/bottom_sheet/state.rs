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
    revision: Cell<u64>,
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
    // A close can interrupt entrance before there is a visible resting value.
    interrupted_show: Option<SheetValue>,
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
            revision: Cell::new(0),
        })))
    }

    pub fn enabled_values(&self) -> &BTreeSet<SheetValue> {
        &self.0.enabled
    }

    /// Install a veto for programmatic and user transitions, shared by all
    /// clones. The callback can run at request, anchor crossings and completion,
    /// including when motion is reduced. A veto at completion restores the
    /// last resting value or resumes an interrupted entrance, without sending
    /// a dismissal.
    #[must_use]
    pub fn confirm_value_change(self, confirm: impl Fn(SheetValue) -> bool + 'static) -> Self {
        self.0.confirm.replace(Rc::new(confirm));
        self
    }

    /// Last settled value, unchanged throughout a drag or animation.
    pub fn current_value(&self) -> SheetValue {
        self.0.frame.get().settled
    }

    /// Programmatic destination, or the nearest anchor during a drag or fling.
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

    /// A targeted animation, including one waiting for its first poll. Keep
    /// polling during drags and flings too: these have no explicit drag target.
    pub fn is_animation_running(&self) -> bool {
        self.0.frame.get().animation_target().is_some()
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

    fn store(&self, frame: Frame) {
        self.0.revision.set(self.0.revision.get().wrapping_add(1));
        self.0.frame.set(frame);
    }

    // A callback may read the state, replace the policy, or even clear or
    // retarget the sheet through a clone. Never publish over a newer operation.
    fn confirms(&self, to: SheetValue) -> Option<bool> {
        let revision = self.0.revision.get();
        let confirm = self.0.confirm.borrow().clone();
        let accepted = confirm(to);
        (self.0.revision.get() == revision).then_some(accepted)
    }

    fn request(&self, to: SheetValue, action: Action) {
        if !self.0.enabled.contains(&to) {
            return;
        }
        let Some(accepted) = self.confirms(to) else {
            return;
        };
        let mut frame = self.0.frame.get();
        if accepted {
            // A second close of a sheet already hidden cannot dismiss it
            // again. A first pre-layout close can still cancel auto-show.
            if to == Hidden
                && frame.settled == Hidden
                && matches!(frame.activity, Activity::Idle)
                && (!frame.auto_show || frame.anchors.measured())
            {
                return;
            }
            // Reopening supersedes any unconsumed dismissal from the old presentation.
            frame.dismissed = false;
            if to != Hidden {
                frame.interrupted_show = None;
            } else if frame.settled == Hidden && frame.target() != Hidden {
                frame.interrupted_show = Some(frame.target());
            }
            frame.activity = Activity::Moving { to, action };
        } else if matches!(action, Action::Fling(_)) {
            frame.activity = Activity::Moving {
                to: frame.settled,
                action,
            };
        } else {
            // A pre-layout entrance attempt (even a veto) takes precedence
            // over the modal's one automatic entrance.
            if to != Hidden && frame.auto_show {
                frame.auto_show = false;
                self.store(frame);
            }
            return;
        }
        if matches!(action, Action::Fling(_)) {
            // A nested release can interrupt an animation without a prior
            // scroll delta. Start with the release velocity in that case too.
            frame.position = ScalarMotion::Rest(frame.offset * frame.anchors.scale);
        }
        frame.auto_show = false;
        frame.dirty = true;
        if to == Hidden && !frame.anchors.measured() && !self.try_finish(&mut frame) {
            return;
        }
        self.store(frame);
    }

    // All completion paths, including loss of measurement, use the current
    // policy. A previously accepted crossing is not permission to settle.
    // False means the callback replaced this operation; discard its sample.
    fn try_finish(&self, frame: &mut Frame) -> bool {
        let Activity::Moving { to, action } = frame.activity else {
            return true;
        };
        // Let the callback observe the validated final offset and, for an
        // untargeted fling, its nearest anchor. Settlement is still pending.
        frame.offset = frame.anchors.at(to);
        frame.position = ScalarMotion::Rest(frame.offset * frame.anchors.scale);
        self.store(*frame);
        let Some(accepted) = self.confirms(to) else {
            return false;
        };
        let interrupted = frame.interrupted_show.take();
        frame.dirty = true;
        if accepted {
            frame.dismissed = to == Hidden && matches!(action, Action::Dismiss | Action::Fling(_));
            frame.settled = to;
        } else if let Some(entrance) = interrupted {
            // Hidden was the last resting value. Resume the entrance instead,
            // subject to its own final confirmation. Taking interrupted_show
            // above limits a reduced-motion retry to this one entrance.
            frame.activity = Activity::Moving {
                to: entrance,
                action: Action::Show,
            };
            if frame.reduced && frame.anchors.measured() {
                frame.snap_scrim();
                return self.try_finish(frame);
            }
            return true;
        }
        frame.activity = Activity::Idle;
        frame.accepted = frame.settled;
        if !accepted {
            frame.offset = frame.anchors.at(frame.settled);
            frame.position = ScalarMotion::Rest(frame.offset * frame.anchors.scale);
        }
        // The view removes the scrim on close. A fast fling can finish on
        // the same sample that would otherwise start an invisible fade.
        if !accepted || frame.settled == Hidden {
            frame.snap_scrim();
        }
        true
    }

    /// Consume a completed user dismissal exactly once. Interrupted and vetoed
    /// transitions do not produce an event.
    pub fn take_dismissed(&self) -> bool {
        let mut frame = self.0.frame.get();
        if !frame.dismissed {
            return false;
        }
        frame.dismissed = false;
        self.store(frame);
        true
    }

    /// On removal, cancel motion and input, discard measurements and rearm
    /// modal entrance. Preserve the last settled value for restoration.
    pub fn clear(&self) {
        self.store(Frame::new(self.current_value()));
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
        let snap = if frame.anchors.measured() {
            frame.reduced
        } else {
            matches!(frame.activity, Activity::Moving { to: Hidden, .. })
        };
        if snap && self.try_finish(&mut frame) {
            frame.snap_scrim();
            self.store(frame);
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
        if !frame.dirty
            && matches!(frame.activity, Activity::Idle)
            && matches!(frame.scrim, ScalarMotion::Rest(_))
        {
            return Ok(false);
        }
        if !tx.window_visible() {
            if frame.cancel_drag() {
                self.store(frame);
            }
            return Ok(false);
        }
        if !frame.anchors.measured() {
            // A queued opening needs one build to mount measurable content.
            // Wait for sync to restart motion once geometry is available.
            let changed = std::mem::take(&mut frame.dirty);
            if changed {
                self.store(frame);
            }
            return Ok(changed);
        }
        let now = Duration::try_from_secs_f64(tx.t()).map_err(|_| MotionError::InvalidTime)?;
        let before = (frame.offset, frame.alpha, frame.settled);
        let finished = frame.advance_position(now)?;
        frame.advance_scrim(now)?;
        if finished && !self.try_finish(&mut frame) {
            // A replacement request made during confirmation still needs a poll.
            if self.needs_poll_after_build() {
                tx.request_poll();
            }
            return Ok(true);
        }
        let changed = frame.dirty || before != (frame.offset, frame.alpha, frame.settled);
        frame.dirty = false;
        self.publish_movement(frame);
        let latest = self.0.frame.get();
        if latest.dirty
            || matches!(latest.activity, Activity::Moving { .. })
            || latest.scrim.running(now)
        {
            tx.wake_after(Duration::ZERO);
        }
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
            interrupted_show: None,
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

    // Foundation's untargeted anchoredDrag used for flinging has a private
    // snap destination. Only animateTo sets dragTarget and can be caught on Down.
    fn animation_target(&self) -> Option<SheetValue> {
        match self.activity {
            Activity::Moving {
                to,
                action: Action::Show | Action::Hide | Action::Dismiss,
            } => Some(to),
            _ => None,
        }
    }

    fn target(&self) -> SheetValue {
        if let Some(target) = self.animation_target() {
            target
        } else if matches!(self.activity, Activity::Idle) || !self.anchors.measured() {
            self.settled
        } else {
            self.anchors.closest(self.offset)
        }
    }

    fn scrim_target(&self) -> f32 {
        f32::from(self.modal && self.target() != Hidden)
    }

    fn snap_scrim(&mut self) {
        self.alpha = self.scrim_target();
        self.scrim = ScalarMotion::Rest(self.alpha);
    }

    fn resize(&mut self, anchors: Anchors) {
        let old = std::mem::replace(&mut self.anchors, anchors);
        if !old.measured() || !anchors.measured() || matches!(self.activity, Activity::Idle) {
            self.accepted = self.settled;
            self.offset = anchors.at(self.settled);
            // A lost measurement ends input. Opening can resume from the
            // settled anchor on remeasurement; closing needs no geometry.
            match self.activity {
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

    fn advance_position(&mut self, now: Duration) -> Result<bool, MotionError> {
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
                // Stage the endpoint so a fling that skipped its midpoint
                // samples the correct scrim before confirming completion.
                self.offset = end;
                return Ok(true);
            }
            self.offset = if fling {
                self.anchors.clamp(offset)
            } else {
                offset
            };
        }
        Ok(false)
    }

    fn advance_scrim(&mut self, now: Duration) -> Result<(), MotionError> {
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
