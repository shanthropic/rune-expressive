// Copyright 2024 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Hoisted `WideNavigationRailState.kt` and the independent layout, dialog and
//! anchored drag animations in `WideNavigationRail.kt` (Material3 1.6.0-alpha03).
//! Rune supplies measured width on drag. Between builds the slide uses a
//! fraction of that travel, so spring completion can differ from pixel anchors.

use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use rune::{BackGestureEvent, BackSwipeEdge, Cx, Direction, Drag, Easing, El, Phase, Tx};

use super::{NavigationItemState, WideNavigationRailDefaults as D};
use crate::motion::{MotionScheme, MotionSpec, ScalarMotion, SpringSpec};
use crate::{
    MinimumInteractiveComponentSize, RippleError, ScrollViewport, SurfaceScope, ThemeValues,
};

// Predictive-back cancellation uses Animatable.animateTo's default spring.
const BACK_RETURN: MotionSpec = MotionSpec::Spring(SpringSpec {
    stiffness: 1500.0,
    damping_ratio: 1.0,
});

/// The two stable values of a wide navigation rail.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WideNavigationRailValue {
    #[default]
    Collapsed,
    Expanded,
}

impl WideNavigationRailValue {
    pub const fn is_expanded(self) -> bool {
        matches!(self, Self::Expanded)
    }
}

/// Retain one state per mounted rail. Clones share the target and item state.
/// The default is collapsed. For persistence save [`Self::target_value`] and
/// pass it to [`Self::new`] when restoring the rail.
#[derive(Clone)]
pub struct WideNavigationRailState(pub(super) Rc<Inner>);

pub(super) struct Inner {
    pub key: String,
    pub surface: SurfaceScope,
    pub modal_surface: SurfaceScope,
    pub viewport: OnceCell<ScrollViewport>,
    pub items: RefCell<Vec<NavigationItemState>>,
    /// Last inner width when content required the full-range animation.
    pub full_range_cap: Cell<Option<f32>>,
    target: Cell<WideNavigationRailValue>,
    motion: Cell<Option<Motion>>,
    generation: Cell<u64>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Presentation {
    Inline,
    Modal,
    Standalone,
}

#[derive(Clone, Copy)]
struct Lane {
    motion: ScalarMotion,
    value: f32,
}

impl Lane {
    fn rest(value: f32) -> Self {
        Self {
            motion: ScalarMotion::Rest(value),
            value,
        }
    }

    fn advance(
        &mut self,
        target: f32,
        spec: MotionSpec,
        now: Duration,
    ) -> Result<bool, RippleError> {
        let next = if self.motion.target() == target {
            self.motion
        } else {
            self.motion.retarget(target, spec, now, false)?
        };
        self.value = next.sample(now)?.0;
        let running = next.running(now);
        self.motion = if running {
            next
        } else {
            ScalarMotion::Rest(target)
        };
        Ok(running)
    }
}

#[derive(Clone, Copy, Default)]
enum Gesture {
    #[default]
    Idle,
    Pending,
    Dragging {
        last_dx: f32,
    },
}

impl Gesture {
    fn resolve(drag: &Drag, dx: f32) -> Self {
        if drag.touch() {
            // touch_drag_axis/claims_drag_axis deliver Move only once Rune has
            // resolved the horizontal drag. Project the radial touch slop onto
            // x once, without arbitrating the direction again.
            if drag.phase == Phase::Up {
                return Self::Idle;
            }
            let distance = dx.hypot(drag.dy);
            if !distance.is_finite() || distance == 0.0 {
                return Self::Pending;
            }
            return Self::Dragging {
                last_dx: dx * (crate::interaction::TOUCH_SLOP / distance).min(1.0),
            };
        }

        // A direct mouse press hears pre-threshold moves too.
        let slop = rune::drag_out::DRAG_THRESHOLD;
        if dx.abs() > slop && dx.abs() > drag.dy.abs() {
            Self::Dragging {
                last_dx: slop.copysign(dx),
            }
        } else if drag.dy.abs() > slop || drag.phase == Phase::Up {
            Self::Idle
        } else {
            Self::Pending
        }
    }
}

// A press can still be waiting for an axis decision while a slide is running.
// Only a claimed drag interrupts it.
#[derive(Clone, Copy)]
enum Slide {
    FollowState,
    Dismiss,
    Fling { expanded: bool },
}

#[derive(Clone, Copy)]
struct Motion {
    presentation: Presentation,
    scheme: MotionScheme,
    minimum: f32,
    scale: f32,
    reduced: bool,
    state: Lane,
    position: Lane,
    scrim: Lane,
    slide: Lane,
    slide_action: Slide,
    gesture: Gesture,
    back: Lane,
    backing: bool,
    width: Lane,
    full_range: Lane,
    spacing: Lane,
    height: Lane,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Frame {
    pub dialog: bool,
    pub expanded: bool,
    pub width: f32,
    pub full_range: f32,
    pub spacing: f32,
    pub height: f32,
    pub scrim: f32,
    pub slide: f32,
    pub back: f32,
}

impl Motion {
    fn rest(
        presentation: Presentation,
        scheme: MotionScheme,
        minimum: f32,
        scale: f32,
        reduced: bool,
        expanded: bool,
    ) -> Self {
        let layout = expanded || presentation == Presentation::Standalone;
        let state = Lane::rest(if expanded { 1.0 } else { 0.0 });
        Self {
            presentation,
            scheme,
            minimum,
            scale,
            reduced,
            state,
            position: state,
            scrim: state,
            slide: state,
            slide_action: Slide::FollowState,
            gesture: Gesture::Idle,
            back: Lane::rest(0.0),
            backing: false,
            width: Lane::rest(if layout {
                D::EXPANDED_MIN_WIDTH_DP
            } else {
                D::COLLAPSED_WIDTH_DP
            }),
            full_range: Lane::rest(if layout {
                D::EXPANDED_MAX_WIDTH_DP
            } else {
                D::COLLAPSED_WIDTH_DP
            }),
            spacing: Lane::rest(if layout {
                0.0
            } else {
                D::ITEM_VERTICAL_SPACE_DP
            }),
            height: Lane::rest(if layout {
                minimum
            } else {
                D::COLLAPSED_ITEM_MIN_HEIGHT_DP
            }),
        }
    }

    fn layout_expanded(&self, target: bool) -> bool {
        match self.presentation {
            Presentation::Inline => target,
            Presentation::Modal => self.position.value >= 0.3,
            Presentation::Standalone => true,
        }
    }

    fn frame(&self, target: bool) -> Frame {
        Frame {
            // The dialog belongs to positionProgress, even while the anchored
            // surface is fully offscreen or its scrim has become transparent.
            dialog: self.presentation != Presentation::Inline && self.position.value != 0.0,
            expanded: self.layout_expanded(target),
            width: self.width.value,
            full_range: self.full_range.value,
            spacing: self.spacing.value.max(0.0),
            height: self.height.value.max(0.0),
            scrim: self.scrim.value.clamp(0.0, 1.0),
            slide: self.slide.value.clamp(0.0, 1.0),
            back: self.back.value.clamp(-1.0, 1.0),
        }
    }

    fn validate_layout(&self) -> Result<(), RippleError> {
        // Finite motion samples can still overflow when rounded to pixels.
        for dp in [
            self.minimum,
            self.width.value,
            self.full_range.value,
            self.spacing.value,
            self.height.value,
        ] {
            if !((dp * self.scale).round() / self.scale).is_finite() {
                return Err(RippleError::UnrepresentableSample);
            }
        }
        Ok(())
    }

    fn slide_target(&self, expanded: bool) -> bool {
        match self.slide_action {
            Slide::FollowState => expanded,
            Slide::Dismiss => false,
            Slide::Fling { expanded } => expanded,
        }
    }

    fn show_scrim(&self, expanded: bool) -> bool {
        if self.presentation == Presentation::Modal {
            self.layout_expanded(expanded)
        } else if matches!(self.gesture, Gesture::Dragging { .. })
            || matches!(self.slide_action, Slide::Fling { .. })
        {
            // During an untargeted anchoredDrag (including the snap fling),
            // targetValue is the nearest anchor. Ties go to the last anchor.
            self.slide.value >= 0.5
        } else {
            self.slide_target(expanded)
        }
    }

    fn needs_retarget(&self, expanded: bool) -> bool {
        let target = if expanded { 1.0 } else { 0.0 };
        let open = self.slide_target(expanded);
        self.state.motion.target() != target
            || (self.layout_expanded(expanded) && self.height.motion.target() != self.minimum)
            || (!self.backing && self.back.motion.target() != 0.0)
            || (self.presentation == Presentation::Standalone
                && !matches!(self.gesture, Gesture::Dragging { .. })
                && ((self.reduced && open != expanded)
                    || self.slide.motion.target() != if open { 1.0 } else { 0.0 }))
    }

    fn settle_reduced(&mut self, expanded: bool) {
        // Reduced motion still permits direct manipulation. Only the release
        // and programmatic transitions land immediately.
        let mut next = Self::rest(
            self.presentation,
            self.scheme,
            self.minimum,
            self.scale,
            true,
            expanded,
        );
        if expanded {
            next.gesture = self.gesture;
            if matches!(self.gesture, Gesture::Dragging { .. }) {
                next.slide = self.slide;
                next.scrim = Lane::rest(if self.show_scrim(expanded) { 1.0 } else { 0.0 });
            }
        }
        *self = next;
    }

    fn advance_slide(&mut self, expanded: bool, now: Duration) -> Result<bool, RippleError> {
        let target = if expanded { 1.0 } else { 0.0 };
        let running = self
            .slide
            .advance(target, self.scheme.default_spatial, now)?;
        // SnapFlingBehavior stops at the first crossing. An animateTo (including
        // scrim dismissal) waits for its full spatial animation to finish.
        if matches!(self.slide_action, Slide::Fling { .. })
            && self.slide.value.clamp(0.0, 1.0) == target
        {
            self.slide = Lane::rest(target);
            return Ok(false);
        }
        Ok(running)
    }

    fn update_drag(&mut self, drag: &Drag, tx: &Tx) -> bool {
        let sign = if drag.direction() == Direction::Rtl {
            -1.0
        } else {
            1.0
        };
        let dx = sign * drag.dx;
        let velocity = sign * drag.velocity()[0];
        if drag.w <= 0.0
            || ![dx, drag.dy, drag.w, velocity / drag.w]
                .into_iter()
                .all(f32::is_finite)
        {
            return false;
        }
        if drag.phase == Phase::Down {
            self.gesture = Gesture::Pending;
            return true;
        }
        if matches!(self.gesture, Gesture::Pending) {
            self.gesture = Gesture::resolve(drag, dx);
        }
        let Gesture::Dragging { last_dx } = self.gesture else {
            return true;
        };
        let position = self.slide.value.clamp(0.0, 1.0) + (dx - last_dx) / drag.w;
        if !position.is_finite() {
            return false;
        }
        let mut slide = Lane::rest(position.clamp(0.0, 1.0));
        if drag.phase == Phase::Up {
            let expanded = fling_expands(slide.value, velocity);
            let target = if expanded { 1.0 } else { 0.0 };
            if !self.reduced && slide.value != target {
                // Validate the fling before accepting the release. Even a
                // finite velocity can overflow a spring's normalization.
                let Ok(now) = Duration::try_from_secs_f64(tx.t()) else {
                    return false;
                };
                let Ok(motion) = ScalarMotion::start(
                    slide.value,
                    target,
                    velocity / drag.w,
                    self.scheme.default_spatial,
                    now,
                    false,
                ) else {
                    return false;
                };
                slide.motion = motion;
            }
            self.gesture = Gesture::Idle;
            self.slide_action = Slide::Fling { expanded };
        } else {
            self.gesture = Gesture::Dragging { last_dx: dx };
            self.slide_action = Slide::FollowState;
        }
        self.backing = false;
        self.slide = slide;
        true
    }

    fn advance(
        &mut self,
        shared: &mut WideNavigationRailValue,
        now: Duration,
    ) -> Result<bool, RippleError> {
        let mut running = false;
        if self.presentation == Presentation::Standalone
            && !matches!(self.gesture, Gesture::Dragging { .. })
        {
            let open = self.slide_target(shared.is_expanded());
            running = !self.reduced && self.advance_slide(open, now)?;
            if !running {
                // animateToDismiss and the fling's completion callback collapse
                // the hoisted state only after the anchored rail has settled.
                self.slide_action = Slide::FollowState;
                if !open {
                    *shared = WideNavigationRailValue::Collapsed;
                    self.gesture = Gesture::Idle;
                }
            }
        }
        let expanded = shared.is_expanded();
        if self.reduced {
            self.settle_reduced(expanded);
            return Ok(false);
        }
        let target = if expanded { 1.0 } else { 0.0 };
        let spatial = self.scheme.default_spatial;
        let effects = self.scheme.default_effects;
        running |= self.state.advance(target, spatial, now)?;
        if self.presentation != Presentation::Inline {
            running |= self.position.advance(target, effects, now)?;
            if self.position.value == 0.0 {
                // These are remembered inside the dialog. In particular a
                // committed back preview must never scale the collapsed rail.
                self.backing = false;
                self.back = Lane::rest(0.0);
                self.scrim = Lane::rest(0.0);
                if self.presentation == Presentation::Modal {
                    // Content returns to the separate, always collapsed layout.
                    self.width = Lane::rest(D::COLLAPSED_WIDTH_DP);
                    self.full_range = self.width;
                    self.spacing = Lane::rest(D::ITEM_VERTICAL_SPACE_DP);
                    self.height = Lane::rest(D::COLLAPSED_ITEM_MIN_HEIGHT_DP);
                    return Ok(running);
                }
            } else {
                let show = self.show_scrim(expanded);
                running |= self
                    .scrim
                    .advance(if show { 1.0 } else { 0.0 }, effects, now)?;
                if !self.backing {
                    running |= self.back.advance(0.0, BACK_RETURN, now)?;
                }
            }
        }
        let layout = self.layout_expanded(expanded);
        let resize = if self.presentation == Presentation::Modal {
            self.scheme.fast_spatial
        } else {
            spatial
        };
        running |= self.width.advance(
            if layout {
                D::EXPANDED_MIN_WIDTH_DP
            } else {
                D::COLLAPSED_WIDTH_DP
            },
            resize,
            now,
        )?;
        running |= self.full_range.advance(
            if layout {
                D::EXPANDED_MAX_WIDTH_DP
            } else {
                D::COLLAPSED_WIDTH_DP
            },
            resize,
            now,
        )?;
        running |= self.spacing.advance(
            if layout {
                0.0
            } else {
                D::ITEM_VERTICAL_SPACE_DP
            },
            spatial,
            now,
        )?;
        running |= self.height.advance(
            if layout {
                self.minimum
            } else {
                D::COLLAPSED_ITEM_MIN_HEIGHT_DP
            },
            spatial,
            now,
        )?;
        Ok(running)
    }
}

impl Default for WideNavigationRailState {
    fn default() -> Self {
        Self::new(WideNavigationRailValue::Collapsed)
    }
}

impl WideNavigationRailState {
    pub fn new(initial: WideNavigationRailValue) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self(Rc::new(Inner {
            key: format!(
                "material-wide-rail-{}",
                NEXT.fetch_add(1, Ordering::Relaxed)
            ),
            surface: SurfaceScope::new(),
            modal_surface: SurfaceScope::new(),
            viewport: Default::default(),
            items: RefCell::default(),
            full_range_cap: Cell::default(),
            target: Cell::new(initial),
            motion: Cell::default(),
            generation: Cell::default(),
        }))
    }

    /// A standalone scrim dismissal or closing fling changes this value once
    /// the slide finishes. [`Self::collapse`] changes it immediately.
    pub fn target_value(&self) -> WideNavigationRailValue {
        self.0.target.get()
    }

    /// Shared state for a mounted destination, including its press source.
    pub fn item_state(&self, index: usize) -> Option<NavigationItemState> {
        self.0.items.borrow().get(index).cloned()
    }

    /// The state animation reports expanded only at its expanded endpoint.
    pub fn current_value(&self) -> WideNavigationRailValue {
        match self.0.motion.get() {
            None => self.target_value(),
            Some(m) if m.state.value == 1.0 => WideNavigationRailValue::Expanded,
            Some(_) => WideNavigationRailValue::Collapsed,
        }
    }

    /// The requested state, used to choose the header and icon position.
    pub fn is_expanded(&self) -> bool {
        self.target_value().is_expanded()
    }

    /// Whether the hoisted state is moving. The layout and scrim have independent timelines.
    pub fn is_animating(&self) -> bool {
        self.0.motion.get().is_some_and(|m| {
            !matches!(m.state.motion, ScalarMotion::Rest(_))
                || self.current_value() != self.target_value()
        })
    }

    pub fn expand(&self) {
        self.set_target(WideNavigationRailValue::Expanded);
    }

    pub fn collapse(&self) {
        self.set_target(WideNavigationRailValue::Collapsed);
    }

    /// Scrim activation runs the standalone slide before shared collapse.
    /// Escape and system back request shared collapse directly.
    pub(super) fn dismiss(&self) {
        if !self.is_expanded() {
            return;
        }
        if let Some(mut m) = self.0.motion.get()
            && m.presentation == Presentation::Standalone
            && !m.reduced
        {
            m.gesture = Gesture::Idle;
            m.slide_action = Slide::Dismiss;
            m.backing = false;
            self.0.motion.set(Some(m));
        } else {
            self.collapse();
        }
    }

    pub fn toggle(&self) {
        if self.is_expanded() {
            self.collapse()
        } else {
            self.expand()
        }
    }

    fn set_target(&self, value: WideNavigationRailValue) {
        // A fresh expand can reverse a pending standalone dismissal while
        // the shared target is still Expanded.
        if (self.0.target.replace(value) != value || value.is_expanded())
            && let Some(mut motion) = self.0.motion.get()
        {
            motion.gesture = Gesture::Idle;
            motion.slide_action = Slide::FollowState;
            motion.backing = false;
            self.0.motion.set(Some(motion));
        }
    }

    /// Settle immediately, including item positions, on the next build.
    pub fn snap_to(&self, value: WideNavigationRailValue) {
        self.0.target.set(value);
        self.clear();
    }

    /// Cancel presses and discard trajectories on removal. Retain the requested value.
    pub fn clear(&self) {
        self.0.motion.take();
        self.0.full_range_cap.take();
        self.resize(0);
    }

    pub(super) fn resize(&self, count: usize) {
        let mut states = self.0.items.borrow_mut();
        for removed in states.iter().skip(count) {
            removed.clear();
        }
        states.resize_with(count, NavigationItemState::default);
    }

    pub(super) fn sync<S: 'static>(
        &self,
        cx: &Cx<S>,
        theme: &ThemeValues,
        presentation: Presentation,
    ) -> Result<Frame, RippleError> {
        let minimum = MinimumInteractiveComponentSize::current(cx).dp();
        let scale = cx.env().scale;
        let scheme = *theme.motion_scheme;
        scheme.default_spatial.validate()?;
        if presentation != Presentation::Inline {
            scheme.default_effects.validate()?;
            if presentation == Presentation::Modal {
                scheme.fast_spatial.validate()?;
            }
        }
        let reduced = cx.is_reduced_motion();
        let expanded = self.is_expanded();
        let mut m = self
            .0
            .motion
            .get()
            .filter(|m| m.presentation == presentation)
            .unwrap_or_else(|| {
                Motion::rest(presentation, scheme, minimum, scale, reduced, expanded)
            });
        m.scheme = scheme;
        m.minimum = minimum;
        m.scale = scale;
        m.reduced = reduced;
        // Let poll publish a deferred change of shared target with its frame,
        // even if reduced motion was enabled partway through dismissal.
        if reduced && m.slide_target(expanded) == expanded {
            m.settle_reduced(expanded);
        }
        m.validate_layout()?;
        self.0.motion.set(Some(m));
        Ok(m.frame(expanded))
    }

    pub(super) fn attach(&self, mut root: El) -> El {
        let generation = self.0.generation.get().wrapping_add(1);
        self.0.generation.set(generation);
        if self
            .0
            .motion
            .get()
            .is_some_and(|m| m.needs_retarget(self.is_expanded()))
        {
            root = root.child(crate::motion::poll_after_build());
        }
        let state = self.clone();
        root.on_unmount_any(move |tx| {
            tx.live_only();
            if state.0.generation.get() == generation {
                state.clear();
            }
        })
    }

    /// Call from the app poll hook. Return `true` to rebuild for geometry,
    /// dialog or item changes. Ripple-only frames use live bindings.
    pub fn poll(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        let mut changed = false;
        for item in self.0.items.borrow().iter() {
            changed |= item.poll(tx)?;
        }
        let Some(mut motion) = self.0.motion.get() else {
            return Ok(changed);
        };
        if !tx.window_visible() {
            // A suspended window may miss the release. Resume toward the
            // shared target, preserving a committed Back transform on exit.
            motion.gesture = Gesture::Idle;
            if self.is_expanded() {
                motion.backing = false;
            }
            self.0.motion.set(Some(motion));
            return Ok(changed);
        }
        let mut target = self.target_value();
        let before = motion.frame(target.is_expanded());
        let previous = (self.current_value(), self.is_animating());
        let now = Duration::try_from_secs_f64(tx.t()).map_err(|_| RippleError::InvalidTime)?;
        // Publish the deferred target together with the frame. A failed lane
        // must leave both the current trajectory and the shared state intact.
        let running = motion.advance(&mut target, now)?;
        motion.validate_layout()?;
        if running {
            tx.wake_after(Duration::ZERO);
        }
        changed |= self.0.target.replace(target) != target;
        self.0.motion.set(Some(motion));
        Ok(changed
            || before != motion.frame(target.is_expanded())
            || previous != (self.current_value(), self.is_animating()))
    }

    pub(super) fn back(&self, event: BackGestureEvent, rtl: bool, tx: &mut Tx) {
        let Some(mut m) = self.0.motion.get().filter(|m| {
            self.is_expanded() && m.presentation != Presentation::Inline && m.position.value != 0.0
        }) else {
            return;
        };
        if event.is_commit() {
            // onBackInvoked retains the last preview transform until the
            // dialog is removed. Only cancellation springs back to identity.
            self.0.target.set(WideNavigationRailValue::Collapsed);
            m.gesture = Gesture::Idle;
            m.slide_action = Slide::FollowState;
        } else if event == BackGestureEvent::Cancelled {
            m.backing = false;
        } else if let Some(edge) = event.edge() {
            let progress = event.progress().unwrap_or(0.0);
            if m.reduced || !progress.is_finite() {
                return;
            }
            let matches_rail = (edge == BackSwipeEdge::Right) == rtl;
            let scale = Easing::cubic(0.1, 0.1, 0.0, 1.0).eval(progress.clamp(0.0, 1.0));
            m.back = Lane::rest(if matches_rail { scale } else { -scale });
            m.backing = true;
            m.gesture = Gesture::Idle;
            m.slide_action = Slide::FollowState;
        }
        self.0.motion.set(Some(m));
        tx.request_poll();
    }

    pub(super) fn drag(&self, drag: &Drag, tx: &mut Tx) {
        let Some(mut m) = self
            .0
            .motion
            .get()
            .filter(|m| m.presentation == Presentation::Standalone && self.is_expanded())
        else {
            return;
        };
        if drag.escaped() {
            // Rune consumes Escape when cancelling a drag, so the modal's
            // Escape handler will not receive this key press.
            self.collapse();
            tx.request_poll();
            return;
        }
        if drag.cancelled() || !tx.window_visible() {
            m.gesture = Gesture::Idle;
        } else if !m.update_drag(drag, tx) {
            // Drop a bad move without losing the last good position. An
            // invalid release cancels instead of flinging from stale data.
            if drag.phase == Phase::Move {
                return;
            }
            m.gesture = Gesture::Idle;
        }
        self.0.motion.set(Some(m));
        tx.request_poll();
    }
}

fn fling_expands(position: f32, velocity: f32) -> bool {
    // AnchoredDraggableDefaults uses inclusive anchors, a 125 dp/s threshold
    // and half the travel. At exactly halfway a moving pointer breaks the tie.
    if position == 0.0 || position == 1.0 {
        position == 1.0
    } else if velocity.abs() >= 125.0 {
        velocity > 0.0
    } else {
        position > 0.5 || (position == 0.5 && velocity >= 0.0)
    }
}
