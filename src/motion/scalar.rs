// Copyright 2026 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Shared scalar trajectories for geometry sampled on Rune's animation clock.

use std::time::Duration;

use rune::{Curve, Spring};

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
                            let duration = duration.min(120.0);
                            // Rune multiplies by the f32 reciprocal. Division can round
                            // below a step or piecewise stop at the exact boundary.
                            let inv = 1.0 / duration;
                            let t = (elapsed.as_secs_f64() as f32).min(duration);
                            let (progress, slope) = easing.eval_with_slope((t * inv).min(1.0));
                            let offset = from - target;
                            (target + offset * (1.0 - progress), -offset * slope * inv)
                        }
                        Curve::Hermite {
                            duration,
                            end_velocity,
                        } => {
                            // Rune bounds native timed segments to 120 seconds and computes
                            // Hermite coefficients in f64 before storing f32 lanes.
                            let d = f64::from(duration).min(120.0);
                            let t = elapsed.as_secs_f32().min(d as f32);
                            let delta = from - target;
                            let a = f64::from(delta);
                            let b = f64::from(velocity);
                            let v1 = f64::from(end_velocity);
                            let c = ((-3.0 * a - (2.0 * b + v1) * d) / (d * d)) as f32;
                            let e = ((2.0 * a + (v1 + b) * d) / (d * d * d)) as f32;
                            (
                                target + (delta + t * (velocity + t * (c + t * e))),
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
                if let Curve::Spring(spring) = curve
                    && spring != Spring::NONE
                {
                    validate_native_spring(spring, from, velocity, target)?;
                }
                let seconds = match curve {
                    Curve::Spring(spring) if spring == Spring::NONE => 0.0,
                    Curve::Spring(spring) => {
                        spring.settling_duration_from(from, velocity, target, 0.001)
                    }
                    _ => curve.logical_duration().min(120.0),
                };
                let mut duration =
                    Duration::try_from_secs_f32(seconds).map_err(|_| MotionError::InvalidTime)?;
                if matches!(curve, Curve::Tween { .. } | Curve::Hermite { .. }) {
                    let is_rest = match curve {
                        Curve::Tween { .. } => from == target || !seconds.recip().is_finite(),
                        Curve::Hermite { end_velocity, .. } => {
                            from == target && velocity == 0.0 && end_velocity == 0.0
                        }
                        _ => false,
                    };
                    if is_rest {
                        duration = Duration::ZERO;
                    } else if duration.as_secs_f64() < f64::from(seconds) {
                        // Settle on the first clock tick at or past Rune's deadline.
                        duration += Duration::from_nanos(1);
                    }
                }
                if duration.is_zero() {
                    Self::Rest(target)
                } else {
                    // Rune sanitizes an overflowing displacement by landing immediately.
                    // Reject it instead so a failed request preserves its trajectory.
                    if !(from - target).is_finite() {
                        return Err(MotionError::UnrepresentableSample);
                    }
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

/// Rune's public spring sampling and settling helpers sanitize invalid coefficients to rest.
/// Check their coefficient construction first so a numerical failure cannot become a successful
/// zero-duration retarget. Keep the native f32 operations and f64 overdamped roots: validating
/// only inputs, or computing all coefficients in f64, would miss native intermediate overflow.
fn validate_native_spring(
    spring: Spring,
    from: f32,
    velocity: f32,
    target: f32,
) -> Result<(), MotionError> {
    let a = from - target;
    if !a.is_finite() {
        return Err(MotionError::UnrepresentableSample);
    }
    if a == 0.0 && velocity == 0.0 {
        return Ok(());
    }
    let omega = spring.omega();
    let zeta = spring.zeta();
    let coefficients = if (zeta - 1.0).abs() < 1e-4 {
        let b = velocity + omega * a;
        [a, b, b - omega * a, -omega * b, omega, 0.0]
    } else if zeta < 1.0 {
        let sigma = zeta * omega;
        let wd = omega * (1.0 - zeta * zeta).sqrt();
        let b = (velocity + sigma * a) / wd;
        [a, b, b * wd - sigma * a, -a * wd - sigma * b, sigma, wd]
    } else {
        let w = f64::from(omega);
        let z = f64::from(zeta);
        let sum = z + (z * z - 1.0).sqrt();
        let r1 = -w / sum;
        let r2 = -w * sum;
        let inv_diff = 1.0 / (r1 - r2);
        let c1 = (f64::from(velocity) - r2 * f64::from(a)) * inv_diff;
        let c2 = (r1 * f64::from(a) - f64::from(velocity)) * inv_diff;
        [c1 as f32, c2 as f32, r1 as f32, r2 as f32, 0.0, 0.0]
    };
    if omega.is_finite()
        && omega > 0.0
        && zeta.is_finite()
        && zeta > 0.0
        && coefficients.into_iter().all(f32::is_finite)
    {
        Ok(())
    } else {
        Err(MotionError::UnrepresentableSample)
    }
}
