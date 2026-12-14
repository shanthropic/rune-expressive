// Copyright 2019 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Common Material tweens from animation-core 1.13.0-alpha03 and ui-graphics' Bézier solver.

use std::time::Duration;

use rune::Easing;

use super::{MotionError, ValueSample, easing};

/// Material's `MotionTokens.kt` cubics and common ripple and elevation easings.
///
/// These evaluate Compose's cubic root algorithm, including its intermediate Float rounding.
/// Rune-native curve overrides continue to use Rune's own easing implementation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaterialEasing {
    /// Compose's identity easing, with no cubic evaluation.
    Linear,
    FastOutSlowIn,
    FastOutLinearIn,
    LinearOutSlowIn,
    ElevationExit,
    Emphasized,
    EmphasizedAccelerate,
    EmphasizedDecelerate,
    Legacy,
    LegacyAccelerate,
    LegacyDecelerate,
    /// The linear cubic token, including Compose's Float rounding.
    LinearCubic,
    Standard,
    StandardAccelerate,
    StandardDecelerate,
}

impl MaterialEasing {
    /// Maps progress to eased progress. Like Compose, values outside `(0, 1)` pass through.
    pub fn transform(self, fraction: f32) -> f32 {
        if !(fraction > 0.0 && fraction < 1.0) {
            return fraction;
        }
        let curve = match self {
            Self::Linear => return fraction,
            Self::ElevationExit => Easing::cubic(0.4, 0.0, 0.6, 1.0),
            Self::Emphasized => easing::EMPHASIZED,
            Self::EmphasizedAccelerate => easing::EMPHASIZED_ACCELERATE,
            Self::EmphasizedDecelerate => easing::EMPHASIZED_DECELERATE,
            Self::Legacy | Self::FastOutSlowIn => easing::LEGACY,
            Self::LegacyAccelerate | Self::FastOutLinearIn => easing::LEGACY_ACCELERATE,
            Self::LegacyDecelerate | Self::LinearOutSlowIn => easing::LEGACY_DECELERATE,
            Self::LinearCubic => easing::LINEAR,
            Self::Standard => easing::STANDARD,
            Self::StandardAccelerate => easing::STANDARD_ACCELERATE,
            Self::StandardDecelerate => easing::STANDARD_DECELERATE,
        };
        let Easing::CubicBezier(curve) = curve else {
            unreachable!("Material easing tokens are cubic Béziers");
        };
        let f = fraction.max(f32::EPSILON);
        let t = first_cubic_root(-f, curve.x1 - f, curve.x2 - f, 1.0 - f);
        // Compose evaluateCubic(y1, y2, t). All these cubics have vertical bounds [0, 1].
        let a = 1.0 / 3.0 + (curve.y1 - curve.y2);
        let b = curve.y2 - 2.0 * curve.y1;
        (3.0 * ((a * t + b) * t + curve.y1) * t).clamp(0.0, 1.0)
    }
}

/// A scalar tween following Compose's FloatTweenSpec value and velocity sampling.
///
/// Elapsed time retains nanosecond precision. See [`Self::raw_sample`] for the
/// spec's terminal velocity and [`Self::sample`] for the settled animation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TweenAnimation {
    initial: f32,
    target: f32,
    initial_velocity: f32,
    duration: Duration,
    easing: MaterialEasing,
}

impl TweenAnimation {
    pub fn new(
        initial: f32,
        target: f32,
        initial_velocity: f32,
        duration: Duration,
        easing: MaterialEasing,
    ) -> Result<Self, MotionError> {
        if !initial.is_finite() || !target.is_finite() {
            return Err(MotionError::InvalidValue);
        }
        if !initial_velocity.is_finite() {
            return Err(MotionError::InvalidVelocity);
        }
        Ok(Self {
            initial,
            target,
            initial_velocity,
            duration,
            easing,
        })
    }

    pub const fn duration(&self) -> Duration {
        self.duration
    }

    /// Samples zero-delay `FloatTweenSpec`, clamping play time to the duration before
    /// differencing the last millisecond. At time zero the incoming velocity is retained.
    /// A zero-duration tween always returns the target with that incoming velocity.
    pub fn raw_sample(&self, elapsed: Duration) -> Result<ValueSample<f32, 1>, MotionError> {
        let elapsed = elapsed.min(self.duration);
        let value = if elapsed == self.duration {
            self.target
        } else {
            self.value(elapsed)
        };
        let velocity = if elapsed.is_zero() {
            self.initial_velocity
        } else {
            (value - self.value(elapsed.saturating_sub(Duration::from_millis(1)))) * 1000.0
        };
        if !value.is_finite() || !velocity.is_finite() {
            return Err(MotionError::UnrepresentableSample);
        }
        Ok(ValueSample {
            value,
            velocity: [velocity],
        })
    }

    /// Returns the target at rest at and after completion, including zero duration.
    pub fn sample(&self, elapsed: Duration) -> Result<ValueSample<f32, 1>, MotionError> {
        if elapsed >= self.duration {
            return Ok(ValueSample {
                value: self.target,
                velocity: [0.0],
            });
        }
        self.raw_sample(elapsed)
    }

    fn value(&self, elapsed: Duration) -> f32 {
        let fraction = elapsed.as_nanos() as f32 / self.duration.as_nanos() as f32;
        let fraction = self.easing.transform(fraction);
        (1.0 - fraction) * self.initial + fraction * self.target
    }
}

// ui-graphics Bezier.findFirstCubicRoot: preserve Float operations before Double promotion.
fn first_cubic_root(p0: f32, p1: f32, p2: f32, p3: f32) -> f32 {
    let mut a = 3.0 * (f64::from(p0) - 2.0 * f64::from(p1) + f64::from(p2));
    let mut b = 3.0 * f64::from(p1 - p0);
    let mut c = f64::from(p0);
    let d = f64::from(-p0) + 3.0 * f64::from(p1 - p2) + f64::from(p3);
    if d.abs() < 1e-7 {
        if a.abs() < 1e-7 {
            return if b.abs() < 1e-7 {
                f32::NAN
            } else {
                unit_root((-c / b) as f32)
            };
        }
        let q = (b * b - 4.0 * a * c).sqrt();
        let root = unit_root(((q - b) / (2.0 * a)) as f32);
        return if root.is_nan() {
            unit_root(((-b - q) / (2.0 * a)) as f32)
        } else {
            root
        };
    }
    a /= d;
    b /= d;
    c /= d;
    let o3 = (3.0 * b - a * a) / 9.0;
    let q2 = (2.0 * a * a * a - 9.0 * a * b + 27.0 * c) / 54.0;
    let discriminant = q2 * q2 + o3 * o3 * o3;
    let a3 = a / 3.0;
    if discriminant < 0.0 {
        let r = (-(o3 * o3 * o3)).sqrt();
        let phi = (-q2 / r).clamp(-1.0, 1.0).acos();
        let t1 = 2.0 * fast_cbrt(r as f32);
        for offset in [0.0, std::f64::consts::TAU, 2.0 * std::f64::consts::TAU] {
            let root = unit_root((f64::from(t1) * ((phi + offset) / 3.0).cos() - a3) as f32);
            if !root.is_nan() {
                return root;
            }
        }
        return f32::NAN;
    }
    if discriminant == 0.0 {
        let u1 = -fast_cbrt(q2 as f32);
        let root = unit_root(2.0 * u1 - a3 as f32);
        return if root.is_nan() {
            unit_root(-u1 - a3 as f32)
        } else {
            root
        };
    }
    let sd = discriminant.sqrt();
    let u1 = fast_cbrt((-q2 + sd) as f32);
    let v1 = fast_cbrt((q2 + sd) as f32);
    unit_root((f64::from(u1 - v1) - a3) as f32)
}

fn unit_root(value: f32) -> f32 {
    let clamped = value.clamp(0.0, 1.0);
    if (clamped - value).abs() > 1.05e-6 {
        f32::NAN
    } else {
        clamped
    }
}

// Compose ui-util fastCbrt, shared with its packed-color conversion.
fn fast_cbrt(x: f32) -> f32 {
    let bits = (x.to_bits() as i32 as i64 as u64) & 0x1_ffff_ffff;
    let mut estimate = f32::from_bits(0x2a51_0554u32.wrapping_add((bits / 3) as u32));
    estimate -= (estimate - x / (estimate * estimate)) * (1.0 / 3.0);
    estimate -= (estimate - x / (estimate * estimate)) * (1.0 / 3.0);
    estimate
}
