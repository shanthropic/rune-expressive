// Copyright 2024 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Shared editor, expansion and results motion from Material3 1.6.0-alpha03 `SearchBar.kt`.

use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use rune::{BackGestureEvent, BackSwipeEdge, Cx, Easing, TextEdit, Tx};

use crate::motion::{MaterialEasing, ScalarMotion, TweenAnimation};
use crate::{
    MotionError, MotionRole, MotionScheme, MotionSpec, ScrollViewport, SurfaceScope, ThemeValues,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SearchBarValue {
    #[default]
    Collapsed,
    Expanded,
}

impl SearchBarValue {
    fn fraction(self) -> f32 {
        f32::from(self == Self::Expanded)
    }
}

/// Retain this state with `ExpandedFullScreenContainedSearchBar`.
pub fn remember_contained_search_bar_state() -> SearchBarState {
    SearchBarState::new(MotionRole::FastSpatial)
}

/// Retain this state with `ExpandedDockedSearchBarWithGap`.
pub fn remember_search_bar_with_gap_state() -> SearchBarState {
    SearchBarState::new(MotionRole::DefaultSpatial)
}

/// One state per search control. Keep it in the application model and bind
/// both presentations to the same mutable field with `SearchBar::new`.
pub struct SearchBarState {
    /// The single Rune editor, including caret, selection and undo history.
    pub input: TextEdit,
    pub(super) anchor: String,
    pub(super) field: String,
    pub(super) dialog: String,
    pub(super) results: String,
    pub(super) viewport: ScrollViewport,
    pub(super) input_surface: SurfaceScope,
    pub(super) surface: SurfaceScope,
    pub(super) back: Cell<Option<Back>>,
    pub(super) touch: Cell<bool>,
    pub(super) results_visible: bool,
    pub(super) pending_down: Cell<bool>,
    expand_role: MotionRole,
    scheme: Cell<MotionScheme>,
    reduced: Cell<bool>,
    target: Cell<SearchBarValue>,
    motion: Cell<Motion>,
}

impl SearchBarState {
    fn new(expand_role: MotionRole) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        Self {
            input: TextEdit::default(),
            anchor: format!("search-{id}-anchor"),
            field: format!("search-{id}-input"),
            dialog: format!("search-{id}-dialog"),
            results: format!("search-{id}-results"),
            viewport: ScrollViewport::new(),
            input_surface: SurfaceScope::new(),
            surface: SurfaceScope::new(),
            back: Cell::default(),
            touch: Cell::default(),
            results_visible: false,
            pending_down: Cell::default(),
            expand_role,
            scheme: Cell::new(MotionScheme::expressive()),
            reduced: Cell::default(),
            target: Cell::default(),
            motion: Cell::new(Motion::rest(SearchBarValue::Collapsed)),
        }
    }

    /// Restore a saved presentation without an entrance transition.
    pub fn initial_value(self, value: SearchBarValue) -> Self {
        self.snap_to(value);
        self
    }

    pub fn query(&self) -> &str {
        &self.input.text
    }

    /// Replace the query and place the cursor at the end, as on result selection.
    pub fn set_query(&mut self, query: impl Into<String>) {
        self.pending_down.set(false);
        self.input.replace_text(query);
    }

    /// The single active editor's key, for `Tx::focus` or a labelled trigger.
    pub fn input_key(&self) -> &str {
        &self.field
    }

    pub fn progress(&self) -> f32 {
        self.motion.get().position.clamp(0.0, 1.0)
    }

    pub fn content_progress(&self) -> f32 {
        self.motion.get().opacity
    }

    pub fn current_value(&self) -> SearchBarValue {
        if self.progress() <= 0.02 {
            SearchBarValue::Collapsed
        } else {
            SearchBarValue::Expanded
        }
    }

    pub fn target_value(&self) -> SearchBarValue {
        self.target.get()
    }

    pub fn is_animating(&self) -> bool {
        self.motion.get().running() || self.needs_start()
    }

    /// Keep the focus trap through exit and through a pending Back gesture.
    /// Mount on request so the host can transfer focus within the user action.
    pub fn is_mounted(&self) -> bool {
        self.target_value() == SearchBarValue::Expanded
            || self.motion.get().visible
            || self.back.get().is_some_and(|back| back.active)
    }

    /// Request expansion. In event handlers, also call `tx.request_poll()`.
    pub fn animate_to_expanded(&self) {
        if self.target.replace(SearchBarValue::Expanded) == SearchBarValue::Collapsed {
            self.back.set(None);
        }
    }

    /// Request dismissal without clearing the query. Also call `tx.request_poll()`.
    pub fn animate_to_collapsed(&self) {
        self.pending_down.set(false);
        self.target.set(SearchBarValue::Collapsed);
    }

    pub fn snap_to(&self, value: SearchBarValue) {
        self.pending_down.set(false);
        self.back.set(None);
        self.target.set(value);
        self.motion.set(Motion::rest(value));
    }

    pub(super) fn sync<S: 'static>(&self, cx: &Cx<S>) {
        self.scheme.set(*ThemeValues::current(cx).motion_scheme);
        self.reduced.set(cx.is_reduced_motion());
        if self.reduced.get() {
            self.motion.set(Motion::rest(self.target_value()));
        }
    }

    pub(super) fn needs_start(&self) -> bool {
        self.motion.get().spatial.target() != self.target_value().fraction()
    }

    pub(super) fn position(&self) -> f32 {
        self.motion.get().position
    }

    pub(super) fn slide(&self) -> f32 {
        self.motion.get().slide_position
    }

    // Rune restores a modal's saved opener after applying focus requests.
    // Check the remounted field even when reduced motion skipped the exit poll.
    pub(super) fn collapsed_mounted(&self, tx: &mut Tx) {
        if !self.is_mounted()
            && self.touch.take()
            && !tx.focus_visible()
            && tx.focused() == Some(self.input_key())
            && tx.focus_within(&self.anchor)
        {
            tx.blur();
        } else {
            tx.live_only();
        }
    }

    pub(super) fn results_visibility(&mut self, visible: bool, tx: &mut Tx) {
        self.results_visible = visible;
        if visible
            && self.pending_down.take()
            && self.target_value() == SearchBarValue::Expanded
            && tx.focused() == Some(self.input_key())
            && tx.focus_within(&self.dialog)
            && !self.input.is_composing()
        {
            tx.focus_next_in(&self.results, true);
        } else {
            tx.live_only();
        }
    }

    /// Call from the app poll hook. Rebuild on `true`. All tracks share Rune's
    /// scaled clock and are sampled before committing any new geometry.
    pub fn poll(&self, tx: &mut Tx) -> Result<bool, MotionError> {
        if !tx.window_visible() {
            self.pending_down.set(false);
            return Ok(self.back.take().is_some());
        }
        if !self.is_animating() {
            return Ok(false);
        }
        let was_mounted = self.is_mounted();
        let mut motion = self.motion.get();
        let target = self.target_value();
        if self.reduced.get() {
            motion = Motion::rest(target);
        } else {
            let now = Duration::try_from_secs_f64(tx.t()).map_err(|_| MotionError::InvalidTime)?;
            let role = if target == SearchBarValue::Expanded {
                self.expand_role
            } else {
                MotionRole::FastSpatial
            };
            motion.advance(
                now,
                target,
                self.scheme.get().get(role),
                self.expand_role == MotionRole::DefaultSpatial,
            )?;
        }
        let changed = self.motion.get().sample() != motion.sample();
        self.motion.set(motion);
        if motion.running() {
            tx.wake_after(Duration::ZERO);
        }
        if was_mounted && !self.is_mounted() {
            self.back.set(None);
            if tx.focus_within(&self.dialog) {
                if self.touch.get() && !tx.focus_visible() {
                    tx.blur();
                } else {
                    tx.return_focus(self.input_key(), tx.focus_visible());
                }
            }
        }
        Ok(changed || was_mounted != self.is_mounted())
    }

    pub(super) fn gesture(&self, event: BackGestureEvent, tx: &mut Tx) {
        match event {
            BackGestureEvent::Started { edge, touch_y } => {
                self.pending_down.set(false);
                self.back.set(Some(Back::start(edge, touch_y)))
            }
            BackGestureEvent::Progressed {
                edge,
                progress,
                touch_y,
            } => {
                let mut back = self
                    .back
                    .get()
                    .unwrap_or_else(|| Back::start(edge, touch_y));
                if !self.reduced.get() {
                    back.fraction = Easing::cubic(0.1, 0.1, 0.0, 1.0).eval(progress);
                    back.delta_y = touch_y - back.origin_y;
                }
                self.back.set(Some(back));
            }
            BackGestureEvent::Cancelled => self.back.set(None),
            BackGestureEvent::Committed => {
                self.back.set(self.back.get().map(|back| Back {
                    active: false,
                    ..back
                }));
                self.animate_to_collapsed();
                tx.request_poll();
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Back {
    pub edge: BackSwipeEdge,
    pub fraction: f32,
    pub delta_y: f32,
    origin_y: f32,
    active: bool,
}

impl Back {
    fn start(edge: BackSwipeEdge, origin_y: f32) -> Self {
        Self {
            edge,
            origin_y,
            active: true,
            fraction: 0.0,
            delta_y: 0.0,
        }
    }
}

#[derive(Clone, Copy)]
struct Motion {
    spatial: ScalarMotion,
    position: f32,
    visible: bool,
    slide: ScalarMotion,
    slide_position: f32,
    fade: Option<(Duration, TweenAnimation)>,
    opacity: f32,
}

impl Motion {
    fn rest(value: SearchBarValue) -> Self {
        let p = value.fraction();
        Self {
            spatial: ScalarMotion::Rest(p),
            position: p,
            visible: value == SearchBarValue::Expanded,
            slide: ScalarMotion::Rest(p),
            slide_position: p,
            fade: None,
            opacity: p,
        }
    }

    fn sample(self) -> (f32, f32, f32, bool) {
        (
            self.position,
            self.slide_position,
            self.opacity,
            self.visible,
        )
    }

    fn running(self) -> bool {
        self.fade.is_some()
            || !matches!(self.spatial, ScalarMotion::Rest(_))
            || !matches!(self.slide, ScalarMotion::Rest(_))
    }

    fn advance(
        &mut self,
        now: Duration,
        value: SearchBarValue,
        spec: MotionSpec,
        docked: bool,
    ) -> Result<(), MotionError> {
        let expanding = value == SearchBarValue::Expanded;
        let target = value.fraction();
        let changing = self.spatial.target() != target;
        self.spatial = self.spatial.retarget(target, spec, now, false)?;
        self.position = sample(&mut self.spatial, now)?;
        self.visible = expanding || (self.visible && self.position > 0.02);
        if docked {
            let show = expanding && self.position > 0.1;
            self.slide = self.slide.retarget(f32::from(show), spec, now, false)?;
            self.slide_position = sample(&mut self.slide, now)?;
        }
        if let Some((start, tween)) = self.fade {
            let elapsed = now.saturating_sub(start);
            self.opacity = tween.sample(elapsed)?.value.clamp(0.0, 1.0);
            if elapsed >= tween.duration() {
                self.fade = None;
            }
        }
        if changing {
            let (delay, easing) = if expanding {
                (
                    Duration::from_millis(50),
                    MaterialEasing::StandardAccelerate,
                )
            } else {
                (Duration::ZERO, MaterialEasing::StandardDecelerate)
            };
            let fade = TweenAnimation::new(
                self.opacity,
                target,
                0.0,
                Duration::from_millis(100),
                easing,
            )?;
            self.fade = Some((now.saturating_add(delay), fade));
        }
        Ok(())
    }
}

fn sample(motion: &mut ScalarMotion, now: Duration) -> Result<f32, MotionError> {
    let (value, _) = motion.sample(now)?;
    if !motion.running(now) {
        *motion = ScalarMotion::Rest(value);
    }
    Ok(value)
}
