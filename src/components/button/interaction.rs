// Copyright 2021 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Retained interaction lifecycle and Rune indication wiring for buttons.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use rune::{Cx, El, Key, PointerButton, Tx};

use crate::interaction::{
    PressId, PressInteractionReceiver, PressInteractionSource, ResolvedRipple, RippleError,
    RippleInteraction, RippleLayout, RippleState,
};

#[path = "motion.rs"]
mod motion;
use motion::ButtonShapeMotion;

#[derive(Clone, Copy, PartialEq, Eq)]
enum KeyboardKey {
    Space,
    Enter,
}

/// Retained interaction state for one button.
///
/// Create once per button and keep it in application state. Ordinary pointer/touch press and
/// activation release are observed by the button adapter; call `press`, `release`, or `cancel`
/// only when a host supplies a custom gesture lifecycle. This adapter never installs a drag
/// recognizer or alters Rune's gesture arbitration. Rune focus and hover changes are wired
/// automatically by [`super::Button::view_with_interactions`].
#[derive(Clone)]
pub struct ButtonInteractions {
    presses: PressInteractionSource,
    receiver: Rc<RefCell<PressInteractionReceiver>>,
    pointer_press: Rc<Cell<Option<PressId>>>,
    layout_size: Rc<Cell<[f32; 2]>>,
    explicit_layout: Rc<Cell<bool>>,
    keyboard_press: Rc<Cell<Option<PressId>>>,
    keyboard_key: Rc<Cell<Option<KeyboardKey>>>,
    keyboard_center: Rc<Cell<[f32; 2]>>,
    shape_motion: Rc<RefCell<ButtonShapeMotion>>,
    ripple: Rc<RippleState>,
}

impl Default for ButtonInteractions {
    fn default() -> Self {
        Self::new()
    }
}

impl ButtonInteractions {
    pub fn new() -> Self {
        let presses = PressInteractionSource::new();
        let receiver = presses.subscribe();
        let shape_motion = ButtonShapeMotion::new(presses.clone());
        Self {
            presses,
            receiver: Rc::new(RefCell::new(receiver)),
            pointer_press: Rc::new(Cell::new(None)),
            layout_size: Rc::new(Cell::new([0.0; 2])),
            explicit_layout: Rc::new(Cell::new(false)),
            keyboard_press: Rc::new(Cell::new(None)),
            keyboard_key: Rc::new(Cell::new(None)),
            keyboard_center: Rc::new(Cell::new([0.0; 2])),
            shape_motion: Rc::new(RefCell::new(shape_motion)),
            ripple: Rc::new(RippleState::new()),
        }
    }

    pub fn press_source(&self) -> &PressInteractionSource {
        &self.presses
    }

    /// Reports a host-selected press position in button-local logical points.
    pub fn press(&self, position: [f32; 2]) -> Option<PressId> {
        self.presses.press(position)
    }

    pub fn release(&self, id: PressId) -> bool {
        self.presses.release(id)
    }

    pub fn cancel(&self, id: PressId) -> bool {
        self.presses.cancel(id)
    }

    pub fn cancel_all(&self) -> usize {
        self.presses.cancel_all()
    }

    /// Updates the ripple policy and measured button geometry on each view build.
    pub fn sync<S: 'static>(
        &self,
        cx: &Cx<S>,
        configuration: Option<ResolvedRipple>,
        layout: RippleLayout,
    ) -> Result<bool, RippleError> {
        self.explicit_layout.set(true);
        self.sync_inner(cx, configuration, layout)
    }

    fn sync_inner<S: 'static>(
        &self,
        cx: &Cx<S>,
        configuration: Option<ResolvedRipple>,
        layout: RippleLayout,
    ) -> Result<bool, RippleError> {
        let center = [layout.size[0] * 0.5, layout.size[1] * 0.5];
        let motion = cx
            .provided::<crate::MotionScheme>()
            .map_or_else(crate::MotionScheme::default, |scheme| *scheme);
        let reduced = cx.is_reduced_motion();
        let scale = cx.env().scale;
        let synced = self.ripple.sync(cx, configuration, layout.clone())?;
        self.layout_size.set(layout.size);
        self.keyboard_center.set(center);
        self.shape_motion
            .borrow_mut()
            .set_layout(configuration, layout, motion, reduced, scale);
        Ok(synced)
    }

    /// Seeds the ordinary button path with a conservative layout when the caller has not
    /// supplied measured geometry. Explicit `sync` still wins for custom content or exact clips.
    pub(super) fn ensure_default_layout<S: 'static>(
        &self,
        cx: &Cx<S>,
        size: super::ButtonSize,
        configuration: Option<ResolvedRipple>,
        width: f32,
    ) -> Result<(), RippleError> {
        if !self.explicit_layout.get() {
            self.sync_inner(
                cx,
                configuration,
                size.ripple_layout([width.max(size.minimum_width_dp()), size.height_dp()]),
            )?;
        }
        Ok(())
    }

    /// Synchronizes sampled button corner motion and the ripple clip from one radius.
    /// Call after Self::sync with the final measured ripple layout and before drawing.
    /// Returns the current sampled radius in logical points for both the drawn shape and clip.
    pub fn sync_button<S: 'static>(
        &self,
        cx: &Cx<S>,
        size: super::ButtonSize,
        enabled: bool,
    ) -> Result<f32, RippleError> {
        let radius = self
            .shape_motion
            .borrow_mut()
            .sync_button(cx, size, enabled, &self.ripple)?;
        if !enabled {
            self.cancel_keyboard_press();
        }
        Ok(radius)
    }

    /// Latest sampled button corner radius in logical points.
    pub fn corner_radius(&self) -> f32 {
        self.shape_motion.borrow().radius()
    }

    /// Returns the absolute indication overlay for appending above button content.
    pub fn overlay(&self) -> Result<El, RippleError> {
        self.ripple.overlay()
    }

    /// Polls queued press events through the shared retained ripple implementation.
    /// A true result means a live ripple layer was published; it does not request a view rebuild.
    pub fn poll(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        self.ripple
            .poll_press_source(&mut self.receiver.borrow_mut(), tx)
    }

    /// Polls button shape motion and keeps the ripple clip at that same sampled radius.
    /// A true result means the button view must rebuild; ripple live-layer publications do not
    /// contribute to this result. Call Self::poll separately for queued ripple interactions.
    pub fn poll_button_motion(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        self.shape_motion.borrow_mut().poll(tx, &self.ripple)
    }

    /// Polls shape motion and ripple live state, returning only whether the button view must rebuild.
    /// Ripple publication results are intentionally ignored; they redraw their live layers directly.
    /// Use this in place of separately polling shape motion, press-source ripple events, and animation.
    pub fn poll_button(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        let rebuild = self.poll_button_motion(tx)?;
        let _ = self.poll(tx)?;
        let _ = self.poll_animation(tx)?;
        Ok(rebuild)
    }

    /// Polls a retained set of button indications from one app poll hook.
    pub fn poll_all(buttons: &[Self], tx: &mut Tx) -> Result<bool, RippleError> {
        let mut rebuild = false;
        for button in buttons {
            rebuild |= button.poll_button(tx)?;
        }
        Ok(rebuild)
    }

    /// Feeds an additional host event, such as drag state, to the same ripple machine.
    pub fn handle(&self, interaction: RippleInteraction, tx: &mut Tx) -> Result<bool, RippleError> {
        self.ripple.handle_tx(interaction, tx)
    }

    /// Publishes pending ripple animation frames; true means live-layer publication, not rebuild.
    pub fn poll_animation(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        self.ripple.poll(tx)
    }

    /// Clears retained indication state when the button is detached.
    pub fn clear(&self) {
        if let Some(id) = self.pointer_press.take() {
            self.presses.cancel(id);
        }
        self.cancel_keyboard_press();
        self.shape_motion.borrow_mut().clear();
        self.ripple.clear();
    }

    fn cancel_keyboard_press(&self) {
        self.presses.cancel_all();
        self.receiver.borrow_mut().poll();
        self.keyboard_press.take();
        self.keyboard_key.take();
    }

    pub(super) fn attach<S: 'static>(&self, button: El, enabled: bool) -> El {
        if !enabled {
            self.clear();
            return button;
        }
        let hover = Rc::clone(&self.ripple);
        let hover_press = Rc::clone(&self.pointer_press);
        let hover_press_source = self.presses.clone();
        let focus = Rc::clone(&self.ripple);
        let key_down = self.presses.clone();
        let key_up = self.presses.clone();
        let key_press = Rc::clone(&self.keyboard_press);
        let key_kind = Rc::clone(&self.keyboard_key);
        let release_press = Rc::clone(&self.keyboard_press);
        let release_key = Rc::clone(&self.keyboard_key);
        let key_center = Rc::clone(&self.keyboard_center);
        let focus_press = Rc::clone(&self.keyboard_press);
        let focus_key = Rc::clone(&self.keyboard_key);
        let focus_pointer = Rc::clone(&self.pointer_press);
        let cancel_press = self.presses.clone();
        let pointer_press = Rc::clone(&self.pointer_press);
        let pointer_source = self.presses.clone();
        let pointer_layout = Rc::clone(&self.layout_size);
        let pointer_release = Rc::clone(&self.pointer_press);
        let pointer_release_source = self.presses.clone();
        button
            // Rune exposes the primary down as a passive observer. Keep it separate from
            // Rune's activation and gesture arbitration; the release is paired below with
            // the normal button activation callback.
            .on_any_press(move |_: &mut S, pointer_button, point, tx| {
                if pointer_button != PointerButton::Primary
                    || point.x < 0.0
                    || point.y < 0.0
                    || point.x > point.w
                    || point.y > point.h
                {
                    return;
                }
                if let Some(id) = pointer_press.take() {
                    pointer_source.cancel(id);
                    tx.request_poll();
                }
                let layout = pointer_layout.get();
                let offset = [
                    ((point.w - layout[0]).max(0.0)) * 0.5,
                    ((point.h - layout[1]).max(0.0)) * 0.5,
                ];
                let position = [
                    (point.x - offset[0]).clamp(0.0, layout[0]),
                    (point.y - offset[1]).clamp(0.0, layout[1]),
                ];
                if let Some(id) = pointer_source.press(position) {
                    pointer_press.set(Some(id));
                    tx.request_poll();
                }
            })
            .chain_on_press_tx(move |_: &mut S, tx| {
                if let Some(id) = pointer_release.take() {
                    pointer_release_source.release(id);
                    tx.request_poll();
                }
            })
            .on_key_preview_handler(rune::el::KeyHandler::any(move |event, tx| {
                let key = match &event.key {
                    Key::Text(space) if space == " " && event.mods == rune::Mods::default() => {
                        KeyboardKey::Space
                    }
                    Key::Enter if event.mods == rune::Mods::default() => KeyboardKey::Enter,
                    _ => return false,
                };
                if tx.key_on_focused()
                    && !tx.key_repeat()
                    && (key_kind.get() != Some(key) || key_press.get().is_none())
                {
                    if let Some(id) = key_press.take() {
                        key_down.cancel(id);
                    }
                    if let Some(id) = key_down.press(key_center.get()) {
                        key_press.set(Some(id));
                        key_kind.set(Some(key));
                        tx.wake_after(std::time::Duration::ZERO);
                    }
                }
                false
            }))
            .on_key_up_handler(rune::el::KeyHandler::any(move |event, tx| {
                let key = match &event.key {
                    Key::Text(space) if space == " " => Some(KeyboardKey::Space),
                    Key::Enter => Some(KeyboardKey::Enter),
                    _ => None,
                };
                if key == release_key.get()
                    && let Some(id) = release_press.take()
                {
                    key_up.release(id);
                    release_key.take();
                    tx.wake_after(std::time::Duration::ZERO);
                }
                false
            }))
            .on_hover_change_any(move |entered, tx| {
                if !entered && let Some(id) = hover_press.take() {
                    hover_press_source.cancel(id);
                    tx.request_poll();
                }
                let event = if entered {
                    RippleInteraction::HoverEntered(1)
                } else {
                    RippleInteraction::HoverExited(1)
                };
                let _ = hover.handle_tx(event, tx);
            })
            .on_focus_change_any(move |focused, tx| {
                let event = if focused {
                    RippleInteraction::Focused(1)
                } else {
                    if let Some(id) = focus_pointer.take() {
                        cancel_press.cancel(id);
                        tx.request_poll();
                    }
                    if let Some(id) = focus_press.take() {
                        cancel_press.cancel(id);
                        tx.wake_after(std::time::Duration::ZERO);
                    }
                    focus_key.take();
                    RippleInteraction::Unfocused(1)
                };
                let _ = focus.handle_tx(event, tx);
            })
    }
}
