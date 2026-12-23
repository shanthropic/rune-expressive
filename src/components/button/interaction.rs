// Copyright 2021 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Retained interaction lifecycle and Rune indication wiring for buttons.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use rune::{Anim, Cx, El, Pick, PointerButton, Transition, Tx, TxHandler};

use super::{
    ButtonDefaults, ButtonElevation, ButtonFace, ButtonShapes, ButtonSize, ButtonSizing,
    button_direction,
};
use crate::interaction::{
    Indication, IndicationBinding, PressId, PressInteractionReceiver, PressInteractionSource,
    ResolvedRipple, RippleError, RippleInteraction, RippleLayout, TouchPressAdapter,
    in_scroll_container,
};
use crate::motion::{MotionRole, MotionScheme};
use crate::shape::{LayoutDirection, Shape, ShapeOutline};
use crate::theme::ThemeValues;

#[path = "motion.rs"]
mod motion;
use motion::ButtonMotion;

/// Retained interaction state for one button. Clones share the same visual and source.
///
/// Keep one per action and call [`Self::poll_button`] or [`Self::poll_all`] from the app
/// poll hook. Call [`Self::clear`] when removing the action. Rune owns activation.
/// In a [`crate::ScrollViewport`], touch feedback waits up to 100 ms for a
/// possible pan. A quick tap emits a paired press and release. Mouse feedback
/// normally starts immediately. A covering handler that accepts only secondary
/// clicks can delay confirmation until the next capture check.
///
/// Rune turns a stationary touch into a secondary click at the host's long-press
/// timeout. This cancels the primary action even if there is no context menu.
/// Rune has no passive pointer-cancel event, so the adapter checks the presented
/// press state every 50 ms while held. A cancellation, scroll handoff or release
/// outside can take another interval and a frame to reach the indication. Rune's
/// element inspection visits the whole window. Hidden windows suspend polling
/// until Rune reports them visible again.
#[derive(Clone)]
pub struct ButtonInteractions(Rc<State>);

struct State {
    source: PressInteractionSource,
    indication: IndicationBinding,
    elevation_receiver: RefCell<PressInteractionReceiver>,
    motion: RefCell<Option<ButtonMotion>>,
    layout: RefCell<Option<ButtonLayout>>,
    measured: Cell<Option<[f32; 2]>>,
    radius: Cell<f32>,
    pointer: RefCell<Option<PointerPress>>,
    hit: Arc<()>,
}

struct PointerPress {
    contact: TouchPressAdapter,
    path: Rc<str>,
    next_check: Duration,
}

const CAPTURE_INTERVAL: Duration = Duration::from_millis(50);
// Foundation Clickable.kt's TapIndicationDelay uses ViewConfiguration.getTapTimeout().
const TAP_DELAY: Duration = Duration::from_millis(100);

// Private hit metadata keeps the caller's Rune key and semantics intact.
struct ButtonHit(Arc<()>);

#[derive(Clone)]
struct ButtonLayout {
    size: [f32; 2],
    exact_width: bool,
    explicit: Option<RippleLayout>,
    configuration: Option<ResolvedRipple>,
    direction: LayoutDirection,
    scheme: MotionScheme,
    shape_role: MotionRole,
    reduced: bool,
    scale: f32,
}

impl ButtonLayout {
    fn resolve(&self, shape: &Shape) -> Result<(RippleLayout, f32), RippleError> {
        // The retained face always clips its children, even without an indication.
        // Check the candidate before publishing either the layout or a motion frame.
        shape
            .rune_element_corners(self.size)
            .map_err(RippleError::Shape)?;
        let [width, height] = self.size;
        let outline = shape
            .resolve_outline([0.0, 0.0, width, height], self.direction)
            .map_err(RippleError::Shape)?;
        let radius = match &outline {
            ShapeOutline::RoundedRectangle { radii, .. } => radii[0],
            _ => 0.0,
        };
        let layout = if let Some(explicit) = &self.explicit {
            // ButtonSize::ripple_layout supplies full rounding as the resting mask.
            // Animate that mask with the button, preserving independent host outlines.
            let mut layout = explicit.clone();
            for mask in [&mut layout.bounded_clip, &mut layout.focus_ring_shape] {
                if matches!(mask, Some(ShapeOutline::RoundedRectangle { radii, .. })
                    if *radii == [width.min(height) * 0.5; 4])
                {
                    *mask = Some(outline.clone());
                }
            }
            layout
        } else {
            RippleLayout {
                size: self.size,
                bounded_clip: Some(outline.clone()),
                focus_ring_shape: Some(outline),
            }
        };
        Ok((layout, radius))
    }
}

impl State {
    fn begin_pointer(
        &self,
        path: &str,
        position: [f32; 2],
        down_at: Duration,
        delay: Duration,
        tx: &mut Tx,
    ) {
        let mut contact = TouchPressAdapter::pending(&self.source, position, 0);
        let wait = if delay.is_zero() {
            if contact.press_timeout_elapsed().is_none() {
                return;
            }
            tx.request_poll();
            CAPTURE_INTERVAL
        } else {
            delay
        };
        self.pointer.replace(Some(PointerPress {
            contact,
            path: Rc::from(path),
            next_check: down_at.saturating_add(wait),
        }));
        tx.wake_after(wait);
    }

    // Rune updates its press track after input and polling. Start on a later
    // frame and use the unscaled clock, even if shape motion is paused. Reading
    // ElementInfo visits the whole tree, so do it only for a held pointer.
    fn check_capture(self: &Rc<Self>, tx: &mut Tx) {
        let (id, path) = {
            let mut held = self.pointer.borrow_mut();
            let Some(pointer) = held.as_mut() else {
                return;
            };
            let id = pointer.contact.active_id();
            if id.is_some_and(|id| !self.source.has_press(id)) {
                *held = None;
                return;
            }
            let Ok(now) = Duration::try_from_secs_f64(tx.clock()) else {
                return;
            };
            if now < pointer.next_check {
                return;
            }
            pointer.next_check = now.saturating_add(CAPTURE_INTERVAL);
            (id, Rc::clone(&pointer.path))
        };
        let state = Rc::downgrade(self);
        tx.read_elements_erased(move |_, elements, tx| {
            tx.live_only();
            let Some(state) = state.upgrade() else { return };
            // A release or a new down can precede this deferred read.
            let mut pointer = state.pointer.borrow_mut();
            let Some(press) = pointer.as_mut().filter(|p| p.contact.active_id() == id) else {
                return;
            };
            // Each down and keyed rebind allocates a fresh path. Never use an
            // older frame to confirm or cancel its replacement, even at the same key.
            if !Rc::ptr_eq(&press.path, &path) {
                tx.wake_after(CAPTURE_INTERVAL);
                return;
            }
            if !tx.window_visible()
                || !elements
                    .iter()
                    .any(|e| e.path == *path && !e.inert && !e.exiting && e.press > 0.0)
            {
                // Dropping a pending contact is silent. An active one cancels
                // just its own press, preserving any concurrent keyboard input.
                *pointer = None;
                if id.is_some() && tx.window_visible() {
                    tx.request_poll();
                    tx.wake_after(Duration::ZERO);
                }
                return;
            }
            if id.is_none() {
                if press.contact.press_timeout_elapsed().is_none() {
                    *pointer = None;
                    return;
                }
                // A deferred read can run after the frame's final poll.
                tx.request_poll();
                tx.wake_after(Duration::ZERO);
            }
            tx.wake_after(CAPTURE_INTERVAL);
        });
    }

    fn end_capture(&self) -> bool {
        self.pointer
            .take()
            .is_some_and(|p| p.contact.active_id().is_some())
    }

    fn cancel_pointer(&self, tx: &mut Tx) {
        if self.end_capture() {
            tx.request_poll();
        }
    }

    fn suspended(&self, tx: &Tx) -> bool {
        if tx.window_visible() {
            return false;
        }
        // Rune freezes Tx::t while hidden and wakes poll on visibility changes.
        self.end_capture();
        self.indication.cancel_held_keys();
        true
    }

    fn detach(&self) {
        self.pointer.take();
        self.source.cancel_all();
        self.indication.detach();
        self.elevation_receiver.borrow_mut().poll_interactions();
    }
}

impl Default for ButtonInteractions {
    fn default() -> Self {
        Self::new()
    }
}

impl ButtonInteractions {
    pub fn new() -> Self {
        let source = PressInteractionSource::new();
        Self(Rc::new(State {
            indication: IndicationBinding::for_source(&source),
            elevation_receiver: RefCell::new(source.subscribe()),
            source,
            motion: RefCell::new(None),
            layout: RefCell::new(None),
            measured: Cell::new(None),
            radius: Cell::new(0.0),
            pointer: RefCell::new(None),
            hit: Arc::new(()),
        }))
    }

    pub fn press_source(&self) -> &PressInteractionSource {
        &self.0.source
    }

    /// Reports a host-selected press position in visual-local logical points.
    pub fn press(&self, position: [f32; 2]) -> Option<PressId> {
        self.0.source.press(position)
    }

    pub fn release(&self, id: PressId) -> bool {
        self.0.source.release(id)
    }

    pub fn cancel(&self, id: PressId) -> bool {
        self.0.source.cancel(id)
    }

    pub fn cancel_all(&self) -> usize {
        let count = self.0.source.cancel_all();
        self.0.pointer.take();
        count
    }

    /// Cancel held keys if the host consumes a release before Rune delivers it.
    pub fn cancel_keyboard(&self, tx: &mut Tx) {
        self.0.indication.cancel_keyboard(tx);
    }

    /// Overrides automatic measurement and theme indication with an exact inner layout
    /// and resolved policy. Call each build before rendering. `None` disables indication
    /// while keeping input, corner motion and elevation active. Full-round masks from
    /// [`ButtonSize::ripple_layout`] follow the animated corners. Other supplied masks
    /// keep their own geometry.
    pub fn sync<S: 'static>(
        &self,
        cx: &Cx<S>,
        configuration: Option<ResolvedRipple>,
        layout: RippleLayout,
    ) -> Result<bool, RippleError> {
        let changed = self.0.indication.sync_resolved(
            cx,
            &self.0.source,
            configuration,
            Some(layout.clone()),
        )?;
        self.0.layout.replace(Some(ButtonLayout {
            size: layout.size,
            exact_width: true,
            explicit: Some(layout),
            configuration,
            direction: button_direction(cx),
            scheme: *ThemeValues::current(cx).motion_scheme,
            shape_role: MotionRole::DefaultEffects,
            reduced: cx.is_reduced_motion(),
            scale: cx.env().scale,
        }));
        Ok(changed)
    }

    /// Synchronizes the size token's shape and indication after [`Self::sync`].
    /// Returns the current physical top-left radius in logical points.
    pub fn sync_button<S: 'static>(
        &self,
        cx: &Cx<S>,
        size: ButtonSize,
        enabled: bool,
    ) -> Result<f32, RippleError> {
        let mut layout = self
            .0
            .layout
            .borrow()
            .clone()
            .ok_or(RippleError::MissingLayout)?;
        let theme = ThemeValues::current(cx);
        layout.scheme = *theme.motion_scheme;
        layout.direction = button_direction(cx);
        layout.reduced = cx.is_reduced_motion();
        layout.scale = cx.env().scale;
        let shapes = ButtonDefaults::shapes_for(size, &theme.shapes);
        let levels = self.0.motion.borrow().as_ref().map_or_default(|m| m.levels);
        self.sync_visual(cx, &shapes, levels, enabled, None, layout)?;
        Ok(self.corner_radius())
    }

    pub(super) fn prepare<S: 'static>(
        &self,
        cx: &Cx<S>,
        spec: &ButtonFace,
    ) -> Result<Shape, RippleError> {
        let theme = ThemeValues::current(cx);
        let (configuration, template) = match self
            .0
            .layout
            .borrow()
            .as_ref()
            .filter(|l| l.explicit.is_some())
        {
            Some(layout) => (layout.configuration, layout.explicit.clone()),
            None => (
                match Indication::current(cx).unwrap_or_default() {
                    Indication::None => None,
                    Indication::Ripple(params) => {
                        params.resolve_in(cx, spec.colors.1, &theme.color_scheme)
                    }
                },
                None,
            ),
        };
        let layout = ButtonLayout {
            size: self.visual_size(spec.size, spec.sizing.exact_width()),
            exact_width: spec.sizing.exact_width(),
            explicit: template,
            configuration,
            direction: spec.direction,
            scheme: *theme.motion_scheme,
            // Only text toggle buttons use FastSpatial. IconButton.kt and
            // SplitButton.kt keep DefaultEffects even for checked actions.
            shape_role: if spec.checked.is_some() && spec.sizing == ButtonSizing::ExactWidth {
                MotionRole::FastSpatial
            } else {
                MotionRole::DefaultEffects
            },
            reduced: cx.is_reduced_motion(),
            scale: cx.env().scale,
        };
        self.sync_visual(
            cx,
            &spec.shapes,
            spec.elevation,
            spec.enabled,
            spec.checked,
            layout,
        )
    }

    fn sync_visual<S: 'static>(
        &self,
        cx: &Cx<S>,
        shapes: &ButtonShapes,
        levels: ButtonElevation,
        enabled: bool,
        checked: Option<bool>,
        layout: ButtonLayout,
    ) -> Result<Shape, RippleError> {
        let motion = ButtonMotion::sync(
            self.0.motion.borrow().as_ref(),
            cx,
            &self.0.source,
            shapes,
            levels,
            enabled,
            checked,
        )?;
        let shape = motion.shape();
        let (resolved, radius) = layout.resolve(&shape)?;
        if enabled {
            self.0.indication.sync_resolved(
                cx,
                &self.0.source,
                layout.configuration,
                Some(resolved),
            )?;
        } else {
            self.0.detach();
        }
        self.0.radius.set(radius);
        self.0.motion.replace(Some(motion));
        self.0.layout.replace(Some(layout));
        Ok(shape)
    }

    /// Latest physical top-left rounded corner in logical points.
    pub fn corner_radius(&self) -> f32 {
        self.0.radius.get()
    }

    pub(super) fn elevation_dp(&self) -> f32 {
        self.0
            .motion
            .borrow()
            .as_ref()
            .map_or(0.0, |m| m.elevation_dp)
    }

    pub(super) fn visual_size(&self, fallback: [f32; 2], exact_width: bool) -> [f32; 2] {
        if let Some(layout) = self
            .0
            .layout
            .borrow()
            .as_ref()
            .filter(|l| l.explicit.is_some())
        {
            return layout.size;
        }
        // Group widths are already resolved for this frame. Rune reports the
        // preceding layout and can skip a change of half a point or less.
        self.0.measured.get().map_or(fallback, |[w, h]| {
            [if exact_width { fallback[0] } else { w }, h]
        })
    }

    // A change during a build can leave a button or group waiting for a poll.
    // Each reversal needs a fresh mount even if the previous observer is still
    // present. Keep the visual and its measured content on stable paths.
    pub(in crate::components) fn poll_after_build() -> El {
        let generation = rune::commit_generation();
        rune::el()
            .key(format!("material-button-wake-{generation}"))
            .absolute(0.0, 0.0)
            .size(0.0, 0.0)
            .transition(Transition::none())
            .inert()
            .a11y_hidden()
            .on_mount_handler(TxHandler::any(|tx| {
                tx.live_only();
                tx.request_poll();
            }))
    }

    pub(super) fn observe_size(&self, visual: El) -> El {
        let visual = if self
            .0
            .motion
            .borrow()
            .as_ref()
            .is_some_and(|motion| motion.needs_retarget(self.0.source.is_pressed()))
        {
            visual.child(Self::poll_after_build())
        } else {
            visual
        };
        let state = Rc::downgrade(&self.0);
        visual.on_layout_any(move |[_, _, w, h], tx| {
            let Some(state) = state.upgrade() else {
                return tx.live_only();
            };
            if ![w, h].into_iter().all(|v| v.is_finite() && v > 0.0) {
                state.cancel_pointer(tx);
                return tx.live_only();
            }
            state.measured.set(Some([w, h]));
            if state.layout.borrow().as_ref().is_none_or(|layout| {
                layout.explicit.is_some()
                    || (layout.size[1] == h && (layout.exact_width || layout.size[0] == w))
            }) {
                tx.live_only();
            }
        })
    }

    /// Absolute indication overlay for appending above content. Disabled indications
    /// return an empty, layout-neutral element.
    pub fn overlay(&self) -> Result<El, RippleError> {
        self.overlay_with_border(None)
    }

    pub(super) fn overlay_with_border(&self, border: Option<El>) -> Result<El, RippleError> {
        if self.0.layout.borrow().is_none() {
            return Err(RippleError::MissingLayout);
        }
        Ok(self
            .0
            .indication
            .overlay(border)?
            .unwrap_or_else(|| rune::el().absolute(0.0, 0.0).size(0.0, 0.0).a11y_hidden()))
    }

    /// Drains the indication receiver and publishes one live frame. The result
    /// reports publication only. Rune redraws live layers directly.
    pub fn poll(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        if self.0.suspended(tx) {
            return Ok(false);
        }
        self.0.check_capture(tx);
        self.0.indication.poll(tx)
    }

    /// Polls shape and elevation. A true result requests a geometry rebuild.
    pub fn poll_button_motion(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        if self.0.suspended(tx) {
            return Ok(false);
        }
        self.0.check_capture(tx);
        let mut motion = self.0.motion.borrow_mut();
        let Some(motion) = motion.as_mut() else {
            return Ok(false);
        };
        let layout = self.0.layout.borrow();
        let layout = layout.as_ref().ok_or(RippleError::MissingLayout)?;
        motion.poll(
            self.0.source.is_pressed(),
            layout.size,
            &mut self.0.elevation_receiver.borrow_mut(),
            layout.scheme.get(layout.shape_role),
            tx,
            |shape| {
                let (resolved, radius) = layout.resolve(shape)?;
                if let Some(ripple) = self.0.indication.ripple() {
                    ripple.configure(
                        layout.configuration,
                        resolved,
                        layout.scheme,
                        layout.reduced,
                        layout.scale,
                    )?;
                }
                self.0.radius.set(radius);
                Ok(())
            },
        )
    }

    /// Polls all button motion, returning only whether the view must rebuild.
    pub fn poll_button(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        let rebuild = self.poll_button_motion(tx)?;
        if tx.window_visible() {
            self.0.indication.poll(tx)?;
        }
        Ok(rebuild)
    }

    /// Polls a retained set of buttons from one app poll hook.
    pub fn poll_all(buttons: &[Self], tx: &mut Tx) -> Result<bool, RippleError> {
        let mut rebuild = false;
        for button in buttons {
            rebuild |= button.poll_button(tx)?;
        }
        Ok(rebuild)
    }

    /// Sends a direct host event to the indication. Use [`Self::press_source`]
    /// for interactions that also affect button motion and other subscribers.
    pub fn handle(&self, interaction: RippleInteraction, tx: &mut Tx) -> Result<bool, RippleError> {
        self.0
            .indication
            .ripple()
            .map_or(Ok(false), |ripple| ripple.handle_tx(interaction, tx))
    }

    /// Publishes a live animation frame without draining queued input.
    pub fn poll_animation(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        if self.0.suspended(tx) {
            return Ok(false);
        }
        self.0
            .indication
            .ripple()
            .map_or(Ok(false), |ripple| ripple.poll(tx))
    }

    /// Ends owned input and discards retained geometry when the action is removed.
    pub fn clear(&self) {
        self.0.detach();
        self.0.motion.take();
        self.0.layout.take();
        self.0.measured.take();
        self.0.radius.set(0.0);
    }

    pub(crate) fn attach<S: 'static>(&self, target: El, enabled: bool) -> El {
        if !enabled {
            return target;
        }
        let layout = self.0.layout.borrow();
        let Some(layout) = layout.as_ref() else {
            return target;
        };
        let size = layout.size;
        let focus_ring = layout.configuration.is_some_and(|c| c.focus.is_some());
        let target = self.0.indication.bind_input(target, focus_ring);
        let down = Rc::downgrade(&self.0);
        let moved = down.clone();
        let up = down.clone();
        target
            .data(ButtonHit(Arc::clone(&self.0.hit)))
            // Rune can rebind a held keyed target when an ancestor moves.
            .bind_path(move |path, _| {
                if let Some(state) = moved.upgrade()
                    && let Some(press) = state.pointer.borrow_mut().as_mut()
                    && press.path.as_ref() != path
                {
                    press.path = Rc::from(path);
                }
            })
            // A neutral press style exposes capture through ElementInfo::press
            // without taking drags or context menus from the surrounding UI.
            .press_brightness(1.0)
            .press_motion(Anim::INSTANT, Anim::INSTANT)
            .on_any_press(move |_: &mut S, button, point, tx| {
                tx.live_only();
                let Some(state) = down.upgrade() else { return };
                // Rune only reports the first down of a gesture. Secondary
                // and middle presses can also light up the native press track.
                state.cancel_pointer(tx);
                if !tx.window_visible()
                    || button != PointerButton::Primary
                    || !(0.0..=point.w).contains(&point.x)
                    || !(0.0..=point.h).contains(&point.y)
                {
                    return;
                }
                // Rune runs the deferred pick on the frame's merged Tx, which
                // doesn't carry the original handler's clock.
                let Ok(down_at) = Duration::try_from_secs_f64(tx.clock()) else {
                    return;
                };
                // A hover or secondary-only overlay can be the first interactive
                // hit while Rune gives the primary press to the button beneath it.
                tx.elements_at_with(
                    point.window_x,
                    point.window_y,
                    Pick::new().interactive(true),
                    move |_: &mut S, hits, tx| {
                        tx.live_only();
                        if !tx.window_visible()
                            || state.layout.borrow().is_none()
                            || state.motion.borrow().as_ref().is_some_and(|m| !m.enabled)
                        {
                            return;
                        }
                        let Some((index, hit)) = hits.iter().enumerate().find(|(_, hit)| {
                            hit.data::<ButtonHit>()
                                .is_some_and(|target| Arc::ptr_eq(&state.hit, &target.0))
                        }) else {
                            return;
                        };
                        let delay = if point.touch() && in_scroll_container(hit) {
                            TAP_DELAY
                        } else if index > 0 {
                            CAPTURE_INTERVAL
                        } else {
                            Duration::ZERO
                        };
                        // Expanded hits can start outside the visual. The bounded
                        // ripple clips its paint while preserving that origin.
                        let position = [
                            point.x - (point.w - size[0]).max(0.0) * 0.5,
                            point.y - (point.h - size[1]).max(0.0) * 0.5,
                        ];
                        state.begin_pointer(hit.path(), position, down_at, delay, tx);
                    },
                );
            })
            .chain_on_press_tx(move |_: &mut S, tx| {
                if tx.press_point().is_some()
                    && let Some(state) = up.upgrade()
                    && let Some(mut pointer) = state.pointer.take()
                    && tx.window_visible()
                {
                    if pointer
                        .contact
                        .active_id()
                        .is_none_or(|id| state.source.has_press(id))
                        && pointer.contact.release().is_some()
                        && let Some(motion) = state.motion.borrow_mut().as_mut()
                    {
                        motion.pointer_released(tx);
                    }
                    tx.request_poll();
                }
            })
    }
}
