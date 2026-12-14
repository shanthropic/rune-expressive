// Copyright 2021 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Retained interaction lifecycle and Rune indication wiring for buttons.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use rune::{
    BoolHandler, Cx, El, PhysicalInput, PhysicalInputHandler, Pick, PointerButton, Tx, TxHandler,
};

use super::{
    ButtonDefaults, ButtonElevation, ButtonFace, ButtonShapes, ButtonSize, ButtonSizing,
    button_direction,
};
use crate::interaction::{
    Indication, IndicationBinding, PressId, PressInteractionReceiver, PressInteractionSource,
    ResolvedRipple, RippleError, RippleInteraction, RippleLayout,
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
/// The passive down observer checks the presented hit, then watches for activation,
/// hover exit, focus loss and touch scroll movement. Rune does not expose the winning
/// gesture or a passive cancellation event. A handoff without visible movement,
/// or a horizontal pan during group width animation, can require the gesture
/// owner to call [`Self::cancel_all`].
#[derive(Clone)]
pub struct ButtonInteractions(Rc<State>);

struct State {
    source: PressInteractionSource,
    indication: IndicationBinding,
    elevation_receiver: RefCell<PressInteractionReceiver>,
    motion: RefCell<Option<ButtonMotion>>,
    layout: RefCell<Option<ButtonLayout>>,
    bounds: Cell<Option<[f32; 4]>>,
    radius: Cell<f32>,
    pointer: Cell<Option<PointerPress>>,
    hit: Arc<()>,
}

#[derive(Clone, Copy)]
struct PointerPress {
    id: PressId,
    touch: bool,
}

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
    fn cancel_pointer(&self, tx: &mut Tx) {
        if let Some(pointer) = self.pointer.take() {
            self.source.cancel(pointer.id);
            tx.request_poll();
        }
    }

    fn detach(&self) {
        self.pointer.take();
        self.source.cancel_all();
        self.indication.detach();
        self.elevation_receiver.borrow_mut().poll_interactions();
    }
}

impl Drop for State {
    fn drop(&mut self) {
        if let Some(pointer) = self.pointer.take() {
            self.source.cancel(pointer.id);
        }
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
            bounds: Cell::new(None),
            radius: Cell::new(0.0),
            pointer: Cell::new(None),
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
        self.0.pointer.take();
        self.0.source.cancel_all()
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
            shape_role: if spec.checked.is_some() && spec.sizing != ButtonSizing::Split {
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
        self.0.bounds.get().map_or(fallback, |[_, _, w, h]| {
            [if exact_width { fallback[0] } else { w }, h]
        })
    }

    pub(super) fn observe_size(&self, visual: El) -> El {
        // Selection or enabled state can change after the last poll. An idle
        // reversal needs its own mount even if the preceding observer is still
        // present. Keep the visual and its measured content on stable paths.
        let visual = if self
            .0
            .motion
            .borrow()
            .as_ref()
            .is_some_and(|motion| motion.needs_retarget(self.0.source.is_pressed()))
        {
            visual.child(
                rune::el()
                    .key(format!(
                        "material-button-shape-{}",
                        rune::commit_generation()
                    ))
                    .absolute(0.0, 0.0)
                    .size(0.0, 0.0)
                    .inert()
                    .a11y_hidden()
                    .on_mount_handler(TxHandler::any(|tx| {
                        tx.live_only();
                        tx.request_poll();
                    })),
            )
        } else {
            visual
        };
        let state = Rc::downgrade(&self.0);
        visual.on_layout_any(move |rect @ [x, y, w, h], tx| {
            let Some(state) = state.upgrade() else {
                return tx.live_only();
            };
            if ![w, h].into_iter().all(|v| v.is_finite() && v > 0.0) {
                state.cancel_pointer(tx);
                return tx.live_only();
            }
            let old = state.bounds.replace(Some(rect));
            // A vertical pan moves both edges together, even as a group changes
            // width. Resizing around the center or a fixed edge does not. The
            // group's own horizontal shifts are ambiguous while width changes.
            if state.pointer.get().is_some_and(|p| p.touch)
                && old.is_some_and(|[ox, oy, ow, oh]| {
                    (y < oy && y + h < oy + oh)
                        || (y > oy && y + h > oy + oh)
                        || (w == ow && x != ox)
                })
            {
                state.cancel_pointer(tx);
            }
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
        self.0.indication.poll(tx)
    }

    /// Polls shape and elevation. A true result requests a geometry rebuild.
    pub fn poll_button_motion(&self, tx: &mut Tx) -> Result<bool, RippleError> {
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
        self.poll(tx)?;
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
        self.0.bounds.take();
        self.0.radius.set(0.0);
    }

    pub(super) fn attach<S: 'static>(&self, target: El, enabled: bool) -> El {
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
        let up = down.clone();
        let hover = down.clone();
        let focus = down.clone();
        let physical = down.clone();
        target
            .data(ButtonHit(Arc::clone(&self.0.hit)))
            .on_any_press(move |_: &mut S, button, point, tx| {
                tx.live_only();
                if button != PointerButton::Primary {
                    return;
                }
                let Some(state) = down.upgrade() else { return };
                state.cancel_pointer(tx);
                if !(0.0..=point.w).contains(&point.x) || !(0.0..=point.h).contains(&point.y) {
                    return;
                }
                // on_any_press is window-wide. Check the topmost presented hit
                // before publishing a start. No drag recognizer is installed.
                tx.element_at_with(
                    point.window_x,
                    point.window_y,
                    Pick::new().interactive(true),
                    move |_: &mut S, picked, tx| {
                        tx.live_only();
                        if state.motion.borrow().as_ref().is_none_or(|m| !m.enabled)
                            || picked
                                .as_ref()
                                .and_then(|p| p.data::<ButtonHit>())
                                .is_none_or(|target| !Arc::ptr_eq(&state.hit, &target.0))
                        {
                            return;
                        }
                        let local = |value: f32, outer: f32, inner: f32| {
                            (value - (outer - inner).max(0.0) * 0.5).clamp(0.0, inner)
                        };
                        let position = [
                            local(point.x, point.w, size[0]),
                            local(point.y, point.h, size[1]),
                        ];
                        if let Some(id) = state.source.press(position) {
                            state.pointer.set(Some(PointerPress {
                                id,
                                touch: point.touch(),
                            }));
                            tx.request_poll();
                        }
                    },
                );
            })
            .chain_on_press_tx(move |_: &mut S, tx| {
                if tx.press_point().is_some()
                    && let Some(state) = up.upgrade()
                    && let Some(pointer) = state.pointer.take()
                {
                    if state.source.release(pointer.id)
                        && let Some(motion) = state.motion.borrow_mut().as_mut()
                    {
                        motion.pointer_released(tx);
                    }
                    tx.request_poll();
                }
            })
            // Tx::pressing is populated for link-hover dispatch only at this
            // Rune pin. Testing it in poll would cancel even a held button.
            .chain_on_hover_change_handler(BoolHandler::any(move |inside, tx| {
                if !inside
                    && let Some(state) = hover.upgrade()
                    && state.pointer.get().is_some_and(|p| !p.touch)
                {
                    state.cancel_pointer(tx);
                }
            }))
            .chain_on_focus_change_handler(BoolHandler::any(move |focused, tx| {
                if !focused && let Some(state) = focus.upgrade() {
                    state.cancel_pointer(tx);
                }
            }))
            .chain_on_physical_input_handler(PhysicalInputHandler::any(move |event, tx| {
                if matches!(event, PhysicalInput::FocusLost)
                    && let Some(state) = physical.upgrade()
                {
                    state.cancel_pointer(tx);
                }
                false
            }))
    }
}
