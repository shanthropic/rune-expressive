// Copyright 2021 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Shared shape, shadow and outline motion for the expressive button family.

use std::time::Duration;

use rune::{Color, Cx, Live, Tx};

use super::super::{ButtonElevation, ButtonShapes};
use super::ButtonLayout;
use crate::elevation::AnimatedElevation;
use crate::interaction::{
    PressInteractionReceiver, PressInteractionSource, RippleError, StateLayer,
};
use crate::motion::{ColorLane, ScalarMotion};
use crate::shape::{AnimatedShape, Shape};
use crate::theme::surface_border;

pub(super) struct Selection {
    pub(super) checked: bool,
    pub(super) outline: Option<(f32, Color)>,
}

pub(super) struct ButtonMotion {
    pub(super) enabled: bool,
    pub(super) levels: ButtonElevation,
    pub(super) elevation_dp: f32,
    shapes: ButtonShapes,
    checked: Option<bool>,
    released_in: Option<u64>,
    shape: AnimatedShape,
    elevation: AnimatedElevation,
    outline: Option<ToggleOutline>,
}

// Button.kt selects the latest hover, focus or press. Drag only affects indication.
fn elevation_for(levels: ButtonElevation, layer: StateLayer) -> Option<f32> {
    match layer {
        StateLayer::Hovered => Some(levels.hovered),
        StateLayer::Focused => Some(levels.focused),
        StateLayer::Pressed => Some(levels.pressed),
        StateLayer::Dragged => None,
    }
}

impl ButtonMotion {
    pub(super) fn sync<S>(
        previous: Option<&Self>,
        cx: &Cx<S>,
        source: &PressInteractionSource,
        shapes: &ButtonShapes,
        levels: ButtonElevation,
        enabled: bool,
        selection: Option<Selection>,
    ) -> Result<Self, RippleError> {
        // SplitButton and ToggleButton select a third endpoint from one retained
        // shape set. The adapter has already selected the resting endpoint, so
        // changing only the checked state must preserve the current trajectory.
        let reduced = cx.is_reduced_motion();
        let checked = selection.as_ref().map(|s| s.checked);
        let outline = selection.and_then(|s| s.outline).map(|target| {
            let retained = previous
                .filter(|_| !reduced)
                .and_then(|old| old.outline.as_ref());
            ToggleOutline::sync(retained, target)
        });
        let shape = if let Some(old) = previous.filter(|old| {
            let toggled = old.checked.zip(checked).is_some_and(|(a, b)| a != b);
            !reduced
                && old.shapes.pressed_shape == shapes.pressed_shape
                && (old.shapes.shape == shapes.shape || toggled)
        }) {
            old.shape.clone()
        } else {
            AnimatedShape::new(if enabled && source.is_pressed() {
                shapes.pressed_shape.clone()
            } else {
                shapes.shape.clone()
            })
        };
        shape.sync(cx);
        let (elevation, elevation_dp) = if let Some(old) =
            previous.filter(|old| old.enabled == enabled && old.levels == levels && !reduced)
        {
            (old.elevation.clone(), old.elevation_dp)
        } else {
            let dp = if enabled {
                source
                    .active_interactions()
                    .into_iter()
                    .rev()
                    .find_map(|start| elevation_for(levels, start.layer()))
                    .unwrap_or(levels.resting)
            } else {
                levels.disabled
            };
            (AnimatedElevation::new(dp)?, dp)
        };
        elevation.sync(cx);
        Ok(Self {
            enabled,
            levels,
            elevation_dp,
            shapes: shapes.clone(),
            checked,
            released_in: None,
            shape,
            elevation,
            outline,
        })
    }

    pub(super) fn shape(&self) -> Shape {
        self.shape.shape()
    }

    pub(super) fn resolve_outline(&mut self, layout: &ButtonLayout) -> Result<(), RippleError> {
        if let Some(outline) = &mut self.outline {
            let color = outline.target.1;
            if ![color.r, color.g, color.b, color.a]
                .into_iter()
                .all(f32::is_finite)
            {
                return Err(RippleError::InvalidColor);
            }
            outline.resolve_width(layout)?;
        }
        Ok(())
    }

    pub(super) fn outline(&self) -> Option<(f32, Live<Color>)> {
        let outline = self.outline.as_ref()?;
        Some((outline.width_dp, outline.ink.clone()))
    }

    fn target(&self, pressed: bool) -> &Shape {
        if self.enabled && pressed {
            &self.shapes.pressed_shape
        } else {
            &self.shapes.shape
        }
    }

    pub(super) fn needs_retarget(&self, pressed: bool) -> bool {
        self.shape.target() != *self.target(pressed)
            || self
                .outline
                .as_ref()
                .is_some_and(ToggleOutline::needs_retarget)
    }

    pub(super) fn released(&mut self, tx: &mut Tx) {
        // Rune can poll several times between activation and the next commit.
        // Defer the resting target until that commit supplies the selection.
        // A memoized, unchanged button still needs the next frame's poll.
        if self.checked.is_some() && self.shape.target() != *self.target(false) {
            self.released_in = Some(rune::commit_generation());
            tx.wake_after(Duration::ZERO);
        }
    }

    pub(super) fn poll(
        &mut self,
        pressed: bool,
        layout: &ButtonLayout,
        receiver: &mut PressInteractionReceiver,
        tx: &mut Tx,
        update_clip: impl FnOnce(&Shape) -> Result<(), RippleError>,
    ) -> Result<bool, RippleError> {
        let mut outline = self
            .outline
            .as_ref()
            .filter(|o| o.needs_retarget() || o.needs_frame())
            .cloned();
        if let Some(next) = &mut outline {
            next.advance(layout, tx)?;
        }
        let target = self.target(pressed);
        // Resolve and validate the new outline before committing the trajectory.
        let shape = self.shape.clone();
        if shape.target() != *target
            && (pressed || self.released_in != Some(rune::commit_generation()))
        {
            // Incompatible treatments can switch halfway through a transition.
            // Reject an unsupported endpoint before starting that trajectory.
            target
                .rune_element_corners(layout.size)
                .map_err(RippleError::Shape)?;
            shape.animate_to_tx(target.clone(), layout.scheme.get(layout.shape_role), tx)?;
        }
        let changed = shape.poll(tx)?;
        if changed {
            update_clip(&shape.shape())?;
        }
        self.shape = shape;
        let levels = self.levels;
        let sample = self.elevation.poll_interactions(
            receiver,
            levels.resting,
            (!self.enabled).then_some(levels.disabled),
            |layer| elevation_for(levels, layer),
            tx,
        )?;
        let moved = sample.value != self.elevation_dp;
        self.elevation_dp = sample.value;
        let mut rebuild = changed || moved;
        if let (Some(current), Some(next)) = (&mut self.outline, outline) {
            rebuild |= current.width_dp != next.width_dp;
            if current.sample.1 != next.sample.1 {
                next.ink.snap(next.sample.1);
            }
            if next.needs_frame() {
                tx.wake_after(Duration::ZERO);
            }
            *current = next;
        }
        Ok(rebuild)
    }
}

// ToggleButton.kt animates the two stroke properties independently. Keep the
// color running through width undershoot so a reversal retains both velocities.
#[derive(Clone)]
struct ToggleOutline {
    target: (f32, Color),
    sample: (f32, Color),
    width: ScalarMotion,
    color: ColorLane,
    width_dp: f32,
    ink: Live<Color>,
    last_frame: Duration,
}

impl ToggleOutline {
    fn sync(previous: Option<&Self>, target: (f32, Color)) -> Self {
        if let Some(old) = previous {
            return Self {
                target,
                ..old.clone()
            };
        }
        Self {
            target,
            sample: target,
            width: ScalarMotion::Rest(target.0),
            color: ColorLane::rest(target.1),
            width_dp: target.0,
            ink: Live::new(target.1),
            last_frame: Duration::ZERO,
        }
    }

    fn resolve_width(&mut self, layout: &ButtonLayout) -> Result<(), RippleError> {
        // A zero width passed to surface_border would draw a hairline.
        let stroke = (self.sample.0 > 0.0).then_some(self.sample);
        self.width_dp = surface_border(stroke, layout.size, layout.scale)
            .map_err(|_| RippleError::InvalidSize)?
            .map_or(0.0, |(width, _)| width);
        Ok(())
    }

    fn needs_retarget(&self) -> bool {
        (self.width.target(), self.color.target()) != self.target
    }

    fn needs_frame(&self) -> bool {
        !matches!(self.width, ScalarMotion::Rest(_)) || self.color.needs_frame()
    }

    fn advance(&mut self, layout: &ButtonLayout, tx: &Tx) -> Result<(), RippleError> {
        let now = Duration::try_from_secs_f64(tx.t()).map_err(|_| RippleError::InvalidTime)?;
        if self.width.target() != self.target.0 {
            let start = if matches!(self.width, ScalarMotion::Rest(_)) {
                now
            } else {
                self.last_frame
            };
            self.width =
                self.width
                    .retarget(self.target.0, layout.scheme.fast_spatial, start, false)?;
        }
        let width = self.width.sample(now)?.0;
        let color = self.color.advance_as_state(
            self.target.1,
            layout.scheme.default_effects,
            now,
            self.last_frame,
        )?;
        if !self.width.running(now) {
            self.width = ScalarMotion::Rest(self.target.0);
        }
        self.sample = (width, color);
        self.last_frame = now;
        self.resolve_width(layout)
    }
}
