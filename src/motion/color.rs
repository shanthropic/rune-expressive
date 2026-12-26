// Copyright 2022 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Retargetable Material color motion in alpha/Oklab space.

use std::{rc::Rc, time::Duration};

use rune::Color;

use super::{AnimatedValue, MaterialValue, MotionError, MotionSpec, ScalarMotion, ValueSample};

/// Clones share an immutable trajectory. Advance a clone when staging a frame
/// and commit it only after every pending sample passes validation.
#[derive(Clone)]
pub(crate) struct ColorLane {
    target: Color,
    motion: Option<Rc<ColorMotion>>,
}

enum ColorMotion {
    // Spring lanes settle together on the longest duration. Native curve
    // overrides use the same alpha/Oklab space and Rune's completion rules.
    Spring(AnimatedValue<Color, 4>),
    Curve([ScalarMotion; 4]),
}

impl ColorLane {
    pub(crate) fn rest(target: Color) -> Self {
        Self {
            target,
            motion: None,
        }
    }

    pub(crate) fn target(&self) -> Color {
        self.target
    }

    /// True until `advance` has sampled the final frame, even across a long gap.
    pub(crate) fn needs_frame(&self) -> bool {
        self.motion.is_some()
    }

    fn sample(&mut self, now: Duration) -> Result<ValueSample<Color, 4>, MotionError> {
        match self.motion.as_deref() {
            Some(ColorMotion::Spring(motion)) if motion.is_running(now) => motion.sample(now),
            Some(ColorMotion::Curve(lanes)) if lanes.iter().any(|lane| lane.running(now)) => {
                let mut vector = [0.0; 4];
                let mut velocity = [0.0; 4];
                for (i, lane) in lanes.iter().enumerate() {
                    (vector[i], velocity[i]) = lane.sample(now)?;
                }
                Ok(ValueSample {
                    value: Color::from_vector(vector),
                    velocity,
                })
            }
            _ => {
                self.motion = None;
                Ok(ValueSample {
                    value: self.target,
                    velocity: [0.0; 4],
                })
            }
        }
    }

    pub(crate) fn advance(
        &mut self,
        target: Color,
        spec: MotionSpec,
        now: Duration,
        reduced: bool,
    ) -> Result<Color, MotionError> {
        if reduced {
            *self = Self::rest(target);
        }
        self.advance_from(target, spec, now, None)
    }

    /// `animateColorAsState` restarts from the last presented frame. Unlike a
    /// Transition, Animatable passes its velocity through the Color converter.
    pub(crate) fn advance_as_state(
        &mut self,
        target: Color,
        spec: MotionSpec,
        now: Duration,
        last_frame: Duration,
    ) -> Result<Color, MotionError> {
        self.advance_from(target, spec, now, self.needs_frame().then_some(last_frame))
    }

    fn advance_from(
        &mut self,
        target: Color,
        spec: MotionSpec,
        now: Duration,
        interrupted: Option<Duration>,
    ) -> Result<Color, MotionError> {
        if self.target != target {
            let start_time = interrupted.unwrap_or(now);
            let from = self.sample(start_time)?;
            let motion = match spec {
                MotionSpec::Spring(_) => {
                    let motion = AnimatedValue::new(from.value)?;
                    let velocity = if interrupted.is_some() {
                        Color::from_vector(from.velocity).to_vector()
                    } else {
                        from.velocity
                    };
                    motion.animate_to_with_velocity(target, spec, start_time, velocity)?;
                    ColorMotion::Spring(motion)
                }
                MotionSpec::Curve(_) => {
                    let start = from.value.to_vector();
                    let end = target.to_vector();
                    let mut lanes = [ScalarMotion::Rest(0.0); 4];
                    for (i, lane) in lanes.iter_mut().enumerate() {
                        *lane = ScalarMotion::start(
                            start[i],
                            end[i],
                            from.velocity[i],
                            spec,
                            start_time,
                            false,
                        )?;
                    }
                    ColorMotion::Curve(lanes)
                }
            };
            self.target = target;
            self.motion = Some(Rc::new(motion));
        }
        Ok(self.sample(now)?.value)
    }
}
