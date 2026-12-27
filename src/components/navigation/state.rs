// Copyright 2024 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Retained `NavigationItem.kt` and `AnimatedNavigationItem` behavior from
//! AndroidX Material3 1.6.0-alpha03 at `eb1a68925b0b9759246783c594a7533e600dbc8c`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use rune::{Color, Cx, El, Spring, Tx, TxHandler, el};

use super::Destination;
use crate::color::ContentColor;
use crate::components::button::{ButtonInteractions, button_direction};
use crate::interaction::{PressInteractionSource, RippleError, RippleLayout, RippleParameters};
use crate::motion::{ColorLane, MotionRole, MotionSpec, ScalarMotion};
use crate::theme::ThemeValues;

/// Retain one state per destination across builds. Clones share the same input,
/// indicator, and rail animations. The caller owns selection and expansion.
/// Keep the key on the returned item; put any application key on a parent.
///
/// Rune handles activation on the whole tab (Return on key-down, Space on
/// release). The pill alone draws Material feedback. As with buttons, delayed
/// touch feedback requires an enclosing [`crate::ScrollViewport`].
/// Animation follows Rune's scaled clock, which can advance more slowly than
/// wall time on poll-only frames below 120 Hz.
#[derive(Clone, Default)]
pub struct NavigationItemState(Rc<Inner>);

#[derive(Default)]
struct Inner {
    input: ButtonInteractions,
    key: RefCell<Option<Rc<str>>>,
    generation: Cell<u64>,
    motion: RefCell<Option<Motion>>,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct ItemFrame {
    pub(super) selection: f32,
    pub(super) position: f32,
    pub(super) icon: Color,
    pub(super) text: Color,
}

struct Motion {
    enabled: bool,
    target: ItemFrame,
    frame: ItemFrame,
    spatial: MotionSpec,
    effects: MotionSpec,
    selection: ScalarMotion,
    position: ScalarMotion,
    text: Option<ColorLane>,
    last_frame: Duration,
}

impl NavigationItemState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Subscribe to or supply interactions in outer target coordinates (dp).
    /// Pair each start with its terminal and schedule a poll after emitting.
    pub fn press_source(&self) -> &PressInteractionSource {
        self.0.input.press_source()
    }

    /// Call when the host consumes a key release before Rune delivers it.
    pub fn cancel_keyboard(&self, tx: &mut Tx) {
        self.0.input.cancel_keyboard(tx);
    }

    /// Cancel feedback and discard trajectories before reusing this state.
    /// The next build gets a fresh Rune target so a held press cannot activate
    /// the replacement. Removing the mounted item also clears it automatically.
    pub fn clear(&self) {
        // Invalidate the old path's unmount even if reuse starts before bind.
        self.0
            .generation
            .set(self.0.generation.get().wrapping_add(1));
        self.0.key.take();
        self.0.motion.take();
        self.0.input.clear_with_source();
    }

    /// Poll each retained destination from the app's poll hook. Return `true`
    /// to rebuild for changed indicator geometry, rail position or label color.
    /// The live ripple and focus layers redraw independently.
    pub fn poll(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        let mut slot = self.0.motion.borrow_mut();
        let Some(motion) = slot.as_mut() else {
            return Ok(false);
        };
        if motion.enabled {
            self.0.input.poll(tx)?;
        }
        if !tx.window_visible() || !motion.needs_frame() {
            return Ok(false);
        }
        motion.poll(tx)
    }

    pub(super) fn sync<S: 'static>(
        &self,
        cx: &Cx<S>,
        item: &Destination,
        icon_at_start: bool,
        icon_color: Color,
        text_color: Color,
        rail: bool,
    ) -> Result<ItemFrame, RippleError> {
        for color in [icon_color, text_color] {
            if ![color.r, color.g, color.b, color.a]
                .into_iter()
                .all(f32::is_finite)
            {
                return Err(RippleError::InvalidColor);
            }
        }
        let theme = ThemeValues::current(cx);
        let spatial = theme.motion(MotionRole::DefaultSpatial);
        let effects = theme.motion(MotionRole::DefaultEffects);
        spatial.validate()?;
        let animate_text = rail && item.show_label;
        if animate_text {
            effects.validate()?;
        }
        let target = ItemFrame {
            selection: if item.selected { 1.0 } else { 0.0 },
            position: if icon_at_start { 1.0 } else { 0.0 },
            icon: icon_color,
            text: text_color,
        };
        let mut slot = self.0.motion.borrow_mut();
        if !item.enabled || slot.as_ref().is_some_and(|old| !old.enabled) {
            self.0.input.clear_with_source();
        }
        let retained = slot.as_ref().filter(|_| !cx.is_reduced_motion());
        // Both items read icon color directly. Only AnimatedNavigationItem
        // mounts animateFloatAsState for position and animateColorAsState for
        // the label, including transitions to and from the disabled color.
        let animated = retained.filter(|_| rail);
        let label = animated.filter(|old| animate_text && old.text.is_some());
        let frame = ItemFrame {
            selection: retained.map_or(target.selection, |old| old.frame.selection),
            position: animated.map_or(target.position, |old| old.frame.position),
            icon: icon_color,
            text: label.map_or(text_color, |old| old.frame.text),
        };
        *slot = Some(Motion {
            enabled: item.enabled,
            target,
            frame,
            spatial,
            effects,
            selection: retained.map_or(ScalarMotion::Rest(target.selection), |old| old.selection),
            position: animated.map_or(ScalarMotion::Rest(target.position), |old| old.position),
            text: animate_text.then(|| {
                label
                    .and_then(|old| old.text.clone())
                    .unwrap_or_else(|| ColorLane::rest(text_color))
            }),
            last_frame: retained.map_or(Duration::ZERO, |old| old.last_frame),
        });
        Ok(frame)
    }

    /// `[dx, dy, width, height]` in dp. For Top, the mapped source subtracts
    /// the horizontal inset of the nominal 56 dp indicator and 12 dp vertically.
    /// Start uses zero deltas. The caller positions this overlay independently
    /// at the actual, full-width ripple pill, even while selection animates.
    pub(super) fn overlay<S: 'static>(
        &self,
        cx: &Cx<S>,
        outer: [f32; 2],
        [dx, dy, width, height]: [f32; 4],
        enabled: bool,
    ) -> Result<El, RippleError> {
        if !dx.is_finite() || !dy.is_finite() {
            return Err(RippleError::InvalidPosition);
        }
        let size = [width, height];
        if !size.into_iter().all(|v| v.is_finite() && v > 0.0) {
            return Err(RippleError::InvalidSize);
        }
        let mut overlay = el().absolute(0.0, 0.0).size(width, height).a11y_hidden();
        if enabled {
            let theme = ThemeValues::current(cx);
            let config = RippleParameters::default().resolve_in(
                cx,
                ContentColor::current(cx),
                &theme.color_scheme,
            );
            let pill = theme
                .shapes
                .full
                .resolve_outline([0.0, 0.0, width, height], button_direction(cx))
                .map_err(RippleError::Shape)?;
            self.0.input.sync_mapped(
                cx,
                config,
                outer,
                [dx, dy],
                RippleLayout {
                    size,
                    bounded_clip: Some(pill.clone()),
                    focus_ring_shape: Some(pill),
                },
            )?;
            overlay = self.0.input.overlay()?;
        }
        Ok(overlay.motion(Spring::NONE).inert())
    }

    pub(super) fn bind<S: 'static>(
        &self,
        target: El,
        label: &str,
        selected: bool,
        enabled: bool,
        on_press: impl Fn(&mut S) + 'static,
    ) -> El {
        // Rune resolves releases against the current handler at the down path.
        // Keep that path through rebuilds, but retire it on clear even when
        // the caller retains the state and its interaction source.
        let generation = self.0.generation.get().wrapping_add(1);
        self.0.generation.set(generation);
        let key = self
            .0
            .key
            .borrow_mut()
            .get_or_insert_with(|| {
                let source = self.press_source().source_id();
                format!("material-navigation-target-{source}-{generation}").into()
            })
            .clone();
        let mut target = target
            .key(&key)
            .role("tab")
            .checked(selected)
            .focus_selected(selected)
            .disabled(!enabled)
            .focusable(enabled);
        if !label.trim().is_empty() {
            target = target.label(label);
        }
        if enabled {
            let state = self.clone();
            target = target
                .keyboard_focus_only()
                .press_on_return()
                .press_on_space_release()
                .on_press(move |s: &mut S| {
                    // A queued activation can run after clear but before commit.
                    if state
                        .0
                        .key
                        .borrow()
                        .as_ref()
                        .is_some_and(|current| Rc::ptr_eq(current, &key))
                    {
                        on_press(s);
                    }
                });
            target = self.0.input.attach::<S>(target, true);
        } else {
            // Block click-through without advertising an activation action.
            target = target
                .hit()
                .on_hover_handler(TxHandler::any(|tx| tx.live_only()));
        }
        if self
            .0
            .motion
            .borrow()
            .as_ref()
            .is_some_and(Motion::needs_retarget)
        {
            target = target.child(ButtonInteractions::poll_after_build());
        }
        // Keep the caller's lifecycle handlers. A move can mount the
        // same state elsewhere before the previous path's unmount runs.
        let state = self.clone();
        target.child(
            el().key("material-navigation-lifecycle")
                .absolute(0.0, 0.0)
                .size(0.0, 0.0)
                .motion(Spring::NONE)
                .inert()
                .a11y_hidden()
                .on_mount_any(|tx| {
                    tx.live_only();
                    tx.request_poll();
                })
                .on_unmount_any(move |tx| {
                    tx.live_only();
                    if state.0.generation.get() == generation {
                        state.clear();
                    }
                }),
        )
    }
}

impl Motion {
    fn needs_retarget(&self) -> bool {
        self.selection.target() != self.target.selection
            || self.position.target() != self.target.position
            || self
                .text
                .as_ref()
                .is_some_and(|text| text.target() != self.target.text)
    }

    fn needs_frame(&self) -> bool {
        self.needs_retarget()
            || !matches!(self.selection, ScalarMotion::Rest(_))
            || !matches!(self.position, ScalarMotion::Rest(_))
            || self.text.as_ref().is_some_and(ColorLane::needs_frame)
    }

    fn poll(&mut self, tx: &mut Tx) -> Result<bool, RippleError> {
        let now = Duration::try_from_secs_f64(tx.t()).map_err(|_| RippleError::InvalidTime)?;
        // animate*AsState carries the last sampled value and velocity into a
        // reversal. Clamp undershoot only for layout; retain spatial overshoot.
        let advance = |mut lane: ScalarMotion, target: f32| -> Result<_, RippleError> {
            if lane.target() != target {
                let start = if matches!(lane, ScalarMotion::Rest(_)) {
                    now
                } else {
                    self.last_frame
                };
                lane = lane.retarget(target, self.spatial, start, false)?;
            }
            if !lane.running(now) {
                lane = ScalarMotion::Rest(target);
            }
            Ok((lane, lane.sample(now)?.0.max(0.0)))
        };
        let (selection, progress) = advance(self.selection, self.target.selection)?;
        let (position, placement) = advance(self.position, self.target.position)?;
        let mut text = self.text.clone();
        let frame = ItemFrame {
            selection: progress,
            position: placement,
            icon: self.target.icon,
            text: match &mut text {
                Some(lane) => {
                    lane.advance_as_state(self.target.text, self.effects, now, self.last_frame)?
                }
                None => self.target.text,
            },
        };
        let changed = frame != self.frame;
        self.frame = frame;
        self.selection = selection;
        self.position = position;
        self.text = text;
        self.last_frame = now;
        if self.needs_frame() {
            tx.wake_after(Duration::ZERO);
        }
        Ok(changed)
    }
}
