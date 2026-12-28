// Copyright 2022, 2026 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Retained selectable surface and AnimatedVisibility transitions from Chip.kt.

use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use rune::{Cx, El, PointerButton, Tx, el};

use super::{ChipShapes, FilterChipDefaults, SelectableChipElevation};
use crate::components::button::ButtonInteractions;
use crate::elevation::AnimatedElevation;
use crate::interaction::{
    IndicationBinding, PressInteractionReceiver, PressInteractionSource, ResolvedRipple,
    ResolvedRippleFocus, RippleError, RippleLayout,
};
use crate::motion::{MotionScheme, ScalarMotion};
use crate::shape::{AnimatedShape, Shape};
use crate::theme::TextStyleScope;

/// Retain one instance per chip. Clones share the same input and motion state.
#[derive(Clone)]
pub struct ChipState(Rc<Inner>);

struct Inner {
    target_key: String,
    visual_key: String,
    pointer: Cell<Pointer>,
    input: ButtonInteractions,
    under_border: OnceCell<Box<IndicationBinding>>,
    elevation: RefCell<PressInteractionReceiver>,
    label: TextStyleScope,
    motion: RefCell<Option<Motion>>,
    released_in: Cell<Option<u64>>,
    generation: Cell<u64>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pointer {
    Tracking,
    Ended,
    Cancelled,
}

impl Default for ChipState {
    fn default() -> Self {
        let input = ButtonInteractions::new();
        let source = input.press_source();
        Self(Rc::new(Inner {
            target_key: format!("material-chip-target-{}", source.source_id()),
            visual_key: format!("material-chip-{}", source.source_id()),
            pointer: Cell::new(Pointer::Cancelled),
            elevation: RefCell::new(source.subscribe()),
            input,
            under_border: OnceCell::new(),
            label: TextStyleScope::new(),
            motion: RefCell::default(),
            released_in: Cell::default(),
            generation: Cell::default(),
        }))
    }
}

impl ChipState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Observe interactions or supply paired drag starts and terminals from a
    /// drag owner. Request a poll after emitting events. Chips never claim a drag.
    pub fn press_source(&self) -> &PressInteractionSource {
        self.input().press_source()
    }

    /// Call if the host intercepts a key release before Rune sees it.
    pub fn cancel_keyboard(&self, tx: &mut Tx) {
        self.input().cancel_keyboard(tx);
    }

    /// Advance feedback on Rune's scaled clock. Return the rebuild flag to Rune;
    /// a ripple can redraw without rebuilding the chip.
    pub fn poll(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        let mut motion = self.0.motion.borrow_mut();
        let Some(motion) = motion.as_mut() else {
            return Ok(false);
        };
        self.input().poll(tx)?;
        if let Some(binding) = self.0.under_border.get() {
            binding.poll(tx)?;
        }
        if !tx.window_visible() || self.0.released_in.get() == Some(rune::commit_generation()) {
            return Ok(false);
        }
        motion.poll(
            self.press_source().is_pressed(),
            &mut self.0.elevation.borrow_mut(),
            tx,
        )
    }

    /// Poll every mounted chip, including those after the first changed one.
    pub fn poll_all(chips: &[Self], tx: &mut Tx) -> Result<bool, RippleError> {
        let mut rebuild = false;
        for chip in chips {
            rebuild |= chip.poll(tx)?;
        }
        Ok(rebuild)
    }

    /// End input and discard retained motion and outgoing artwork on removal.
    pub fn clear(&self) {
        self.detach();
        self.0.elevation.borrow_mut().poll_interactions();
        self.0.motion.take();
        self.0.released_in.set(None);
    }

    pub(super) fn detach(&self) {
        self.0.pointer.set(Pointer::Cancelled);
        self.input().clear_with_source();
        if let Some(binding) = self.0.under_border.get() {
            binding.detach();
        }
    }

    pub(super) fn target_key(&self) -> &str {
        &self.0.target_key
    }

    pub(super) fn visual_key(&self) -> &str {
        &self.0.visual_key
    }

    pub(super) fn size<S: 'static>(&self, cx: &Cx<S>) -> [f32; 2] {
        cx.layout_size(self.visual_key())
            .filter(|size| size.iter().all(|v| v.is_finite() && *v > 0.0))
            .unwrap_or([FilterChipDefaults::HEIGHT_DP; 2])
    }

    fn input(&self) -> &ButtonInteractions {
        &self.0.input
    }

    pub(super) fn label_scope(&self) -> &TextStyleScope {
        &self.0.label
    }

    /// Selectable Surface paints the border between opacity layers and an inset
    /// ring. Only the inset-ring policy needs a second indication subscription.
    pub(super) fn bind_visual<S: 'static>(
        &self,
        cx: &Cx<S>,
        visual: El,
        border: Option<El>,
        config: Option<ResolvedRipple>,
        layout: RippleLayout,
    ) -> Result<El, RippleError> {
        let visual = if let Some(config) =
            config.filter(|c| matches!(c.focus, Some(ResolvedRippleFocus::InsetRing { .. })))
        {
            let layers = self
                .0
                .under_border
                .get_or_init(|| Box::new(IndicationBinding::new()));
            layers.sync_resolved(
                cx,
                self.press_source(),
                Some(ResolvedRipple {
                    focus: None,
                    ..config
                }),
                Some(layout.clone()),
            )?;
            self.input().sync(
                cx,
                Some(ResolvedRipple {
                    hovered_alpha: None,
                    pressed_alpha: None,
                    dragged_alpha: None,
                    ..config
                }),
                layout,
            )?;
            visual
                .children(layers.overlay(border)?)
                .child(self.input().overlay()?)
        } else {
            self.input().sync(cx, config, layout)?;
            if let Some(binding) = self.0.under_border.get() {
                binding.detach();
            }
            visual.child(self.input().overlay()?).children(border)
        };
        // ButtonInteractions owns the target's on_any_press. Use the visual's
        // passive window observer only to distinguish a new down from re-entry.
        let down = Rc::downgrade(&self.0);
        Ok(visual.on_any_press(move |_: &mut S, button, _, tx| {
            tx.live_only();
            if button == PointerButton::Primary
                && let Some(inner) = down.upgrade()
            {
                inner.pointer.set(Pointer::Tracking);
            }
        }))
    }

    pub(super) fn bind_input<S: 'static>(
        &self,
        target: El,
        on_click: impl Fn(&mut S) + 'static,
    ) -> El {
        let bounds = Rc::downgrade(&self.0);
        let target = target
            .pressing_tracks_bounds()
            .on_pressing_change_any(move |inside, tx| {
                tx.live_only();
                let Some(inner) = bounds.upgrade().filter(|_| !tx.by_keys()) else {
                    return;
                };
                // Rune reports false for both exit and release. A subsequent true
                // without a down confirms re-entry, even within one input batch.
                match (inner.pointer.get(), inside) {
                    (Pointer::Tracking, false) => inner.pointer.set(Pointer::Ended),
                    (Pointer::Ended, true) => {
                        inner.pointer.set(Pointer::Cancelled);
                        // Finish the unactivated exit before Rune can replay the press.
                        inner.input.poll_button_input(tx);
                    }
                    _ => {}
                }
            });
        let weak = Rc::downgrade(&self.0);
        // Publish the release (including delayed quick taps) before caller code
        // can clear the chip or remove it from the model.
        self.input()
            .attach::<S>(target, true)
            .chain_on_press(move |s: &mut S, tx: &mut Tx| {
                let Some(inner) = weak.upgrade() else { return };
                if tx.press_point().is_some() && inner.pointer.get() == Pointer::Cancelled {
                    return;
                }
                // A release poll can precede the selection commit. Avoid starting
                // towards the old resting shape before receiving the new one.
                inner.released_in.set(Some(rune::commit_generation()));
                tx.wake_after(Duration::ZERO);
                on_click(s);
            })
    }

    pub(super) fn prepare<S: 'static>(
        &self,
        cx: &Cx<S>,
        style: Style,
        content: [Option<(El, f32)>; 2],
    ) -> Result<Motion, RippleError> {
        let previous = self.0.motion.borrow();
        let old = previous.as_ref().filter(|_| !cx.is_reduced_motion());
        let source = self.press_source();
        let target = style.target(source.is_pressed());
        target
            .rune_element_corners(style.size)
            .map_err(RippleError::Shape)?;
        style.scheme.fast_spatial.validate()?;
        style.scheme.default_effects.validate()?;
        // Only shape motion is keyed by the entire set of endpoints. A change
        // between two populated leading slots replaces the artwork directly.
        let shape = old
            .filter(|m| m.style.shapes == style.shapes && style.can_morph())
            .map_or_else(|| AnimatedShape::new(target.clone()), |m| m.shape.clone());
        shape.sync(cx);
        let levels = style.levels;
        if [
            levels.resting,
            levels.pressed,
            levels.focused,
            levels.hovered,
            levels.dragged,
            levels.disabled,
        ]
        .into_iter()
        .any(|v| v < 0.0 || !(v * 4.0 * style.scale.max(1.0)).is_finite())
        {
            return Err(RippleError::InvalidSize);
        }
        let (elevation, shadow) = if let Some(m) =
            old.filter(|m| m.style.enabled == style.enabled && m.style.levels == levels)
        {
            (m.elevation.clone(), m.shadow)
        } else {
            let latest = source
                .active_interactions()
                .last()
                .map(|event| event.layer());
            let dp = levels.resolve(style.enabled, latest);
            (AnimatedElevation::new(dp)?, dp)
        };
        elevation.sync(cx);
        let [leading, trailing] = content;
        let slots = [
            Slot::sync(old.map(|m| &m.slots[0]), leading),
            Slot::sync(old.map(|m| &m.slots[1]), trailing),
        ];
        Ok(Motion {
            style,
            shape,
            elevation,
            shadow,
            slots,
        })
    }

    pub(super) fn commit(&self, motion: Motion, target: El) -> El {
        self.0.motion.replace(Some(motion));
        self.0.released_in.set(None);
        let generation = self.0.generation.get().wrapping_add(1);
        self.0.generation.set(generation);
        let state = self.clone();
        target.on_unmount_any(move |tx| {
            tx.live_only();
            // A move may already have attached this state at its new path.
            if state.0.generation.get() == generation {
                state.clear();
            }
        })
    }
}

pub(super) struct Style {
    pub enabled: bool,
    pub selected: bool,
    pub shapes: ChipShapes,
    pub levels: SelectableChipElevation,
    pub size: [f32; 2],
    pub scale: f32,
    pub scheme: MotionScheme,
}

impl Style {
    fn target(&self, pressed: bool) -> &Shape {
        self.shapes.resolve(self.selected, self.enabled && pressed)
    }

    fn can_morph(&self) -> bool {
        [
            &self.shapes.shape,
            &self.shapes.selected_shape,
            &self.shapes.pressed_shape,
        ]
        .into_iter()
        .all(|s| matches!(s, Shape::CornerBased(_)))
    }
}

pub(super) struct Motion {
    style: Style,
    shape: AnimatedShape,
    elevation: AnimatedElevation,
    pub shadow: f32,
    slots: [Slot; 2],
}

impl Motion {
    pub(super) fn shape(&self) -> Shape {
        self.shape.shape()
    }

    pub(super) fn leading_width(&self) -> f32 {
        self.slots[0].reveal.width
    }

    pub(super) fn slot(&self, leading: bool) -> El {
        let slot = &self.slots[usize::from(!leading)];
        let Some(content) = &slot.content else {
            return el().size(0.0, 0.0);
        };
        let wrapper = el()
            .size(slot.reveal.width, slot.side)
            .clip_x()
            .layer_opacity(slot.reveal.alpha);
        let wrapper = if leading {
            wrapper.justify_start()
        } else {
            wrapper.justify_end()
        };
        wrapper.child(
            el().size(slot.side, slot.side)
                .center()
                .child(content.clone()),
        )
    }

    pub(super) fn needs_retarget(&self, pressed: bool) -> bool {
        self.shape.target() != *self.style.target(pressed)
            || self
                .slots
                .iter()
                .any(|s| s.reveal.opacity.target() != f32::from(s.visible))
    }

    fn poll(
        &mut self,
        pressed: bool,
        receiver: &mut PressInteractionReceiver,
        tx: &mut Tx,
    ) -> Result<bool, RippleError> {
        let now = Duration::try_from_secs_f64(tx.t()).map_err(|_| RippleError::InvalidTime)?;
        // Stage both slots and the clip before publishing a new geometry sample.
        let leading = self.slots[0].sample(&self.style, now)?;
        let trailing = self.slots[1].sample(&self.style, now)?;
        let mut shape = self.shape.clone();
        let target = self.style.target(pressed);
        if shape.target() != *target {
            target
                .rune_element_corners(self.style.size)
                .map_err(RippleError::Shape)?;
            if self.style.can_morph() {
                shape.animate_to_tx(target.clone(), self.style.scheme.fast_spatial, tx)?;
            } else {
                shape = AnimatedShape::new(target.clone());
            }
        }
        shape.poll(tx)?;
        let mut changed = self.shape.shape() != shape.shape();
        if changed {
            shape
                .shape()
                .rune_element_corners(self.style.size)
                .map_err(RippleError::Shape)?;
        }
        let levels = self.style.levels;
        let shadow = self
            .elevation
            .poll_interactions(
                receiver,
                levels.resting,
                (!self.style.enabled).then_some(levels.disabled),
                |layer| Some(levels.resolve(true, Some(layer))),
                tx,
            )?
            .value;
        self.shape = shape;
        changed |= self.shadow != shadow;
        self.shadow = shadow;
        for (slot, next) in self.slots.iter_mut().zip([leading, trailing]) {
            changed |= slot.reveal.width != next.width || slot.reveal.alpha != next.alpha;
            slot.reveal = next;
            if next.extent.running(now) || next.opacity.running(now) {
                tx.wake_after(Duration::ZERO);
            } else if !slot.visible && slot.content.take().is_some() {
                changed = true;
            }
        }
        Ok(changed)
    }
}

struct Slot {
    content: Option<El>,
    side: f32,
    visible: bool,
    reveal: Reveal,
}

#[derive(Clone, Copy)]
struct Reveal {
    width: f32,
    alpha: f32,
    extent: ScalarMotion,
    opacity: ScalarMotion,
}

impl Slot {
    fn sync(old: Option<&Self>, content: Option<(El, f32)>) -> Self {
        let visible = content.is_some();
        let (content, side) = match content {
            Some((el, side)) => (Some(el), side),
            None => old.map_or((None, 0.0), |s| (s.content.clone(), s.side)),
        };
        let reveal = if let Some(old) = old.filter(|s| !s.visible || !visible || s.side == side) {
            old.reveal
        } else {
            let alpha = f32::from(visible);
            Reveal {
                width: side,
                alpha,
                extent: ScalarMotion::Rest(side),
                opacity: ScalarMotion::Rest(alpha),
            }
        };
        Self {
            content,
            side,
            visible,
            reveal,
        }
    }

    fn sample(&self, style: &Style, now: Duration) -> Result<Reveal, RippleError> {
        let visible = f32::from(self.visible);
        let mut next = self.reveal;
        // AnimatedVisibility uses IntSize. Round only the displayed width and
        // leave its velocity intact for a reversal before the exit completes.
        next.extent = next.extent.retarget_with_threshold(
            visible * self.side,
            style.scheme.fast_spatial,
            now,
            false,
            style.scale.recip(),
        )?;
        next.opacity = next
            .opacity
            .retarget(visible, style.scheme.default_effects, now, false)?;
        if next.extent.running(now) {
            let px = (next.extent.sample(now)?.0 * style.scale).round();
            next.width = px.max(0.0) / style.scale;
            if !px.is_finite() || !next.width.is_finite() {
                return Err(RippleError::UnrepresentableSample);
            }
        } else {
            next.width = next.extent.target();
            next.extent = ScalarMotion::Rest(next.width);
        }
        next.alpha = next.opacity.sample(now)?.0.clamp(0.0, 1.0);
        if !next.opacity.running(now) {
            next.opacity = ScalarMotion::Rest(next.alpha);
        }
        Ok(next)
    }
}
