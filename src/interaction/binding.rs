// Copyright 2026 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Retained Material indication attachment and Rune input observation.

use std::cell::{Cell, Ref, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

use rune::{
    BoolHandler, Cx, El, Key, KeyHandler, Mods, PhysicalInput, PhysicalInputHandler,
    PhysicalKeyCode, Tx, TxHandler,
};

use super::{
    Indication, PressId, PressInteractionReceiver, PressInteractionSource, ResolvedRipple,
    RippleError, RippleInteraction, RippleLayout, RippleParameters, RippleState,
};
use crate::color::ContentColor;
use crate::theme::ThemeValues;

/// One retained indication per visual. Call [`Self::sync`] on each build, append
/// the returned live overlay after the content and call [`Self::poll`] in the app
/// poll hook. Pass `None` for the layout until it is measured. The subscription
/// buffers starts and terminals in the source's bounded queue until then.
///
/// Factory changes replace the visual and cancel held keys. Hover and focus
/// follow the mounted target, including when changing sources. Disabling the
/// indication or calling [`Self::detach`] on removal ends all input owned here.
#[derive(Default)]
pub struct IndicationBinding(RefCell<Option<Attachment>>);

struct Attachment {
    factory: Option<RippleParameters>,
    receiver: PressInteractionReceiver,
    input: Rc<Input>,
    ripple: RippleState,
    overlay_id: usize,
}

impl IndicationBinding {
    pub fn new() -> Self {
        Self::default()
    }

    // Subscribe before a retained control can receive its first host-supplied press.
    pub(crate) fn for_source(source: &PressInteractionSource) -> Self {
        Self(RefCell::new(Some(Attachment::new(
            source,
            None,
            RippleState::new(),
            None,
        ))))
    }

    /// Pass an explicit factory or `Indication::current(cx).unwrap_or(Indication::None)`.
    /// The local configuration can disable either. Updating paint on the same
    /// source and factory preserves in-flight ripples and state-layer motion.
    pub fn sync<S: 'static>(
        &self,
        cx: &Cx<S>,
        source: &PressInteractionSource,
        indication: Indication,
        layout: Option<RippleLayout>,
    ) -> Result<Option<El>, RippleError> {
        let Indication::Ripple(params) = indication else {
            self.detach();
            return Ok(None);
        };
        let Some(config) = params.resolve_in(
            cx,
            ContentColor::current(cx),
            &ThemeValues::current(cx).color_scheme,
        ) else {
            self.detach();
            return Ok(None);
        };
        self.sync_resolved(cx, source, Some(config), layout)?;
        self.overlay(None)
    }

    // Controls that also use input for geometry and elevation retain their input
    // observers even when the visual indication is disabled. Paint-only changes
    // (color, alpha and focus styling) keep the current visual and event cursor.
    pub(crate) fn sync_resolved<S: 'static>(
        &self,
        cx: &Cx<S>,
        source: &PressInteractionSource,
        config: Option<ResolvedRipple>,
        layout: Option<RippleLayout>,
    ) -> Result<bool, RippleError> {
        let factory = config.map(|c| RippleParameters {
            bounded: c.bounded,
            radius_dp: c.radius_dp,
            color: None,
            enable_press_indication: c.pressed_alpha.is_some(),
            enable_focus_indication: c.focus.is_some(),
            enable_hover_indication: c.hovered_alpha.is_some(),
            enable_drag_indication: c.dragged_alpha.is_some(),
        });
        let center = layout.as_ref().map(|layout| layout.size.map(|v| v * 0.5));
        let sync = |ripple: &RippleState| {
            layout.map_or(Ok(false), |layout| ripple.sync(cx, config, layout))
        };
        let mut slot = self.0.borrow_mut();
        let (attachment, changed) = if let Some(current) = slot.as_mut()
            && current.input.source.same_source(source)
            && (current.factory == factory
                || (current.factory.is_none() && current.input.center.get().is_none()))
        {
            let changed = sync(&current.ripple)?;
            current.factory = factory;
            (current, changed)
        } else {
            // Validate the replacement before cancelling keys or switching sources.
            let ripple = RippleState::new();
            let changed = sync(&ripple)?;
            let new = Attachment::new(source, factory, ripple, slot.as_ref());
            (slot.insert(new), changed)
        };
        attachment.input.center.set(center);
        Ok(changed)
    }

    pub(crate) fn ripple(&self) -> Option<Ref<'_, RippleState>> {
        Ref::filter_map(self.0.borrow(), |slot| slot.as_ref().map(|a| &a.ripple)).ok()
    }

    pub(crate) fn overlay(&self, border: Option<El>) -> Result<Option<El>, RippleError> {
        let slot = self.0.borrow();
        let Some(attachment) = slot
            .as_ref()
            .filter(|a| a.factory.is_some() && a.input.center.get().is_some())
        else {
            return Ok(border);
        };
        // Rune only fires on_mount for a new path. Remount just the overlay
        // to flush inherited state and buffered input even on an idle target.
        Ok(Some(
            attachment
                .ripple
                .overlay_with_border(border)?
                .key(format!("material-ripple-{}", attachment.overlay_id))
                .on_mount_handler(TxHandler::any(|tx| {
                    tx.live_only();
                    tx.request_poll();
                })),
        ))
    }

    /// Observes hover, focus, Space and Enter on the outer target. Existing Rune
    /// handlers are chained and Rune still owns activation. Physical releases
    /// arrive before logical key-up capture. If an earlier handler consumes the
    /// physical release, focus loss or a logical-only release, call
    /// [`Self::cancel_keyboard`]. Rune can dispatch a physical-only release
    /// without scheduling a frame while idle. The source updates immediately
    /// and the visual follows on the next poll.
    ///
    /// The gesture owner supplies pointer presses, release outside, drag starts
    /// and scroll handoff. Set `suppress_default_ring` for Material focus visuals.
    /// A private zero-size child preserves caller keys while identifying direct
    /// focus. If focus exists on mount, inspect the presented elements once to
    /// find the marker's parent, excluding focused inline links. Activation-key
    /// down checks Rune's direct-focus flag. No element inspection runs while
    /// idle or on animation-only polls.
    pub fn bind_input(&self, target: El, suppress_default_ring: bool) -> El {
        let slot = self.0.borrow();
        let Some(attachment) = slot.as_ref() else {
            return target;
        };
        let input = || Rc::downgrade(&attachment.input);
        let hover = input();
        let focus = input();
        let physical = input();
        let down = input();
        let up = input();
        let mounted = input();
        let marker = format!("material-indication-input-{}", attachment.overlay_id);
        let mount_marker = marker.clone();
        let target = target
            // A private, layout-neutral child identifies its parent without
            // taking the caller's key or using Rune's hidden path-bind API.
            .child(
                rune::el()
                    .key(marker)
                    .absolute(0.0, 0.0)
                    .size(0.0, 0.0)
                    .inert()
                    .a11y_hidden()
                    .on_mount_handler(TxHandler::any(move |tx| {
                        tx.live_only();
                        // Mounts receive Rune's current focus snapshot. Avoid
                        // requesting a tree read for every row on first display.
                        if tx.focused_path().is_none() {
                            if let Some(input) = mounted.upgrade() {
                                input.sync_focus(false, tx);
                            }
                            return;
                        }
                        let weak = mounted.clone();
                        let marker = mount_marker.clone();
                        tx.read_elements_erased(move |_, elements, tx| {
                            tx.live_only();
                            if let Some(input) = weak.upgrade()
                                && let Some(focused) = owns_focus(elements, &marker)
                            {
                                input.sync_focus(focused, tx);
                            }
                        });
                    })),
            )
            .chain_on_hover_change_handler(BoolHandler::any(move |inside, tx| {
                if let Some(input) = hover.upgrade() {
                    if inside && input.hover.get().is_none() {
                        input.hover.set(Some(input.source.hover_enter()));
                    } else if !inside && let Some(id) = input.hover.take() {
                        input.source.hover_exit(id);
                    }
                    tx.request_poll();
                }
            }))
            .chain_on_focus_change_handler(BoolHandler::any(move |focused, tx| {
                if let Some(input) = focus.upgrade() {
                    if focused && input.focus.get().is_none() {
                        input.focus.set(Some(input.source.focus()));
                    } else if !focused {
                        input.blur();
                    }
                    tx.request_poll();
                }
            }))
            .chain_on_physical_input_handler(PhysicalInputHandler::any(move |event, tx| {
                if let Some(input) = physical.upgrade() {
                    match event {
                        PhysicalInput::FocusLost => {
                            input.cancel_keys();
                            tx.request_poll();
                        }
                        PhysicalInput::Key {
                            key,
                            pressed: false,
                            ..
                        } => input.release_physical(*key, tx),
                        _ => {}
                    }
                }
                false
            }))
            .chain_on_key_preview_handler(KeyHandler::any(move |event, tx| {
                if tx.window_visible()
                    && tx.key_on_focused()
                    && !tx.text_focused()
                    && !tx.key_repeat()
                    && event.mods == Mods::default()
                    && (event.key == Key::Enter
                        || matches!(&event.key, Key::Text(text) if text == " "))
                    && let Some(input) = down.upgrade()
                {
                    // Both key phases bubble through ancestors and inline-link
                    // hosts. Check current focus, not transition-only state:
                    // reattaching an indication need not move Rune's focus.
                    input.sync_focus(true, tx);
                    input.key_event(&event.key, true, tx.physical_key(), tx);
                }
                false
            }))
            .chain_on_key_up_handler(KeyHandler::any(move |event, tx| {
                if let Some(input) = up.upgrade() {
                    input.key_event(&event.key, false, tx.physical_key(), tx);
                }
                false
            }));
        if suppress_default_ring {
            target.no_focus_ring()
        } else {
            target
        }
    }

    /// Publishes to the live overlay once measured. The overlay requests an initial poll on mount.
    /// Hidden windows release held keys and resume polling when Rune reports visibility.
    pub fn poll(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        if !tx.window_visible() {
            self.cancel_held_keys();
            return Ok(false);
        }
        let mut slot = self.0.borrow_mut();
        let Some(attachment) = slot.as_mut().filter(|a| a.input.center.get().is_some()) else {
            return Ok(false);
        };
        attachment
            .ripple
            .poll_press_source(&mut attachment.receiver, tx)
    }

    /// Use when an earlier handler prevents this binding from seeing a release or focus loss.
    pub fn cancel_keyboard(&self, tx: &mut Tx) {
        self.cancel_held_keys();
        tx.request_poll();
    }

    // A hidden button has no drawing clock and must not rearm poll.
    pub(crate) fn cancel_held_keys(&self) {
        if let Some(attachment) = self.0.borrow().as_ref() {
            attachment.input.cancel_keys();
        }
    }

    pub fn detach(&self) {
        self.0.borrow_mut().take();
    }
}

// ElementInfo publishes inline links as separate focused entries and clears
// their text host's focused flag. The marker's immediate parent therefore
// distinguishes direct control focus from descendant and inline-link focus,
// including duplicate keys and keys requiring Rune's canonical path encoding.
// Returns None when the marker is not yet presented so mount checks never
// falsely blur a focused control during deliver_mounts before step_motion.
fn owns_focus(elements: &[rune::ElementInfo], marker: &str) -> Option<bool> {
    let target = elements
        .iter()
        .find(|element| element.key.as_deref() == Some(marker) && !element.exiting)
        .and_then(|element| element.parent)
        .and_then(|parent| elements.get(parent))?;
    Some(
        target.focused
            && !target.inert
            && !target.disabled
            && !target.exiting
            && target.role != "textbox",
    )
}

impl Attachment {
    fn new(
        source: &PressInteractionSource,
        factory: Option<RippleParameters>,
        ripple: RippleState,
        previous: Option<&Self>,
    ) -> Self {
        static NEXT_OVERLAY: AtomicUsize = AtomicUsize::new(0);
        let (input, receiver) = if let Some(old) = previous
            && old.input.source.same_source(source)
        {
            // Rune reports path changes only. Keep the same observers and start
            // a fresh queue with just their live hover/focus, never old presses.
            let input = Rc::clone(&old.input);
            if old.factory.is_some() && factory.is_some() {
                input.cancel_keys();
            }
            let receiver = source.subscribe_with_input(input.hover.get(), input.focus.get());
            (input, receiver)
        } else {
            let receiver = source.subscribe();
            let input = Rc::new(Input {
                source: source.clone(),
                center: Cell::new(None),
                hover: Cell::new(None),
                focus: Cell::new(None),
                keys: RefCell::new(Vec::new()),
            });
            if let Some(old) = previous {
                input.enter_from(&old.input);
            }
            (input, receiver)
        };
        Self {
            factory,
            receiver,
            input,
            ripple,
            overlay_id: NEXT_OVERLAY.fetch_add(1, Ordering::Relaxed),
        }
    }
}

impl Drop for Attachment {
    fn drop(&mut self) {
        self.ripple.clear();
    }
}

// Weak callbacks survive a visual replacement but expire on detach or source change.
struct Input {
    source: PressInteractionSource,
    center: Cell<Option<[f32; 2]>>,
    hover: Cell<Option<u64>>,
    focus: Cell<Option<u64>>,
    keys: RefCell<Vec<KeyPress>>,
}

struct KeyPress {
    id: PressId,
    physical: Option<PhysicalKeyCode>,
    logical: ActivationKey,
}

#[derive(PartialEq, Eq)]
enum ActivationKey {
    Enter,
    Space,
}

impl Input {
    fn sync_focus(&self, focused: bool, tx: &mut Tx) {
        if focused && self.focus.get().is_none() {
            self.focus.set(Some(self.source.focus()));
            tx.request_poll();
        } else if !focused && self.focus.get().is_some() {
            self.blur();
            tx.request_poll();
        }
    }

    // IDs belong to the old source. Reissue only this target's starts on the
    // new source in their original order so the newest eligible layer wins.
    fn enter_from(&self, old: &Self) {
        for start in old.source.active_interactions() {
            match start {
                RippleInteraction::HoverEntered(id) if old.hover.get() == Some(id) => {
                    self.hover.set(Some(self.source.hover_enter()));
                }
                RippleInteraction::Focused(id) if old.focus.get() == Some(id) => {
                    self.focus.set(Some(self.source.focus()));
                }
                _ => {}
            }
        }
    }

    fn key_event(&self, key: &Key, down: bool, physical: Option<PhysicalKeyCode>, tx: &mut Tx) {
        let logical = match key {
            Key::Enter => ActivationKey::Enter,
            Key::Text(text) if text == " " => ActivationKey::Space,
            _ => return,
        };
        if !down {
            // A paired up still carries the physical code. Never fall back to
            // the other Enter after the physical observer released this one.
            self.release_key(tx, |held| match physical {
                Some(code) => held.physical == Some(code),
                None => held.logical == logical,
            });
            return;
        }
        let mut keys = self.keys.borrow_mut();
        keys.retain(|held| self.source.has_press(held.id));
        if let Some(held) = keys
            .iter_mut()
            .find(|held| match (held.physical, physical) {
                (Some(a), Some(b)) => a == b,
                _ => held.logical == logical,
            })
        {
            held.physical = held.physical.or(physical);
            held.logical = logical;
            return;
        }
        let id = match self.center.get() {
            Some(center) => self.source.press(center),
            None => Some(self.source.press_before_measurement()),
        };
        if let Some(id) = id {
            keys.push(KeyPress {
                id,
                physical,
                logical,
            });
            tx.request_poll();
        }
    }

    fn release_physical(&self, code: PhysicalKeyCode, tx: &mut Tx) {
        if self.release_key(tx, |held| held.physical == Some(code)) {
            return;
        }
        // A raw release can also follow a logical-only press from a host.
        let logical = match code {
            PhysicalKeyCode::Enter | PhysicalKeyCode::NumpadEnter => ActivationKey::Enter,
            PhysicalKeyCode::Space => ActivationKey::Space,
            _ => return,
        };
        self.release_key(tx, |held| {
            held.physical.is_none() && held.logical == logical
        });
    }

    fn release_key(&self, tx: &mut Tx, matches: impl Fn(&KeyPress) -> bool) -> bool {
        let mut keys = self.keys.borrow_mut();
        // Rune uses the most recent matching press for a logical-only up.
        let Some(index) = keys.iter().rposition(matches) else {
            return false;
        };
        self.source.release(keys.remove(index).id);
        tx.request_poll();
        true
    }

    fn cancel_keys(&self) {
        for held in self.keys.borrow_mut().drain(..) {
            self.source.cancel(held.id);
        }
    }

    fn blur(&self) {
        self.cancel_keys();
        if let Some(id) = self.focus.take() {
            self.source.unfocus(id);
        }
    }
}

impl Drop for Input {
    fn drop(&mut self) {
        self.blur();
        if let Some(id) = self.hover.take() {
            self.source.hover_exit(id);
        }
    }
}
