// Copyright 2022 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Interactive `ListItem.kt` transitions, AndroidX Material3 1.6.0-alpha03
//! at `eb1a68925b0b9759246783c594a7533e600dbc8c`.

use std::{rc::Rc, time::Duration};

use rune::{Color, Cx, Live, Tx};

use crate::interaction::RippleError;
use crate::motion::{
    AnimatedValue, MaterialValue, MotionError, MotionRole, MotionSpec, ScalarMotion, ValueSample,
};
use crate::shape::{AnimatedShape, Shape};
use crate::theme::ThemeValues;

#[derive(Clone, Debug)]
pub(super) struct Targets {
    pub(super) shape: Shape,
    pub(super) elevation: f32,
    // Container, content, leading, trailing, overline, supporting.
    pub(super) colors: [Color; 6],
    pub(super) present: [bool; 6],
}

impl Targets {
    fn validate(&self) -> Result<(), RippleError> {
        if !self.elevation.is_finite() || self.elevation < 0.0 {
            return Err(MotionError::InvalidValue.into());
        }
        for (color, present) in self.colors.iter().zip(self.present) {
            if present
                && ![color.r, color.g, color.b, color.a]
                    .into_iter()
                    .all(f32::is_finite)
            {
                return Err(RippleError::InvalidColor);
            }
        }
        Ok(())
    }
}

pub(super) struct ListMotion {
    shape: AnimatedShape,
    elevation: ScalarMotion,
    elevation_dp: f32,
    lanes: [Option<ColorLane>; 6],
    colors: [Color; 6],
    fill: Live<Color>,
    spatial: MotionSpec,
    effects: MotionSpec,
    reduced: bool,
    // A trajectory can finish between polls. Its final sample still needs publishing.
    pending_frame: bool,
}

impl ListMotion {
    /// The caller checks the build's shape against the measured bounds before
    /// installing this candidate. A reduced-motion landing gets its own live
    /// source so a rejected build leaves the previous binding untouched.
    pub(super) fn sync<S: 'static>(
        previous: Option<&Self>,
        same_shapes: bool,
        cx: &Cx<S>,
        target: &Targets,
    ) -> Result<Self, RippleError> {
        target.validate()?;
        let theme = ThemeValues::current(cx);
        let spatial = theme.motion(MotionRole::FastSpatial);
        let effects = theme.motion(MotionRole::DefaultEffects);
        spatial.validate()?;
        effects.validate()?;
        let reduced = cx.is_reduced_motion();
        let retained = previous.filter(|_| !reduced);
        let shape = retained.filter(|_| same_shapes).map_or_else(
            || AnimatedShape::new(target.shape.clone()),
            |old| old.shape.clone(),
        );
        shape.sync(cx);
        let mut colors = [Color::TRANSPARENT; 6];
        let lanes = std::array::from_fn(|i| {
            target.present[i].then(|| {
                if let Some(old) = retained
                    && let Some(lane) = &old.lanes[i]
                {
                    colors[i] = old.colors[i];
                    lane.clone()
                } else {
                    colors[i] = target.colors[i];
                    ColorLane::rest(colors[i])
                }
            })
        });
        let fill = previous
            .filter(|old| old.colors[0] == colors[0])
            .map_or_else(|| Live::new(colors[0]), |old| old.fill.clone());
        Ok(Self {
            shape,
            elevation: retained.map_or(ScalarMotion::Rest(target.elevation), |old| old.elevation),
            elevation_dp: retained.map_or(target.elevation, |old| old.elevation_dp),
            lanes,
            colors,
            fill,
            spatial,
            effects,
            reduced,
            pending_frame: retained.is_some_and(|old| old.pending_frame),
        })
    }

    pub(super) fn needs_retarget(&self, target: &Targets) -> bool {
        self.shape.target() != target.shape
            || self.elevation.target() != target.elevation
            || self.lanes.iter().enumerate().any(|(i, lane)| {
                lane.as_ref().map(|lane| lane.target)
                    != target.present[i].then_some(target.colors[i])
            })
    }

    pub(super) fn shape(&self) -> Shape {
        self.shape.shape()
    }

    pub(super) fn elevation(&self) -> f32 {
        self.elevation_dp
    }

    pub(super) fn colors(&self) -> [Color; 6] {
        self.colors
    }

    pub(super) fn fill(&self) -> &Live<Color> {
        &self.fill
    }

    pub(super) fn poll(
        &mut self,
        tx: &mut Tx,
        target: &Targets,
        size: [f32; 2],
    ) -> Result<bool, RippleError> {
        let now = Duration::try_from_secs_f64(tx.t()).map_err(|_| RippleError::InvalidTime)?;
        target.validate()?;
        target
            .shape
            .rune_element_corners(size)
            .map_err(RippleError::Shape)?;
        // Input has already advanced and the current geometry is valid. Skip
        // staging only when the last published frame settled every lane.
        if !self.pending_frame && !self.needs_retarget(target) {
            return Ok(false);
        }

        // Stage the whole frame on one scaled timestamp. The *_tx entry points
        // would request wakes before all samples had passed validation, even
        // for an immediate landing inside this poll.
        let shape = self.shape.clone();
        if shape.target() != target.shape {
            shape.animate_to(target.shape.clone(), self.spatial, now)?;
        }
        shape
            .sample(now)?
            .rune_element_corners(size)
            .map_err(RippleError::Shape)?;
        let elevation =
            self.elevation
                .retarget(target.elevation, self.spatial, now, self.reduced)?;
        let (dp, _) = elevation.sample(now)?;
        // Preserve the spring's velocity through undershoot, hiding the shadow
        // whenever its sampled elevation is nonpositive.
        let elevation_dp = dp.max(0.0);
        let elevation_running = elevation.running(now);
        let mut running = elevation_running;
        let mut colors = [Color::TRANSPARENT; 6];
        let mut lanes = self.lanes.clone();
        let mut changed = elevation_dp != self.elevation_dp;
        for (i, lane) in lanes.iter_mut().enumerate() {
            let present = target.present[i];
            changed |= i != 0 && present != lane.is_some();
            if !present {
                *lane = None;
                continue;
            }
            let color = target.colors[i];
            let lane = lane.get_or_insert_with(|| ColorLane::rest(color));
            colors[i] = lane.advance(color, self.effects, now, self.reduced)?;
            running |= lane.motion.is_some();
            changed |= i != 0 && colors[i] != self.colors[i];
        }

        // AnimatedShape publishes its cached sample and handles its own wake.
        changed |= shape.poll(tx)?;
        self.pending_frame = running || shape.is_running(now);
        self.shape = shape;
        self.elevation = if elevation_running {
            elevation
        } else {
            ScalarMotion::Rest(elevation.target())
        };
        self.elevation_dp = elevation_dp;
        self.lanes = lanes;
        if self.colors[0] != colors[0] {
            self.fill.snap(colors[0]);
        }
        self.colors = colors;
        if running {
            tx.wake_after(Duration::ZERO);
        }
        Ok(changed)
    }
}

// Share immutable running trajectories across candidate frames. Each retarget
// captures its own sampled value and velocity; settled slots only keep a color.
#[derive(Clone)]
struct ColorLane {
    target: Color,
    motion: Option<Rc<ColorMotion>>,
}

enum ColorMotion {
    Spring(AnimatedValue<Color, 4>),
    // AnimatedValue only supports Material springs. Sample finite Rune overrides
    // in the same alpha/Oklab space so slots and the live fill stay in sync.
    Curve([ScalarMotion; 4]),
}

impl ColorLane {
    fn rest(target: Color) -> Self {
        Self {
            target,
            motion: None,
        }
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

    fn advance(
        &mut self,
        target: Color,
        spec: MotionSpec,
        now: Duration,
        reduced: bool,
    ) -> Result<Color, MotionError> {
        if reduced {
            *self = Self::rest(target);
        } else if self.target != target {
            let from = self.sample(now)?;
            let motion = match spec {
                MotionSpec::Spring(_) => {
                    let motion = AnimatedValue::new(from.value)?;
                    motion.animate_to_with_velocity(target, spec, now, from.velocity)?;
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
                            now,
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
