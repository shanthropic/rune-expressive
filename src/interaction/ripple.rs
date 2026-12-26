// Copyright 2026 The Android Open Source Project
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! Retained common Material3 ripple rendering for Rune.
//!
//! Ports `CommonRipple.kt`, `RippleAnimation.kt`, and `Ripple.kt` from
//! `material3-ripple` at AndroidX `eb1a68925b0b9759246783c594a7533e600dbc8c`
//! (Material3 1.6.0-alpha03). This is the common canvas implementation: Android
//! uses `RippleDrawable`, whose geometry, release timing, and rasterization differ.
//! Focus borders follow the reference default `BorderRenderer` path. Rune
//! flattens border curves and uses its own antialiasing and rounded-clip precision.
//!
//! Keep one [`RippleState`] per indication in application state. Retain one
//! [`PressInteractionReceiver`] created by [`PressInteractionSource::subscribe`] and
//! call [`RippleState::sync`] on every view build with the resolved configuration and
//! measured layout. Append [`RippleState::overlay`] after the content. From the app poll
//! hook, call [`RippleState::poll_press_source`] to forward the ordered events and
//! publish one live frame. Use [`RippleState::handle_tx`] for direct input.
//! Poll methods report live publication. Return `false` from
//! the app poll hook when no view rebuild is needed. Detaching must call [`RippleState::clear`].
//!
//! The overlay applies its own bounded opacity clip. It supports rectangles and
//! Rune-representable rounded rectangles. Focus rings can independently follow
//! fitted rounded or cut outlines. Unsupported clips and paths return typed errors.
//! [`RippleState::sample`] exposes circle samples for a
//! separate compositor using [`crate::shape::CompositorClip`]; painting an
//! arbitrary outline by itself does not clip this overlay.

use super::{
    PressId, PressInteraction, PressInteractionReceiver, ResolvedRipple, ResolvedRippleFocus,
    RippleTokens, StateLayer,
};
use crate::color::material_copy_alpha;
use crate::motion::{MotionError, MotionScheme};
use crate::shape::{ShapeConversionError, ShapeOutline};
use rune::{Color, Cx, Direction, El, LiveShape, Shape, Tx};
use std::{cell::RefCell, fmt, time::Duration};

mod draw;
use draw::{
    FocusMotion, PressRipple, ScalarTween, checked_circle, clip_corners, focus_border,
    focus_corners, target_radius, timestamp, validate,
};

/// Invalid input or unsupported rendering leaves retained and published state unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RippleError {
    InvalidSize,
    InvalidScale,
    InvalidRadius,
    InvalidAlpha,
    InvalidColor,
    InvalidPosition,
    InvalidFocusRing,
    InvalidTime,
    DuplicateInteraction,
    /// Configure a layout before requesting its overlay.
    MissingLayout,
    /// Rune cannot clip a live overlay to an arbitrary path.
    UnsupportedBoundedClip,
    /// This outline has no supported inset geometry.
    UnsupportedFocusRingShape,
    /// Decay or invalid native motion is not a finite focus-ring animation.
    UnsupportedFocusMotion,
    Shape(ShapeConversionError),
    Motion(MotionError),
    UnrepresentableSample,
}

impl fmt::Display for RippleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Shape(error) => error.fmt(f),
            Self::Motion(error) => error.fmt(f),
            other => f.write_str(match other {
                Self::InvalidSize => "ripple size must be finite and nonnegative",
                Self::InvalidScale => "ripple pixel scale must be finite and positive",
                Self::InvalidRadius => "ripple radius must be finite and nonnegative",
                Self::InvalidAlpha => "ripple opacity must be finite and between zero and one",
                Self::InvalidColor => "ripple colors must have finite channels",
                Self::InvalidPosition => "press position must be finite",
                Self::InvalidFocusRing => {
                    "focus-ring widths and insets must be finite and nonnegative"
                }
                Self::InvalidTime => "ripple time must be finite, nonnegative, and monotonic",
                Self::DuplicateInteraction => "an interaction with this identity is already active",
                Self::MissingLayout => "configure the ripple layout before building its overlay",
                Self::UnsupportedBoundedClip => "Rune has no live arbitrary-path ripple clip",
                Self::UnsupportedFocusRingShape => {
                    "this focus-ring outline cannot be inset by the native renderer"
                }
                Self::UnsupportedFocusMotion => {
                    "focus rings require a valid finite motion specification"
                }
                Self::UnrepresentableSample => {
                    "ripple geometry or motion is not finitely representable"
                }
                Self::Shape(_) | Self::Motion(_) => unreachable!(),
            }),
        }
    }
}

impl std::error::Error for RippleError {}

impl From<MotionError> for RippleError {
    fn from(error: MotionError) -> Self {
        Self::Motion(error)
    }
}

/// Measured local geometry in logical points (one Material dp per Rune point).
///
/// Outlines use physical TL/TR/BR/BL corners and must cover `[0, 0, width, height]`.
/// Resolve logical Material shapes for the current layout direction before supplying them.
/// The overlay fixes its own direction so Rune does not mirror these physical corners again.
#[derive(Clone, Debug, PartialEq)]
pub struct RippleLayout {
    pub size: [f32; 2],
    /// `None` uses the rectangular layout bounds. Ignored for unbounded ripples.
    pub bounded_clip: Option<ShapeOutline>,
    /// `None` uses the configured radius as rounded corners, or a rectangle when unspecified.
    /// This does not change the opacity-layer clip.
    pub focus_ring_shape: Option<ShapeOutline>,
}

impl RippleLayout {
    pub const fn new(size: [f32; 2]) -> Self {
        Self {
            size,
            bounded_clip: None,
            focus_ring_shape: None,
        }
    }
}

/// Ordered events for one indication. IDs pair a start with its corresponding end.
///
/// Hover, focus, and drag IDs are caller-assigned, with a separate namespace per
/// kind. A terminal event removes only its matching start; unrelated active
/// interactions remain in their original order. A press source subscription can
/// forward each event with `RippleInteraction::Press(event)`. Presses pair by
/// source and ID even when a terminal arrives via a different delivery path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RippleInteraction {
    Press(PressInteraction),
    HoverEntered(u64),
    HoverExited(u64),
    Focused(u64),
    Unfocused(u64),
    DragStarted(u64),
    DragStopped(u64),
    DragCancelled(u64),
}

impl RippleInteraction {
    fn mapped(self, [dx, dy]: [f32; 2]) -> Self {
        match self {
            Self::Press(PressInteraction::Pressed {
                id,
                position: [x, y],
            }) => Self::Press(PressInteraction::Pressed {
                id,
                position: [x - dx, y - dy],
            }),
            _ => self,
        }
    }
}

impl From<PressInteraction> for RippleInteraction {
    fn from(event: PressInteraction) -> Self {
        Self::Press(event)
    }
}

/// One sampled circle. Its color already includes Compose packed-alpha rounding.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RippleCircle {
    pub center: [f32; 2],
    pub radius: f32,
    pub color: Color,
}

/// Draw ripples in order, then the state layer, then the focus ring.
///
/// Samples are unmasked geometry; a custom compositor must apply the current
/// bounded clip to the circles. Focus interpolation changes stroke width and
/// inset, not alpha, and can exceed one with an underdamped spatial spring.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RippleFrame {
    pub ripples: Vec<RippleCircle>,
    pub state_layer: Option<RippleCircle>,
    pub focus_ring_interpolation: f32,
}

/// Retained animation state and two live drawing layers.
///
/// The common renderer finishes older ripples when a new press arrives, retaining
/// their exit animation. Release and cancellation both wait for the 225ms
/// expansion, then fade for 150ms; early release immediately shows full press
/// alpha. Each press retains its original geometry across later layout changes.
/// Color is read from the current configuration at every publication.
#[derive(Debug, Default)]
pub struct RippleState {
    state: RefCell<RippleRuntime>,
    opacity: LiveShape,
    focus: LiveShape,
}

impl RippleState {
    /// Initially disabled; [`Self::sync`] supplies policy and measured geometry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Call on each view build after any `Cx::reduced_motion` override.
    ///
    /// Reads the current motion scheme and device scale. Configuration and geometry
    /// changes are applied at the most recent event/poll timestamp, because `Cx`
    /// has no public animation clock. `None` removes all indication state.
    pub fn sync<S: 'static>(
        &self,
        cx: &Cx<S>,
        configuration: Option<ResolvedRipple>,
        layout: RippleLayout,
    ) -> Result<bool, RippleError> {
        self.configure(
            configuration,
            layout,
            cx.provided::<MotionScheme>()
                .map_or_else(MotionScheme::standard, |scheme| *scheme),
            cx.is_reduced_motion(),
            cx.env().scale,
        )
    }

    /// Explicit policy synchronization for hosts that do not use a `Cx`.
    ///
    /// Reduced motion lands all trajectories immediately. Turning it off permits
    /// future motion; it does not restart interrupted animations. Widths and insets
    /// of focus rings round up separately to device pixels, as `BorderRenderer` does.
    pub fn configure(
        &self,
        configuration: Option<ResolvedRipple>,
        layout: RippleLayout,
        motion: MotionScheme,
        reduced_motion: bool,
        pixel_scale: f32,
    ) -> Result<bool, RippleError> {
        validate(configuration, &layout, motion, pixel_scale)?;
        let mut next = self.state.borrow().clone();
        if configuration.is_none() {
            next.clear();
        }
        next.configuration = configuration;
        next.layout = Some(layout);
        next.motion = motion;
        next.scale = pixel_scale;
        next.reduced = reduced_motion;
        if let Some(config) = configuration {
            next.update_layers(config, next.now)?;
        }
        if reduced_motion {
            next.presses.retain(|press| press.finish.is_none());
            for press in &mut next.presses {
                press.landed = true;
            }
            next.layer = ScalarTween::rest(next.layer.target);
            next.focus_motion = FocusMotion::Rest(next.focus_motion.target());
        }
        let shapes = next.shapes(next.now)?;
        *self.state.borrow_mut() = next;
        Ok(self.publish(shapes))
    }

    /// An absolute, noninteractive overlay, appended as the component's last child.
    ///
    /// Rebuild it after `sync` changes size or clipping. It draws content-independent
    /// live geometry, clips only opacity layers, and keeps focus rings last. Keep
    /// this overlay outside a separately clipped content wrapper when the focus
    /// ring is intended to extend beyond that wrapper's shape.
    pub fn overlay(&self) -> Result<El, RippleError> {
        self.overlay_with_border(None)
    }

    // A Surface paints its outline above bounded state layers and below the
    // inset focus ring. Only the canvases use physical, left-to-right geometry.
    pub(super) fn overlay_with_border(&self, border: Option<El>) -> Result<El, RippleError> {
        let state = self.state.borrow();
        let layout = state.layout.as_ref().ok_or(RippleError::MissingLayout)?;
        let [width, height] = layout.size;
        let mut opacity = rune::canvas_live(&self.opacity)
            .absolute(0.0, 0.0)
            .dir(Direction::Ltr)
            .size(width, height);
        if state.configuration.is_some_and(|config| config.bounded) {
            opacity = opacity.clip_corners(clip_corners(layout)?);
        }
        let mut overlay = rune::el()
            .absolute(0.0, 0.0)
            .size(width, height)
            .a11y_hidden()
            .child(opacity);
        if let Some(border) = border {
            overlay = overlay.child(border);
        }
        Ok(overlay.child(
            rune::canvas_live(&self.focus)
                .absolute(0.0, 0.0)
                .dir(Direction::Ltr)
                .size(width, height),
        ))
    }

    /// Accepts one event at an absolute animation timestamp.
    ///
    /// Rejects duplicate active starts and non-finite positions before changing
    /// any state. Unknown terminal events are harmless. Disabled indications
    /// ignore valid events, matching removal of the reference indication node.
    /// Call `handle_tx` from Rune handlers so unfinished motion requests polling.
    pub fn handle(
        &self,
        event: impl Into<RippleInteraction>,
        now: Duration,
    ) -> Result<bool, RippleError> {
        let mut next = self.state.borrow().clone();
        next.check_time(now)?;
        next.handle(event.into(), now, Delivery::Direct)?;
        let shapes = next.shapes(now)?;
        next.advance(now);
        *self.state.borrow_mut() = next;
        Ok(self.publish(shapes))
    }

    /// Handler entry point using Rune's scaled `Tx::t` clock.
    pub fn handle_tx(
        &self,
        event: impl Into<RippleInteraction>,
        tx: &mut Tx,
    ) -> Result<bool, RippleError> {
        let changed = self.handle(event, timestamp(tx)?)?;
        if self.is_animating() {
            tx.wake_after(Duration::ZERO);
        }
        Ok(changed)
    }

    /// Applies queued interactions in order. After overflow only the newest
    /// press can sustain a ripple, even when several contacts remain down.
    /// Failed publication leaves the receiver cursor available for retry.
    pub fn poll_press_source(
        &self,
        receiver: &mut PressInteractionReceiver,
        tx: &mut Tx,
    ) -> Result<bool, RippleError> {
        self.poll_mapped_source(receiver, [0.0; 2], tx)
    }

    /// Subtracts the visual's origin in source coordinates from each new press.
    /// Terminals retain the original identity even if the visual moves. Expanded
    /// positions can lie outside the visual.
    pub fn poll_mapped_source(
        &self,
        receiver: &mut PressInteractionReceiver,
        offset: [f32; 2],
        tx: &mut Tx,
    ) -> Result<bool, RippleError> {
        if !receiver.has_pending() {
            return self.poll(tx);
        }
        let now = timestamp(tx)?;
        let mut next = self.state.borrow().clone();
        next.check_time(now)?;
        let (batch, cursor) = receiver.peek_ripple();
        if batch.dropped > 0 {
            next.reconcile(receiver, &batch.active, offset, now)?;
        }
        for event in batch.events {
            next.handle(event.mapped(offset), now, Delivery::Queued)?;
        }
        let shapes = next.shapes(now)?;
        next.advance(now);
        let animating = next.is_animating(now);
        *self.state.borrow_mut() = next;
        let changed = self.publish(shapes);
        receiver.commit(cursor);
        if animating {
            tx.wake_after(Duration::ZERO);
        }
        Ok(changed)
    }

    /// Publishes one frame and requests another only while a trajectory runs.
    ///
    /// A held ripple stops waking after expansion. Completed exits stop waking.
    /// Paused unfinished motion retains its wake because pinned Rune exposes no
    /// clock-resume subscription. Errors preserve the last frame and trajectory.
    /// The returned bool reports live publication, not a need to rebuild the view.
    pub fn poll(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        let now = timestamp(tx)?;
        let mut state = self.state.borrow_mut();
        state.check_time(now)?;
        // Check the last published frame so a long gap still draws the final
        // sample. Keep time current for configuration changes on the next build.
        if !state.is_animating(state.now) {
            state.now = now;
            return Ok(false);
        }
        let shapes = state.shapes(now)?;
        state.advance(now);
        if state.is_animating(now) {
            // shortcut: paused motion retains this wake; use a clock subscription when Rune exposes one.
            tx.wake_after(Duration::ZERO);
        }
        drop(state);
        Ok(self.publish(shapes))
    }

    /// Samples without publishing or mutating the retained trajectory.
    pub fn sample(&self, now: Duration) -> Result<RippleFrame, RippleError> {
        self.state.borrow().sample(now)
    }

    /// Whether the last accepted timestamp leaves any animation unfinished.
    pub fn is_animating(&self) -> bool {
        let state = self.state.borrow();
        state.is_animating(state.now)
    }

    /// Detaches interaction state and clears both published layers immediately.
    /// Retains policy and layout for a later attachment.
    pub fn clear(&self) {
        self.state.borrow_mut().clear();
        self.opacity.set(Shape::new());
        self.focus.set(Shape::new());
    }

    fn publish(&self, (opacity, focus): (Shape, Shape)) -> bool {
        let changed = self.opacity.set(opacity);
        self.focus.set(focus) || changed
    }
}

// A visual may receive hover and focus directly while its presses are queued.
// A receiver snapshot is authoritative only for starts from that queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Delivery {
    Direct,
    Queued,
}

#[derive(Clone, Debug)]
struct RippleRuntime {
    configuration: Option<ResolvedRipple>,
    layout: Option<RippleLayout>,
    motion: MotionScheme,
    scale: f32,
    reduced: bool,
    now: Duration,
    // A host can forward a press directly while its source queue lags behind.
    // Remember the newest forwarded start even after its fade has completed.
    last_direct_press: Option<PressId>,
    presses: Vec<PressRipple>,
    interactions: Vec<(RippleInteraction, Delivery)>,
    current: Option<(RippleInteraction, Delivery)>,
    layer: ScalarTween,
    focus_motion: FocusMotion,
}

impl Default for RippleRuntime {
    fn default() -> Self {
        Self {
            configuration: None,
            layout: None,
            motion: MotionScheme::standard(),
            scale: 1.0,
            reduced: false,
            now: Duration::ZERO,
            last_direct_press: None,
            presses: Vec::new(),
            interactions: Vec::new(),
            current: None,
            layer: ScalarTween::rest(0.0),
            focus_motion: FocusMotion::Rest(0.0),
        }
    }
}

impl RippleRuntime {
    fn reconcile(
        &mut self,
        receiver: &PressInteractionReceiver,
        active: &[RippleInteraction],
        offset: [f32; 2],
        now: Duration,
    ) -> Result<(), RippleError> {
        let Some(config) = self.configuration else {
            return Ok(());
        };
        for press in &mut self.presses {
            if press.finish.is_none() && receiver.finished_press(press.id) {
                press.finish = Some(now);
            }
        }
        self.interactions
            .retain(|(event, delivery)| *delivery == Delivery::Direct || active.contains(event));
        for &event in active {
            if let RippleInteraction::Press(_) = event {
                self.handle(event.mapped(offset), now, Delivery::Queued)?;
            } else if !self.interactions.contains(&(event, Delivery::Queued)) {
                self.interactions.push((event, Delivery::Queued));
            }
        }
        self.update_layers(config, now)
    }

    fn clear(&mut self) {
        self.last_direct_press = None;
        self.presses.clear();
        self.interactions.clear();
        self.current = None;
        self.layer = ScalarTween::rest(0.0);
        self.focus_motion = FocusMotion::Rest(0.0);
    }

    fn check_time(&self, now: Duration) -> Result<(), RippleError> {
        if now < self.now {
            Err(RippleError::InvalidTime)
        } else {
            Ok(())
        }
    }

    fn advance(&mut self, now: Duration) {
        self.now = now;
        self.presses.retain(|press| !press.done(now));
    }

    fn handle(
        &mut self,
        event: RippleInteraction,
        now: Duration,
        delivery: Delivery,
    ) -> Result<(), RippleError> {
        if let RippleInteraction::Press(press) = event {
            let (id, position) = match press {
                PressInteraction::Pressed { id, position }
                | PressInteraction::Released { id, position }
                | PressInteraction::Cancelled { id, position } => (id, position),
            };
            if !position.into_iter().all(f32::is_finite) {
                return Err(RippleError::InvalidPosition);
            }
            let Some(config) = self.configuration else {
                return Ok(());
            };
            match press {
                PressInteraction::Pressed { .. } => {
                    if delivery == Delivery::Queued
                        && self
                            .last_direct_press
                            .is_some_and(|latest| id.precedes_or_matches(latest))
                    {
                        return Ok(());
                    }
                    if self.presses.iter().any(|press| press.id == id) {
                        return Err(RippleError::DuplicateInteraction);
                    }
                    let size = self.layout.as_ref().ok_or(RippleError::MissingLayout)?.size;
                    let center = size.map(|value| value * 0.5);
                    let new_press = PressRipple {
                        id,
                        start: now,
                        finish: None,
                        landed: self.reduced,
                        origin: if config.bounded && !id.center_on_measure() {
                            position
                        } else {
                            center
                        },
                        center,
                        start_radius: RippleTokens::start_radius_dp(size[0], size[1]),
                        end_radius: target_radius(config, size)?,
                    };
                    for press in &mut self.presses {
                        press.finish.get_or_insert(now);
                    }
                    if delivery == Delivery::Direct {
                        self.last_direct_press = Some(id);
                    }
                    self.presses.push(new_press);
                }
                _ => {
                    if let Some(press) = self.presses.iter_mut().find(|press| press.id == id) {
                        press.finish.get_or_insert(now);
                    }
                }
            }
            return Ok(());
        }
        let Some(config) = self.configuration else {
            return Ok(());
        };
        if matches!(
            event,
            RippleInteraction::HoverEntered(_)
                | RippleInteraction::Focused(_)
                | RippleInteraction::DragStarted(_)
        ) {
            if self.interactions.contains(&(event, delivery)) {
                return Err(RippleError::DuplicateInteraction);
            }
            self.interactions.push((event, delivery));
        } else {
            self.interactions.retain(|(active, origin)| {
                *origin != delivery || active.identity() != event.identity()
            });
        }
        self.update_layers(config, now)
    }

    fn update_layers(&mut self, config: ResolvedRipple, now: Duration) -> Result<(), RippleError> {
        let selected = self
            .interactions
            .iter()
            .rev()
            .find_map(|start| start.0.layer().alpha(config).map(|alpha| (*start, alpha)));
        let current = selected.map(|(event, _)| event);
        if current != self.current {
            let duration = match current {
                Some((event, _)) => event.layer().incoming(),
                None => self
                    .current
                    .map_or(RippleTokens::STATE_LAYER_DURATION, |(event, _)| {
                        event.layer().outgoing()
                    }),
            };
            let target = selected.map_or(0.0, |(_, alpha)| alpha);
            self.layer =
                ScalarTween::new(self.layer.value(now)?, target, now, duration, self.reduced)?;
            self.current = current;
        }
        if matches!(config.focus, Some(ResolvedRippleFocus::InsetRing { .. })) {
            let focused = self
                .interactions
                .iter()
                .any(|(event, _)| matches!(event, RippleInteraction::Focused(_)));
            let target = if focused { 1.0 } else { 0.0 };
            if self.focus_motion.target() != target {
                let spec = if focused {
                    self.motion.fast_spatial
                } else {
                    self.motion.fast_effects
                };
                self.focus_motion = self
                    .focus_motion
                    .retarget(target, spec, now, self.reduced)?;
            }
        } else {
            self.focus_motion = FocusMotion::Rest(0.0);
        }
        Ok(())
    }

    fn sample(&self, now: Duration) -> Result<RippleFrame, RippleError> {
        let Some(config) = self.configuration else {
            return Ok(RippleFrame::default());
        };
        let size = self.layout.as_ref().ok_or(RippleError::MissingLayout)?.size;
        let mut frame = RippleFrame::default();
        if let Some(alpha) = config.pressed_alpha.filter(|alpha| *alpha > 0.0) {
            let color = material_copy_alpha(config.color, alpha);
            for press in &self.presses {
                if !press.done(now) {
                    frame.ripples.push(press.sample(now, color)?);
                }
            }
        }
        let alpha = self.layer.value(now)?;
        if alpha > 0.0 {
            frame.state_layer = Some(checked_circle(
                size.map(|value| value * 0.5),
                target_radius(config, size)?,
                material_copy_alpha(config.color, alpha),
            )?);
        }
        if matches!(config.focus, Some(ResolvedRippleFocus::InsetRing { .. })) {
            frame.focus_ring_interpolation = self.focus_motion.sample(now)?.0;
        }
        Ok(frame)
    }

    fn shapes(&self, now: Duration) -> Result<(Shape, Shape), RippleError> {
        let frame = self.sample(now)?;
        let mut opacity = Shape::new();
        for circle in frame.ripples.iter().chain(frame.state_layer.iter()) {
            let [x, y] = circle.center;
            let r = circle.radius;
            opacity = opacity.rounded_rect([x - r, y - r, r * 2.0, r * 2.0], r, circle.color);
        }
        let mut focus = Shape::new();
        if frame.focus_ring_interpolation > 0.0
            && let Some(config) = self.configuration
            && let Some(ResolvedRippleFocus::InsetRing {
                geometry,
                outer_stroke_color,
                inner_stroke_color,
            }) = config.focus
        {
            let layout = self.layout.as_ref().ok_or(RippleError::MissingLayout)?;
            let radii = focus_corners(layout, config)?;
            for (width, inset, color) in [
                (
                    geometry.inner_stroke_width_dp,
                    geometry.inner_stroke_inset_dp,
                    inner_stroke_color,
                ),
                (
                    geometry.outer_stroke_width_dp,
                    geometry.outer_stroke_inset_dp,
                    outer_stroke_color,
                ),
            ] {
                focus = focus_border(
                    focus,
                    layout.size,
                    radii,
                    width * frame.focus_ring_interpolation,
                    inset * frame.focus_ring_interpolation,
                    self.scale,
                    color,
                )?;
            }
        }
        Ok((opacity, focus))
    }

    fn is_animating(&self, now: Duration) -> bool {
        self.configuration.is_some()
            && (self.presses.iter().any(|press| press.running(now))
                || self.layer.running(now)
                || self.focus_motion.running(now))
    }
}

#[cfg(test)]
#[path = "ripple_tests.rs"]
mod tests;

impl StateLayer {
    fn alpha(self, config: ResolvedRipple) -> Option<f32> {
        match self {
            Self::Hovered => config.hovered_alpha,
            Self::Focused => match config.focus {
                Some(ResolvedRippleFocus::Opacity(alpha)) => Some(alpha),
                _ => None,
            },
            Self::Dragged => config.dragged_alpha,
            Self::Pressed => None,
        }
    }
    fn incoming(self) -> Duration {
        match self {
            Self::Hovered => RippleTokens::STATE_LAYER_DURATION,
            _ => RippleTokens::FOCUS_DRAG_IN_DURATION,
        }
    }
    fn outgoing(self) -> Duration {
        match self {
            Self::Dragged => RippleTokens::DRAG_OUT_DURATION,
            _ => RippleTokens::STATE_LAYER_DURATION,
        }
    }
}
