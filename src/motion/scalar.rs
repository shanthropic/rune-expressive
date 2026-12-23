// Copyright 2026 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Shared scalar trajectories for geometry sampled on Rune's animation clock.

use std::time::Duration;

use rune::Curve;

use super::{DEFAULT_VISIBILITY_THRESHOLD, MotionError, MotionSpec, SpringAnimation};

#[derive(Clone, Copy, Debug)]
pub(crate) enum ScalarMotion {
    Rest(f32),
    Spring {
        start: Duration,
        animation: SpringAnimation,
        target: f32,
    },
    Native {
        start: Duration,
        duration: Duration,
        curve: Curve,
        from: f32,
        target: f32,
        velocity: f32,
    },
}

impl ScalarMotion {
    pub(crate) fn target(self) -> f32 {
        match self {
            Self::Rest(target) | Self::Spring { target, .. } | Self::Native { target, .. } => {
                target
            }
        }
    }

    pub(crate) fn running(self, now: Duration) -> bool {
        match self {
            Self::Rest(_) => false,
            Self::Spring {
                start, animation, ..
            } => now.saturating_sub(start) < animation.duration(),
            Self::Native {
                start, duration, ..
            } => now.saturating_sub(start) < duration,
        }
    }

    pub(crate) fn sample(self, now: Duration) -> Result<(f32, f32), MotionError> {
        let value = match self {
            Self::Rest(value) => (value, 0.0),
            Self::Spring {
                start, animation, ..
            } => {
                let sample = animation.sample(now.saturating_sub(start));
                (sample.value, sample.velocity)
            }
            Self::Native {
                start,
                duration,
                curve,
                from,
                target,
                velocity,
            } => {
                let elapsed = now.saturating_sub(start);
                if elapsed >= duration {
                    (target, 0.0)
                } else {
                    match curve {
                        Curve::Spring(spring) => {
                            spring.sample(from, velocity, target, elapsed.as_secs_f32())
                        }
                        Curve::Tween { duration, easing } => {
                            // Rune multiplies by the f32 reciprocal. Division can round
                            // below a step or piecewise stop at the exact boundary.
                            let inv = 1.0 / duration;
                            let t = (elapsed.as_secs_f64() as f32).min(duration);
                            let (progress, slope) = easing.eval_with_slope((t * inv).min(1.0));
                            let offset = from - target;
                            (target + offset * (1.0 - progress), -offset * slope * inv)
                        }
                        Curve::Hermite { end_velocity, .. } => {
                            let t = elapsed.as_secs_f32();
                            let d = duration.as_secs_f32();
                            let delta = from - target;
                            let c = (-3.0 * delta - (2.0 * velocity + end_velocity) * d) / (d * d);
                            let e = (2.0 * delta + (end_velocity + velocity) * d) / (d * d * d);
                            (
                                target + delta + t * (velocity + t * (c + t * e)),
                                velocity + t * (2.0 * c + t * 3.0 * e),
                            )
                        }
                        _ => return Err(MotionError::NativeCurve),
                    }
                }
            }
        };
        if value.0.is_finite() && value.1.is_finite() {
            Ok(value)
        } else {
            Err(MotionError::UnrepresentableSample)
        }
    }

    pub(crate) fn retarget(
        self,
        target: f32,
        spec: MotionSpec,
        now: Duration,
        reduced: bool,
    ) -> Result<Self, MotionError> {
        self.retarget_with_threshold(target, spec, now, reduced, DEFAULT_VISIBILITY_THRESHOLD)
    }

    /// Overrides only the Material spring's completion threshold; native curves
    /// keep Rune's sampling and completion rules.
    pub(crate) fn retarget_with_threshold(
        self,
        target: f32,
        spec: MotionSpec,
        now: Duration,
        reduced: bool,
        threshold: f32,
    ) -> Result<Self, MotionError> {
        if !threshold.is_finite() || threshold <= 0.0 {
            return Err(MotionError::InvalidThreshold);
        }
        let (from, velocity) = self.sample(now)?;
        if !reduced && self.target() == target {
            spec.validate()?;
            return Ok(self);
        }
        Self::start_with_threshold(from, target, velocity, spec, now, reduced, threshold)
    }

    /// Starts a new trajectory, including a reversal with explicit progress and velocity.
    /// Native tweens use their own slope, matching `MotionSpec::to_rune_approx`.
    pub(crate) fn start(
        from: f32,
        target: f32,
        velocity: f32,
        spec: MotionSpec,
        now: Duration,
        reduced: bool,
    ) -> Result<Self, MotionError> {
        Self::start_with_threshold(
            from,
            target,
            velocity,
            spec,
            now,
            reduced,
            DEFAULT_VISIBILITY_THRESHOLD,
        )
    }

    fn start_with_threshold(
        from: f32,
        target: f32,
        velocity: f32,
        spec: MotionSpec,
        now: Duration,
        reduced: bool,
        threshold: f32,
    ) -> Result<Self, MotionError> {
        spec.validate()?;
        if !threshold.is_finite() || threshold <= 0.0 {
            return Err(MotionError::InvalidThreshold);
        }
        if !from.is_finite() || !target.is_finite() {
            return Err(MotionError::InvalidValue);
        }
        if !velocity.is_finite() {
            return Err(MotionError::InvalidVelocity);
        }
        if reduced {
            return Ok(Self::Rest(target));
        }
        let next = match spec {
            MotionSpec::Spring(spring) => Self::Spring {
                start: now,
                target,
                animation: spring
                    .animation(from, target, velocity, threshold)
                    .ok_or(MotionError::InvalidSpring)?,
            },
            MotionSpec::Curve(curve) => {
                let seconds = match curve {
                    Curve::Spring(spring) if spring == rune::Spring::NONE => 0.0,
                    Curve::Spring(spring) => {
                        spring.settling_duration_from(from, velocity, target, 0.001)
                    }
                    _ => curve.logical_duration(),
                };
                let mut duration =
                    Duration::try_from_secs_f32(seconds).map_err(|_| MotionError::InvalidTime)?;
                if matches!(curve, Curve::Tween { .. }) {
                    if from == target || !seconds.recip().is_finite() {
                        duration = Duration::ZERO;
                    } else if duration.as_secs_f64() < f64::from(seconds) {
                        // Settle on the first clock tick at or past Rune's deadline.
                        duration += Duration::from_nanos(1);
                    }
                }
                if duration.is_zero() {
                    Self::Rest(target)
                } else {
                    Self::Native {
                        start: now,
                        duration,
                        curve,
                        from,
                        target,
                        velocity,
                    }
                }
            }
        };
        next.sample(now)?;
        Ok(next)
    }
}
