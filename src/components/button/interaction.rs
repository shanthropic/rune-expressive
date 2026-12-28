// Copyright 2021 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Retained interaction lifecycle and Rune indication wiring for buttons.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use rune::{BoolHandler, Color, Cx, El, Live, Pick, PointerButton, Tx, WakeKey};

use super::{
    ButtonDefaults, ButtonElevation, ButtonFace, ButtonShapes, ButtonSize, ButtonSizing,
    button_direction,
};
use crate::interaction::{
    IndicationBinding, PressId, PressInteractionReceiver, PressInteractionSource, ResolvedRipple,
    RippleError, RippleInteraction, RippleLayout, TouchPressAdapter, in_scroll_container,
};
use crate::motion::{MotionRole, MotionScheme};
use crate::shape::{LayoutDirection, Shape, ShapeOutline};
use crate::theme::ThemeValues;

#[path = "motion.rs"]
mod motion;
use motion::{ButtonMotion, Selection};

/// Retained interaction state for one button. Clones share the same visual and source.
///
/// Keep one per action and call [`Self::poll_button`] or [`Self::poll_all`] from the app
/// poll hook. Call [`Self::clear`] when removing the action. Rune owns activation.
/// In a [`crate::ScrollViewport`], touch feedback waits up to 100 ms for a
/// possible pan. A quick tap emits a paired press and release. Mouse feedback
/// starts immediately. Rune's passive press-ownership observer confirms the
/// winning target and reports cancellation, scroll takeover, disabling and
/// unmount without polling the element tree or registering a drag handler.
///
/// The observer exposes neither coordinates nor a release/cancel distinction.
/// The window-wide down observer supplies coordinates and flags a possible
/// handoff from Space. Rune's activation callback confirms successful release
/// before the next poll cancels any unactivated terminal. Touches query the hit
/// chain once to discover an Expressive scroll viewport. Raw Rune viewports
/// do not carry that marker.
/// A pointer taking over an armed Space press keeps its original centered
/// ripple until Rune releases or cancels the shared press.
/// Space activates on release. Moving focus or pressing Escape cancels the hold.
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
    pointer: RefCell<PointerState>,
    down: Cell<Option<PointerDown>>,
    attachment: Cell<u64>,
    hit: Arc<()>,
    wake_key: WakeKey,
}

#[derive(Clone, Copy)]
struct PointerDown {
    position: [f32; 2],
    window: [f32; 2],
    time: Duration,
    touch: bool,
}

#[derive(Default)]
enum PointerState {
    #[default]
    Idle,
    Held(PointerPress),
    // Rune queues ownership loss before on_press on a successful release.
    // Keep the contact until activation runs, then cancel it at the next poll
    // only if Rune did not activate this target.
    Ended(PointerPress),
}

struct PointerPress {
    contact: TouchPressAdapter,
    due: Option<Duration>,
    identity: Rc<()>,
}

// Foundation Clickable.kt's TapIndicationDelay uses ViewConfiguration.getTapTimeout().
const TAP_DELAY: Duration = Duration::from_millis(100);

// Private hit metadata keeps the caller's Rune key and semantics intact.
struct ButtonHit(Arc<()>);

#[derive(Clone)]
struct ButtonLayout {
    size: [f32; 2],
    sizing: ButtonSizing,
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

fn next_wake_key() -> WakeKey {
    // High-bit prefix avoids colliding with small app-chosen WakeKey IDs in the same runtime.
    static NEXT: AtomicU64 = AtomicU64::new(0x4D42_544E_0000_0001);
    WakeKey::new(NEXT.fetch_add(1, Ordering::Relaxed))
}

impl State {
    fn begin_pointer(&self, down: PointerDown, tx: &mut Tx) -> Rc<()> {
        let mut contact = TouchPressAdapter::pending(&self.source, down.position, 0);
        let due = if down.touch {
            let due = down.time.saturating_add(TAP_DELAY);
            tx.wake_at_key(self.wake_key, due.as_secs_f64());
            Some(due)
        } else {
            if contact.press_timeout_elapsed().is_none() {
                return Rc::new(());
            }
            tx.request_poll();
            None
        };
        let identity = Rc::new(());
        let previous = self.pointer.replace(PointerState::Held(PointerPress {
            contact,
            due,
            identity: identity.clone(),
        }));
        if due.is_none()
            && let PointerState::Held(prev) | PointerState::Ended(prev) = previous
            && prev.due.is_some()
        {
            tx.cancel_wake(self.wake_key);
        }
        identity
    }

    // Only Material's tap-indication delay needs a timer. Ownership terminals
    // arrive directly from Rune, including cancellation and scroll takeover.
    fn poll_pointer(&self, tx: &mut Tx) {
        self.indication.finish_button_input();
        // A covered target can see a window-wide down without winning it. Its
        // coordinates belong only to this input batch, never a later key press.
        self.down.set(None);
        let mut pointer = self.pointer.borrow_mut();
        let PointerState::Held(press) = &mut *pointer else {
            if let PointerState::Ended(press) = std::mem::take(&mut *pointer)
                && press.due.is_some()
            {
                tx.cancel_wake(self.wake_key);
            }
            return;
        };
        if press
            .contact
            .active_id()
            .is_some_and(|id| !self.source.has_press(id))
        {
            if press.due.is_some() {
                tx.cancel_wake(self.wake_key);
            }
            *pointer = PointerState::Idle;
            return;
        }
        let Some(due) = press.due else { return };
        let Ok(now) = Duration::try_from_secs_f64(tx.clock()) else {
            return;
        };
        if now < due {
            tx.wake_at_key(self.wake_key, due.as_secs_f64());
            return;
        }
        press.due = None;
        press.contact.press_timeout_elapsed();
    }

    fn end_capture(&self) -> (bool, bool) {
        self.down.set(None);
        let adopted = self.indication.cancel_adopted_space();
        match self.pointer.take() {
            PointerState::Held(press) | PointerState::Ended(press) => {
                (press.contact.active_id().is_some(), press.due.is_some())
            }
            PointerState::Idle => (adopted, false),
        }
    }

    fn cancel_pointer(&self, tx: &mut Tx) {
        let (had_press, had_due) = self.end_capture();
        if had_due {
            tx.cancel_wake(self.wake_key);
        }
        if had_press {
            tx.request_poll();
        }
    }

    fn suspended(&self, tx: &mut Tx) -> bool {
        if tx.window_visible() {
            return false;
        }
        // Rune freezes Tx::t while hidden and wakes poll on visibility changes.
        if self.end_capture().1 {
            tx.cancel_wake(self.wake_key);
        }
        self.indication.cancel_held_keys();
        true
    }

    fn detach(&self) {
        // Rune may keep a fallback ownership callback after the target leaves.
        // Its terminal belongs to this attachment, even if the state is reused.
        self.attachment.set(self.attachment.get().wrapping_add(1));
        self.end_capture();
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
            pointer: RefCell::new(PointerState::Idle),
            down: Cell::new(None),
            attachment: Cell::default(),
            hit: Arc::new(()),
            wake_key: next_wake_key(),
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
        self.0.end_capture();
        count
    }

    /// End only this target's pointer feedback on drag takeover. Concurrent
    /// keyboard and externally supplied presses retain their own lifetimes.
    pub(in crate::components) fn cancel_pointer(&self, tx: &mut Tx) {
        self.0.cancel_pointer(tx);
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
        self.sync_mapped(cx, configuration, layout.size, [0.0; 2], layout)
    }

    pub(in crate::components) fn sync_mapped<S: 'static>(
        &self,
        cx: &Cx<S>,
        configuration: Option<ResolvedRipple>,
        target_size: [f32; 2],
        offset: [f32; 2],
        layout: RippleLayout,
    ) -> Result<bool, RippleError> {
        let changed = self.0.indication.sync_mapped(
            cx,
            &self.0.source,
            configuration,
            Some(layout.clone()),
            Some(target_size),
            offset,
        )?;
        self.0.layout.replace(Some(ButtonLayout {
            size: target_size,
            sizing: ButtonSizing::ExactWidth,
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
            None => (spec.resolve_ripple(cx, &theme.color_scheme), None),
        };
        let text_toggle = spec.checked.is_some()
            && matches!(
                spec.sizing,
                ButtonSizing::Intrinsic | ButtonSizing::ExactWidth | ButtonSizing::Stacked { .. }
            );
        let layout = ButtonLayout {
            size: self.visual_size(spec.size, spec.sizing.exact_width()),
            sizing: spec.sizing,
            explicit: template,
            configuration,
            direction: spec.direction,
            scheme: *theme.motion_scheme,
            // Only text toggle buttons use FastSpatial. IconButton.kt and
            // SplitButton.kt keep DefaultEffects even for checked actions.
            shape_role: if text_toggle {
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
            spec.checked.map(|checked| Selection {
                checked,
                outline: if text_toggle { spec.border } else { None },
            }),
            layout,
        )
    }

    fn sync_visual<S: 'static>(
        &self,
        cx: &Cx<S>,
        shapes: &ButtonShapes,
        levels: ButtonElevation,
        enabled: bool,
        selection: Option<Selection>,
        layout: ButtonLayout,
    ) -> Result<Shape, RippleError> {
        let mut motion = ButtonMotion::sync(
            self.0.motion.borrow().as_ref(),
            cx,
            &self.0.source,
            shapes,
            levels,
            enabled,
            selection,
        )?;
        motion.resolve_outline(&layout)?;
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

    pub(super) fn outline(&self) -> Option<(f32, Live<Color>)> {
        self.0.motion.borrow().as_ref()?.outline()
    }

    /// The next build will use the latest measurement, including wrapped text.
    pub(in crate::components) fn visual_metrics(&self) -> Result<([f32; 2], f32), RippleError> {
        let layout = self.0.layout.borrow();
        let layout = layout.as_ref().ok_or(RippleError::MissingLayout)?;
        Ok((
            self.visual_size(layout.size, layout.sizing.exact_width()),
            layout.scale,
        ))
    }

    pub(in crate::components) fn visual_size(
        &self,
        fallback: [f32; 2],
        exact_width: bool,
    ) -> [f32; 2] {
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
        // preceding layout; exact measurement follows fractional-size changes.
        self.0.measured.get().map_or(fallback, |[w, h]| {
            [if exact_width { fallback[0] } else { w }, h]
        })
    }

    pub(super) fn observe_size(&self, visual: El) -> El {
        let visual = if self
            .0
            .motion
            .borrow()
            .as_ref()
            .is_some_and(|motion| motion.needs_retarget(self.0.source.is_pressed()))
        {
            visual.child(crate::motion::poll_after_build())
        } else {
            visual
        };
        let state = Rc::downgrade(&self.0);
        visual.on_layout_any_exact(move |[_, _, w, h], tx| {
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
                    || (layout.size[1] == h && (layout.sizing.exact_width() || layout.size[0] == w))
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
        if !self.poll_button_input(tx) {
            return Ok(false);
        }
        self.0.indication.poll(tx)
    }

    // The vertical group needs the latest delayed touch before validating
    // its own shape motion. Publish feedback only after those checks succeed.
    pub(in crate::components) fn poll_button_input(&self, tx: &mut Tx) -> bool {
        if self.0.suspended(tx) {
            return false;
        }
        self.0.poll_pointer(tx);
        true
    }

    /// Polls shape, elevation and toggle outline. A true result requests a rebuild.
    pub fn poll_button_motion(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        if !self.poll_button_input(tx) {
            return Ok(false);
        }
        self.poll_motion(tx)
    }

    fn poll_motion(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        let mut motion = self.0.motion.borrow_mut();
        let Some(motion) = motion.as_mut() else {
            return Ok(false);
        };
        let layout = self.0.layout.borrow();
        let layout = layout.as_ref().ok_or(RippleError::MissingLayout)?;
        motion.poll(
            self.0.source.is_pressed(),
            layout,
            &mut self.0.elevation_receiver.borrow_mut(),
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
        if !self.poll_button_input(tx) {
            return Ok(false);
        }
        self.poll_button_feedback(tx)
    }

    pub(in crate::components) fn poll_button_feedback(
        &self,
        tx: &mut Tx,
    ) -> Result<bool, RippleError> {
        let rebuild = self.poll_motion(tx)?;
        self.0.indication.poll(tx)?;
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

    /// Ends feedback and discards retained geometry when the action is removed.
    /// Rune owns activation. Give a replacement action a different `El::key`;
    /// clearing feedback alone cannot prevent a held press activating a new
    /// handler at the same Rune path.
    pub fn clear(&self) {
        self.0.detach();
        self.0.motion.take();
        self.0.layout.take();
        self.0.measured.take();
        self.0.radius.set(0.0);
    }

    /// Components that own the entire source also end externally supplied
    /// hover, focus and drag interactions before reusing their state.
    pub(in crate::components) fn clear_with_source(&self) {
        self.clear();
        let source = self.press_source();
        for start in source.active_interactions() {
            match start {
                RippleInteraction::DragStarted(id) => source.drag_cancel(id),
                RippleInteraction::HoverEntered(id) => source.hover_exit(id),
                RippleInteraction::Focused(id) => source.unfocus(id),
                _ => continue,
            };
        }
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
        let offset_y = layout.sizing.center_offset_y();
        let focus_ring = layout.configuration.is_some_and(|c| c.focus.is_some());
        let target = self
            .0
            .indication
            .bind_with_ownership(target, focus_ring, true);
        let attachment = self.0.attachment.get();
        let current = move |state: &Rc<State>| state.attachment.get() == attachment;
        let down = Rc::downgrade(&self.0);
        let ownership = down.clone();
        let up = down.clone();
        target
            .data(ButtonHit(Arc::clone(&self.0.hit)))
            .on_any_press(move |_: &mut S, button, point, tx| {
                tx.live_only();
                let Some(state) = down.upgrade().filter(current) else {
                    return;
                };
                state.down.set(None);
                if !tx.window_visible() || button != PointerButton::Primary {
                    return;
                }
                state.indication.button_pointer_down();
                if !(0.0..=point.w).contains(&point.x) || !(0.0..=point.h).contains(&point.y) {
                    return;
                }
                let Ok(time) = Duration::try_from_secs_f64(tx.clock()) else {
                    return;
                };
                // This observer supplies coordinates, never target arbitration.
                state.down.set(Some(PointerDown {
                    position: [
                        point.x - (point.w - size[0]).max(0.0) * 0.5,
                        point.y - (point.h - size[1]).max(0.0) * 0.5 - offset_y,
                    ],
                    window: [point.window_x, point.window_y],
                    time,
                    touch: point.touch(),
                }));
            })
            .chain_on_pressing_change_handler(BoolHandler::any(move |pressing, tx| {
                tx.live_only();
                let Some(state) = ownership.upgrade().filter(current) else {
                    return;
                };
                state.indication.button_pressing(pressing, tx);
                if !pressing {
                    match state.pointer.take() {
                        PointerState::Held(mut press) => {
                            if press.due.take().is_some() {
                                tx.cancel_wake(state.wake_key);
                            }
                            state.pointer.replace(PointerState::Ended(press));
                            tx.request_poll();
                        }
                        ended @ PointerState::Ended(_) => {
                            state.pointer.replace(ended);
                        }
                        PointerState::Idle => {}
                    }
                    return;
                }
                let Some(down) = state.down.take() else {
                    return;
                };
                if tx.by_keys() || !tx.window_visible() {
                    return;
                }
                let identity = state.begin_pointer(down, tx);
                if !down.touch {
                    return;
                }
                // Ownership is already confirmed. Only discover whether this
                // target inherits Material's scroll-indication delay.
                let weak = Rc::downgrade(&state);
                tx.elements_at_with(
                    down.window[0],
                    down.window[1],
                    Pick::new().interactive(true),
                    move |_: &mut S, hits, tx| {
                        tx.live_only();
                        let Some(state) = weak.upgrade() else { return };
                        let mut pointer = state.pointer.borrow_mut();
                        let PointerState::Held(press) = &mut *pointer else {
                            return;
                        };
                        if !Rc::ptr_eq(&press.identity, &identity) {
                            return;
                        }
                        let Some(hit) = hits.iter().find(|hit| {
                            hit.data::<ButtonHit>()
                                .is_some_and(|target| Arc::ptr_eq(&state.hit, &target.0))
                        }) else {
                            return;
                        };
                        if !in_scroll_container(hit) && press.due.take().is_some() {
                            press.contact.press_timeout_elapsed();
                            tx.cancel_wake(state.wake_key);
                            tx.request_poll();
                        }
                    },
                );
            }))
            .chain_on_press(move |_: &mut S, tx: &mut Tx| {
                let Some(state) = up.upgrade().filter(current).filter(|_| tx.window_visible())
                else {
                    return;
                };
                let released_space = state.indication.button_activated(tx);
                let released = if tx.press_point().is_some() {
                    match state.pointer.take() {
                        PointerState::Held(mut press) | PointerState::Ended(mut press) => {
                            if press.due.take().is_some() {
                                tx.cancel_wake(state.wake_key);
                            }
                            tx.request_poll();
                            press
                                .contact
                                .active_id()
                                .is_none_or(|id| state.source.has_press(id))
                                && press.contact.release().is_some()
                        }
                        PointerState::Idle => released_space,
                    }
                } else {
                    released_space
                };
                if released && let Some(motion) = state.motion.borrow_mut().as_mut() {
                    motion.released(tx);
                }
            })
    }
}
