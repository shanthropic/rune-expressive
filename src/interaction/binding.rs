// Copyright 2026 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Retained Material indication attachment and Rune input observation.

use std::cell::{Cell, Ref, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};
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

const INPUT_MARKER: &str = "material-indication-input-";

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
    offset: [f32; 2],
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
        let size = layout.as_ref().map(|layout| layout.size);
        self.sync_mapped(cx, source, config, layout, size, [0.0; 2])
    }

    // Input can cover a larger target than the ripple. Keep events in target
    // coordinates until this visual consumes them, including keyboard presses.
    pub(crate) fn sync_mapped<S: 'static>(
        &self,
        cx: &Cx<S>,
        source: &PressInteractionSource,
        config: Option<ResolvedRipple>,
        layout: Option<RippleLayout>,
        target_size: Option<[f32; 2]>,
        offset: [f32; 2],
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
        let center = target_size.map(|size| size.map(|v| v * 0.5));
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
        attachment.offset = offset;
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
    /// focus. When focus exists, mounts share one pass over presented elements
    /// to find their markers' parents, excluding focused inline links. Activation-key
    /// down checks Rune's direct-focus flag. No element inspection runs while
    /// idle or on animation-only polls.
    pub fn bind_input(&self, target: El, suppress_default_ring: bool) -> El {
        self.bind_with_ownership(target, suppress_default_ring, false)
    }

    // Buttons also observe Rune's ownership and activation callbacks. Space
    // preview alone cannot tell an immediate activation from an armed hold
    // or a key Rune suppresses because a pointer already owns the gesture.
    pub(crate) fn bind_with_ownership(
        &self,
        target: El,
        suppress_default_ring: bool,
        observes_pressing: bool,
    ) -> El {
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
        let marker = attachment.overlay_id;
        let target = target
            // A private, layout-neutral child identifies its parent without
            // taking the caller's key or using Rune's hidden path-bind API.
            .child(
                rune::el()
                    .key(format!("{INPUT_MARKER}{marker}"))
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
                        sync_mounted_focus(tx, marker, mounted.clone());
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
                let Some(input) = down.upgrade() else {
                    return false;
                };
                if observes_pressing {
                    input.finish_unactivated();
                }
                if tx.window_visible()
                    && tx.key_on_focused()
                    && !tx.text_focused()
                    && !tx.key_repeat()
                    && event.mods == Mods::default()
                    && let Some(key) = ActivationKey::from_key(&event.key)
                {
                    // Both key phases bubble through ancestors and inline-link
                    // hosts. Check current focus, not transition-only state:
                    // reattaching an indication need not move Rune's focus.
                    input.sync_focus(true, tx);
                    if observes_pressing && key == ActivationKey::Space {
                        if matches!(input.space.get(), ButtonSpace::Idle) {
                            input.space.set(ButtonSpace::Preview);
                        }
                    } else {
                        input.key_down(key, tx);
                    }
                }
                false
            }))
            .chain_on_key_up_handler(KeyHandler::any(move |event, tx| {
                if let Some(input) = up.upgrade()
                    && let Some(key) = ActivationKey::from_key(&event.key)
                {
                    input.key_up(key, tx);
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
            .poll_mapped_source(&mut attachment.receiver, attachment.offset, tx)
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

    pub(crate) fn button_pressing(&self, pressing: bool, tx: &mut Tx) {
        let slot = self.0.borrow();
        let Some(attachment) = slot.as_ref() else {
            return;
        };
        let input = &attachment.input;
        match (pressing, input.space.get()) {
            (true, ButtonSpace::Preview) if tx.by_keys() && tx.window_visible() => {
                if let Some(id) = input.press_center() {
                    input.space.set(ButtonSpace::Armed(id));
                    tx.request_poll();
                }
            }
            (false, ButtonSpace::Armed(id) | ButtonSpace::Adopted(id)) => {
                input.space.set(ButtonSpace::Ended(id));
                tx.request_poll();
            }
            _ => {}
        }
    }

    // A primary down either adopts the already confirmed Space press or
    // disarms it. Both paths retain the original ID until Rune reports false;
    // neither needs a new press, even if the mouse also moves focus away.
    pub(crate) fn button_pointer_down(&self) {
        if let Some(attachment) = self.0.borrow().as_ref() {
            let input = &attachment.input;
            input.finish_unactivated();
            if let ButtonSpace::Armed(id) = input.space.get() {
                input.space.set(ButtonSpace::Adopted(id));
            }
        }
    }

    pub(crate) fn button_activated(&self, tx: &mut Tx) -> bool {
        let slot = self.0.borrow();
        let Some(attachment) = slot.as_ref() else {
            return false;
        };
        let input = &attachment.input;
        match input.space.get() {
            ButtonSpace::Preview if tx.by_keys() => {
                // Default Space-down buttons use ordinary key-up feedback.
                input.space.set(ButtonSpace::Idle);
                input.key_down(ActivationKey::Space, tx);
                false
            }
            ButtonSpace::Ended(id) if tx.by_keys() || tx.press_point().is_some() => {
                input.space.set(ButtonSpace::Idle);
                input.source.release(id)
            }
            _ => false,
        }
    }

    pub(crate) fn finish_button_input(&self) {
        if let Some(attachment) = self.0.borrow().as_ref() {
            attachment.input.finish_unactivated();
        }
    }

    pub(crate) fn cancel_adopted_space(&self) -> bool {
        if let Some(attachment) = self.0.borrow().as_ref()
            && let ButtonSpace::Adopted(id) = attachment.input.space.get()
        {
            attachment.input.space.set(ButtonSpace::Idle);
            return attachment.input.source.cancel(id);
        }
        false
    }

    pub fn detach(&self) {
        self.0.borrow_mut().take();
    }
}

// Rune merges the mount handlers' deferred reads. The read owns the batch;
// once it runs (or is discarded) the next mount starts a fresh one. Commit
// generations are thread-wide across windows. Never retain a presented tree.
fn sync_mounted_focus(tx: &mut Tx, marker: usize, input: Weak<Input>) {
    type Batch = RefCell<HashMap<usize, Weak<Input>>>;
    thread_local! {
        static PENDING: RefCell<(u64, Weak<Batch>)> = const { RefCell::new((0, Weak::new())) };
    }
    let generation = rune::commit_generation();
    PENDING.with_borrow_mut(|(last, pending)| {
        if *last == generation
            && let Some(batch) = pending.upgrade()
        {
            batch.borrow_mut().insert(marker, input);
            return;
        }
        let batch = Rc::new(RefCell::new(HashMap::from([(marker, input)])));
        *last = generation;
        *pending = Rc::downgrade(&batch);
        tx.read_elements_erased(move |_, elements, tx| {
            tx.live_only();
            let mut markers = batch.take();
            for element in elements {
                if !element.exiting
                    && let Some(key) = element.key.as_deref()
                    && let Some(id) = key.strip_prefix(INPUT_MARKER)
                    && let Ok(id) = id.parse::<usize>()
                    && let Some(input) = markers.remove(&id).and_then(|weak| weak.upgrade())
                    && let Some(target) = element.parent.and_then(|i| elements.get(i))
                {
                    // Inline links have their own focused entry. Only direct
                    // parent focus counts. An absent marker may simply be too
                    // new for this snapshot, so leave its focus untouched.
                    input.sync_focus(
                        target.focused
                            && !target.inert
                            && !target.disabled
                            && !target.exiting
                            && target.role != "textbox",
                        tx,
                    );
                }
                if markers.is_empty() {
                    break;
                }
            }
        });
    });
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
                space: Cell::default(),
            });
            if let Some(old) = previous {
                input.enter_from(&old.input);
            }
            (input, receiver)
        };
        Self {
            factory,
            receiver,
            offset: [0.0; 2],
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
    space: Cell<ButtonSpace>,
}

// The key-up observers release ordinary keys only. Once Rune arms Space,
// ownership survives a same-target pointer takeover without a second true.
#[derive(Clone, Copy, Default)]
enum ButtonSpace {
    #[default]
    Idle,
    Preview,
    Armed(PressId),
    Adopted(PressId),
    Ended(PressId),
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

impl ActivationKey {
    fn from_key(key: &Key) -> Option<Self> {
        match key {
            Key::Enter => Some(Self::Enter),
            Key::Text(text) if text == " " => Some(Self::Space),
            _ => None,
        }
    }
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

    fn key_down(&self, logical: ActivationKey, tx: &mut Tx) {
        let physical = tx.physical_key();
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
        if let Some(id) = self.press_center() {
            keys.push(KeyPress {
                id,
                physical,
                logical,
            });
            tx.request_poll();
        }
    }

    fn key_up(&self, logical: ActivationKey, tx: &mut Tx) {
        if logical == ActivationKey::Space && matches!(self.space.get(), ButtonSpace::Preview) {
            self.space.set(ButtonSpace::Idle);
        }
        // A paired up still carries the physical code. Never fall back to
        // the other Enter after the physical observer released this one.
        let physical = tx.physical_key();
        self.release_key(tx, |held| match physical {
            Some(code) => held.physical == Some(code),
            None => held.logical == logical,
        });
    }

    fn press_center(&self) -> Option<PressId> {
        match self.center.get() {
            Some(center) => self.source.press(center),
            None => Some(self.source.press_before_measurement()),
        }
    }

    fn finish_unactivated(&self) {
        match self.space.get() {
            ButtonSpace::Preview => self.space.set(ButtonSpace::Idle),
            ButtonSpace::Ended(id) => {
                self.space.set(ButtonSpace::Idle);
                self.source.cancel(id);
            }
            _ => {}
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
        self.finish_unactivated();
        if let ButtonSpace::Armed(id) = self.space.get() {
            self.space.set(ButtonSpace::Idle);
            self.source.cancel(id);
        }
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
        if let ButtonSpace::Adopted(id) = self.space.get() {
            self.source.cancel(id);
        }
        if let Some(id) = self.hover.take() {
            self.source.hover_exit(id);
        }
    }
}
