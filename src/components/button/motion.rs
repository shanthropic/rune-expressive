// Copyright 2021 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Shared shape and shadow motion for the expressive button family.

use rune::{Cx, Tx};

use super::super::{ButtonElevation, ButtonShapes};
use crate::elevation::AnimatedElevation;
use crate::interaction::{
    PressInteractionReceiver, PressInteractionSource, RippleError, StateLayer,
};
use crate::motion::MotionSpec;
use crate::shape::{AnimatedShape, Shape};

pub(super) struct ButtonMotion {
    pub(super) enabled: bool,
    pub(super) levels: ButtonElevation,
    pub(super) elevation_dp: f32,
    shapes: ButtonShapes,
    checked: Option<bool>,
    released_in: Option<u64>,
    shape: AnimatedShape,
    elevation: AnimatedElevation,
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
        checked: Option<bool>,
    ) -> Result<Self, RippleError> {
        // SplitButton and ToggleButton select a third endpoint from one retained
        // shape set. The adapter has already selected the resting endpoint, so
        // changing only the checked state must preserve the current trajectory.
        let reduced = cx.is_reduced_motion();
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
        })
    }

    pub(super) fn shape(&self) -> Shape {
        self.shape.shape()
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
    }

    pub(super) fn pointer_released(&mut self, tx: &mut Tx) {
        // Rune can poll several times between activation and the next commit.
        // Defer the resting target until that commit supplies the selection.
        // A memoized, unchanged button still needs the next frame's poll.
        if self.checked.is_some() && self.needs_retarget(false) {
            self.released_in = Some(rune::commit_generation());
            tx.wake_after(std::time::Duration::ZERO);
        }
    }

    pub(super) fn poll(
        &mut self,
        pressed: bool,
        size: [f32; 2],
        receiver: &mut PressInteractionReceiver,
        effects: MotionSpec,
        tx: &mut Tx,
        update_clip: impl FnOnce(&Shape) -> Result<(), RippleError>,
    ) -> Result<bool, RippleError> {
        let target = self.target(pressed);
        // Resolve and validate the new outline before committing the trajectory.
        let shape = self.shape.clone();
        if shape.target() != *target
            && (pressed || self.released_in != Some(rune::commit_generation()))
        {
            // Incompatible treatments can switch halfway through a transition.
            // Reject an unsupported endpoint before starting that trajectory.
            target
                .rune_element_corners(size)
                .map_err(RippleError::Shape)?;
            shape.animate_to_tx(target.clone(), effects, tx)?;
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
        Ok(changed || moved)
    }
}
