// Copyright 2024 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Expansion, scroll-distance thresholds and exit-always behavior from
//! AndroidX Material3 1.6.0-alpha03 `FloatingToolbar.kt`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use rune::{Cx, El, Provided, ScrollPos, ScrollSource, Tx};

use super::FloatingToolbarDefaults;
use crate::components::app_bar::{ActionSpace, BottomAppBarState};
use crate::components::button::ButtonInteractions;
use crate::interaction::{RippleError, ScrollViewport};
use crate::motion::{MotionError, MotionSpec, ScalarMotion};
use crate::theme::SurfaceScope;

/// Edge of the parent through which the toolbar leaves. Start and end follow RTL.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FloatingToolbarExitDirection {
    Bottom,
    Top,
    Start,
    End,
}

/// Optional exit-always behavior. Vertical content movement hides or reveals
/// the toolbar, regardless of the physical edge chosen for its own drag.
#[derive(Clone, Copy, Debug)]
pub struct FloatingToolbarScrollBehavior {
    pub exit_direction: FloatingToolbarExitDirection,
    /// Space from the resting outer bound to the exit edge. Set this to the
    /// actual placement inset, including any extra safe-area padding.
    pub edge_distance_dp: f32,
    /// Defaults to the theme's `DefaultEffects`.
    pub snap_animation_spec: Option<MotionSpec>,
}

impl FloatingToolbarScrollBehavior {
    pub const fn exit_always(exit_direction: FloatingToolbarExitDirection) -> Self {
        Self {
            exit_direction,
            edge_distance_dp: FloatingToolbarDefaults::SCREEN_OFFSET_DP,
            snap_animation_spec: None,
        }
    }

    pub fn edge_distance(mut self, dp: f32) -> Self {
        self.edge_distance_dp = dp;
        self
    }

    pub fn snap_animation_spec(mut self, spec: impl Into<MotionSpec>) -> Self {
        self.snap_animation_spec = Some(spec.into());
        self
    }
}

/// Independent thresholds for `floatingToolbarVerticalNestedScroll` in dp.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FloatingToolbarScrollThresholds {
    pub expand: f32,
    pub collapse: f32,
    pub reverse_layout: bool,
}

impl Default for FloatingToolbarScrollThresholds {
    fn default() -> Self {
        Self {
            expand: FloatingToolbarDefaults::SCROLL_DISTANCE_THRESHOLD_DP,
            collapse: FloatingToolbarDefaults::SCROLL_DISTANCE_THRESHOLD_DP,
            reverse_layout: false,
        }
    }
}

#[derive(Default)]
struct ExpansionScroll {
    last_y: Option<f32>,
    expanded: Option<bool>,
    thresholds: FloatingToolbarScrollThresholds,
    // Signed content travel relative to the last threshold. Rebase when a
    // threshold is crossed, so very long scrolls do not lose precision.
    distance: f32,
}

impl ExpansionScroll {
    fn sync(&mut self, expanded: bool, thresholds: FloatingToolbarScrollThresholds) {
        if self.expanded != Some(expanded) || self.thresholds != thresholds {
            self.distance = if expanded {
                thresholds.collapse.max(0.0)
            } else {
                -thresholds.expand.max(0.0)
            };
            self.expanded = Some(expanded);
            self.thresholds = thresholds;
        }
    }

    fn consume(&mut self, delta: f32) -> Option<bool> {
        let delta = if self.thresholds.reverse_layout {
            -delta
        } else {
            delta
        };
        let next = self.distance + delta;
        if !next.is_finite() {
            return None;
        }
        self.distance = next;
        let expanded = if delta < 0.0 && next <= 0.0 {
            self.distance = -self.thresholds.expand.max(0.0);
            false
        } else if delta > 0.0 && next >= 0.0 {
            self.distance = self.thresholds.collapse.max(0.0);
            true
        } else {
            return None;
        };
        (self.expanded.replace(expanded) != Some(expanded)).then_some(expanded)
    }
}

#[derive(Clone, Copy)]
struct Animation {
    tracks: [ScalarMotion; 2],
    values: [f32; 2],
    targets: [f32; 2],
    specs: [MotionSpec; 2],
}

impl Animation {
    fn advance(&mut self, tx: &mut Tx) -> Result<bool, MotionError> {
        if self
            .tracks
            .iter()
            .zip(self.targets)
            .all(|(track, target)| matches!(track, ScalarMotion::Rest(value) if *value == target))
        {
            return Ok(false);
        }
        let now = Duration::try_from_secs_f64(tx.t()).map_err(|_| MotionError::InvalidTime)?;
        let mut next = *self;
        let mut running = false;
        for i in 0..2 {
            let track = self.tracks[i].retarget(self.targets[i], self.specs[i], now, false)?;
            let (value, _) = track.sample(now)?;
            next.values[i] = value;
            next.tracks[i] = if track.running(now) {
                running = true;
                track
            } else {
                ScalarMotion::Rest(value)
            };
        }
        let changed = next.values != self.values;
        *self = next;
        if running {
            tx.wake_after(Duration::ZERO);
        }
        Ok(changed)
    }
}

/// Retain one per toolbar. The application owns `expanded`. This state owns
/// transition progress, the optional built-in FAB, accessibility override,
/// layout reads and scroll input. Clones share the same controller.
#[derive(Clone)]
pub struct FloatingToolbarState(pub(super) Rc<Inner>);

pub(super) struct Inner {
    pub surface: SurfaceScope,
    pub spaces: [RefCell<Option<Provided<ActionSpace>>>; 3],
    pub viewport: ScrollViewport,
    pub fab: ButtonInteractions,
    pub exit: BottomAppBarState,
    pub identity: Cell<u64>,
    expanded_override: Cell<Option<bool>>,
    generation: Cell<u64>,
    animation: RefCell<Option<Animation>>,
    scroll: RefCell<ExpansionScroll>,
}

impl Default for FloatingToolbarState {
    fn default() -> Self {
        Self(Rc::new(Inner {
            surface: SurfaceScope::new(),
            spaces: Default::default(),
            viewport: ScrollViewport::new(),
            fab: ButtonInteractions::new(),
            exit: BottomAppBarState::exit_always(),
            identity: Cell::new(0),
            expanded_override: Cell::new(None),
            generation: Cell::new(0),
            animation: RefCell::default(),
            scroll: RefCell::default(),
        }))
    }
}

impl FloatingToolbarState {
    pub fn new() -> Self {
        Self::default()
    }

    /// The expansion target, including a user request from an accessibility
    /// action. For a matching label or icon, pass the toolbar's `expanded`
    /// argument and `cx.system_screen_reader() || touch_exploration`.
    pub fn effective_expanded(&self, expanded: bool, touch_exploration: bool) -> bool {
        self.0
            .expanded_override
            .get()
            .unwrap_or(expanded || touch_exploration)
    }

    /// Explicitly expand or collapse. Pass `None` to resume following the app
    /// and touch exploration. The accessibility Expand action does this when
    /// either already requests expansion. Rebuild after changing the override.
    pub fn set_expanded_override(&self, expanded: Option<bool>) {
        self.0.expanded_override.set(expanded);
    }

    /// Most negative permitted displacement in dp. Set on the first build
    /// with an exit behavior, then updated with the measured toolbar size.
    pub fn offset_limit(&self) -> f32 {
        self.0.exit.height_offset_limit()
    }
    pub fn offset(&self) -> f32 {
        self.0.exit.height_offset()
    }
    pub fn content_offset(&self) -> f32 {
        self.0.exit.content_offset()
    }
    pub fn set_offset(&self, dp: f32) {
        self.0.exit.set_height_offset(dp);
    }
    pub fn set_content_offset(&self, dp: f32) {
        self.0.exit.set_content_offset(dp);
    }
    pub fn set_fling_enabled(&self, enabled: bool) {
        self.0.exit.set_fling_enabled(enabled);
    }
    pub fn set_snap_enabled(&self, enabled: bool) {
        self.0.exit.set_snap_enabled(enabled);
    }

    /// Use with `scroll_behavior` on the toolbar. Rune reports movement after
    /// the viewport has consumed it and handles native momentum. The shared
    /// app bar adapter estimates release after 120 ms of inactivity. At the
    /// start of the content it restores access to hidden actions.
    pub fn bind_viewport(&self, viewport: El) -> El {
        self.0.exit.bind_viewport(viewport)
    }

    /// For a shared viewport observer. Returns whether to rebuild.
    pub fn on_viewport(&self, pos: ScrollPos, tx: &mut Tx) -> bool {
        self.0.exit.on_viewport(pos, tx)
    }

    /// Host-owned nested scroll: report consumed vertical movement, negative
    /// upward. The toolbar takes none of the child's unconsumed delta.
    pub fn on_post_scroll(&self, consumed_y: f32) {
        self.0.exit.on_post_scroll(consumed_y, 0.0);
    }

    /// Host-owned leftover velocity in dp/s. Rune has no asynchronous channel
    /// for handing any unused velocity back to the parent.
    pub fn on_post_fling(&self, velocity_y: f32, tx: &mut Tx) {
        self.0.exit.on_post_fling(velocity_y, tx);
    }

    /// Alternative to exit-always: request an expansion change after the
    /// configured travel, keeping the primary actions or FAB visible. Bind
    /// once per build. This takes the viewport's stateful scroll observer.
    pub fn bind_expansion<S: 'static>(
        &self,
        viewport: El,
        expanded: bool,
        thresholds: FloatingToolbarScrollThresholds,
        change: impl Fn(&mut S, bool) + 'static,
    ) -> El {
        self.0.scroll.borrow_mut().sync(expanded, thresholds);
        let state = self.clone();
        let baseline = self.clone();
        viewport
            .chain_scroll_offset(move |pos| {
                if let Some(y) = viewport_y(pos) {
                    baseline.0.scroll.borrow_mut().last_y.get_or_insert(y);
                }
            })
            .on_scroll_offset_state(move |s, pos, tx| {
                if let Some(value) = state.expansion_on_viewport(pos) {
                    change(s, value);
                    tx.instant();
                } else {
                    tx.live_only();
                }
            })
    }

    fn expansion_on_viewport(&self, pos: ScrollPos) -> Option<bool> {
        let y = viewport_y(pos)?;
        let mut scroll = self.0.scroll.borrow_mut();
        let last = scroll.last_y.replace(y)?;
        if matches!(pos.source, ScrollSource::Direct | ScrollSource::Momentum) {
            scroll.consume(last - y)
        } else {
            None
        }
    }

    /// For a host-owned pipeline. Pass consumed deltas in dp (negative up).
    /// Apply each returned change to your model and rebuild the toolbar.
    pub fn expansion_on_scroll(
        &self,
        expanded: bool,
        thresholds: FloatingToolbarScrollThresholds,
        consumed_y: f32,
    ) -> Option<bool> {
        let mut scroll = self.0.scroll.borrow_mut();
        scroll.sync(expanded, thresholds);
        scroll.consume(consumed_y)
    }

    pub(super) fn sync<S: 'static>(
        &self,
        cx: &Cx<S>,
        targets: [f32; 2],
        specs: [MotionSpec; 2],
    ) -> Result<([f32; 2], bool), MotionError> {
        for spec in specs {
            spec.validate()?;
        }
        let mut current = self.0.animation.borrow_mut();
        if current.is_none() || cx.is_reduced_motion() {
            *current = Some(Animation {
                tracks: targets.map(ScalarMotion::Rest),
                targets,
                values: targets,
                specs,
            });
        }
        let animation = current.as_mut().unwrap();
        animation.targets = targets;
        animation.specs = specs;
        Ok((
            animation.values,
            animation.tracks.map(ScalarMotion::target) != targets,
        ))
    }

    /// Return this flag from the app poll hook. Poll any caller-owned button
    /// interactions and `AppBarMenuState` independently.
    pub fn poll(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        let mut changed = self.0.exit.poll(tx)?;
        changed |= self.0.fab.poll_button(tx)?;
        if tx.window_visible()
            && let Some(anim) = self.0.animation.borrow_mut().as_mut()
        {
            changed |= anim.advance(tx)?;
        }
        Ok(changed)
    }

    pub(super) fn attach(&self, owner: El) -> El {
        let generation = self.0.generation.get().wrapping_add(1);
        self.0.generation.set(generation);
        let state = self.clone();
        owner.on_unmount_any(move |tx| {
            tx.live_only();
            if state.0.generation.get() == generation {
                state.clear();
            }
        })
    }

    /// Reset when removing the toolbar or replacing its companion button.
    /// The next build gets a fresh path, including the FAB's press target.
    pub fn clear(&self) {
        self.0.identity.set(self.0.identity.get().wrapping_add(1));
        self.0.exit.clear();
        self.0.fab.clear();
        self.set_expanded_override(None);
        self.0.animation.take();
        self.0.scroll.take();
    }
}

fn viewport_y(pos: ScrollPos) -> Option<f32> {
    let y = pos.offset[1];
    let max = pos.max[1];
    (y.is_finite() && max.is_finite() && max >= 0.0).then(|| y.clamp(0.0, max))
}
