// Copyright 2019-2020 The Android Open Source Project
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

//! Scalar port of animation-core 1.13.0-alpha03's `SpringSimulation`,
//! `FloatSpringSpec`, and `SpringEstimation` from the published Android sources.

use super::SpringSpec;
use std::time::Duration;

/// AndroidX's default visibility threshold for each spring vector lane.
pub const DEFAULT_VISIBILITY_THRESHOLD: f32 = 0.01;

/// A spring's value and velocity in value units per second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringSample {
    pub value: f32,
    pub velocity: f32,
}

/// An immutable AndroidX spring trajectory, independent of Rune's animation policy.
///
/// Sampling truncates play time to whole milliseconds, as `FloatSpringSpec` does.
/// Duration uses the reference's displacement envelope and numerical estimator.
/// Platform transcendental functions can round differently; the reference estimator's
/// nonconvergent edge cases can amplify that difference into different durations.
#[derive(Clone, Copy, Debug)]
pub struct SpringAnimation {
    initial_displacement: f32,
    target_value: f32,
    initial_velocity: f32,
    damping_ratio: f32,
    natural_frequency: f64,
    duration: Duration,
}

impl SpringSpec {
    /// Creates a trajectory with AndroidX's scalar sampling and completion rules.
    ///
    /// Use [`DEFAULT_VISIBILITY_THRESHOLD`] for the six motion scheme slots.
    /// Stiffness and threshold must be positive, damping must be nonnegative,
    /// and all inputs and threshold-normalized initial conditions must be finite.
    /// Zero damping retains AndroidX's effectively infinite duration, even at rest:
    /// `i64::MAX / 1_000_000` milliseconds (about 292 years).
    pub fn animation(
        self,
        initial_value: f32,
        target_value: f32,
        initial_velocity: f32,
        visibility_threshold: f32,
    ) -> Option<SpringAnimation> {
        if !self.stiffness.is_finite()
            || self.stiffness <= 0.0
            || !self.damping_ratio.is_finite()
            || self.damping_ratio < 0.0
            || !initial_value.is_finite()
            || !target_value.is_finite()
            || !initial_velocity.is_finite()
            || !visibility_threshold.is_finite()
            || visibility_threshold <= 0.0
        {
            return None;
        }
        // FloatSpringSpec performs subtraction and normalization in Float, not Double.
        let initial_displacement = initial_value - target_value;
        let normalized_displacement = initial_displacement / visibility_threshold;
        let normalized_velocity = initial_velocity / visibility_threshold;
        if !normalized_displacement.is_finite() || !normalized_velocity.is_finite() {
            return None;
        }
        let natural_frequency = f64::from(self.stiffness).sqrt();
        let duration_millis = estimate_duration_millis(
            (natural_frequency * natural_frequency) as f32,
            self.damping_ratio,
            normalized_velocity,
            normalized_displacement,
        );
        // Match Kotlin Long arithmetic. Nonpositive reference durations finish at time zero.
        let duration_nanos = duration_millis.wrapping_mul(1_000_000).max(0) as u64;
        Some(SpringAnimation {
            initial_displacement,
            target_value,
            initial_velocity,
            damping_ratio: self.damping_ratio,
            natural_frequency,
            duration: Duration::from_nanos(duration_nanos),
        })
    }
}

impl SpringAnimation {
    /// Estimated completion time, with nonpositive reference durations represented as zero.
    ///
    /// The reference's signed nanosecond overflow behavior is preserved for extreme inputs.
    pub fn duration(&self) -> Duration {
        self.duration
    }

    /// Samples `FloatSpringSpec` directly, without snapping at the estimated duration.
    ///
    /// Vector animations use this until their longest-running lane completes.
    pub fn raw_sample(&self, play_time: Duration) -> SpringSample {
        let displacement = f64::from(self.initial_displacement);
        let velocity = f64::from(self.initial_velocity);
        let damping_ratio = f64::from(self.damping_ratio);
        let natural_frequency = self.natural_frequency;
        let delta_t = play_time.as_millis() as f64 / 1000.0;
        let damping_ratio_squared = damping_ratio * damping_ratio;
        let r = -damping_ratio * natural_frequency;

        let (displacement, velocity) = if self.damping_ratio > 1.0 {
            let s = natural_frequency * (damping_ratio_squared - 1.0).sqrt();
            let gamma_plus = r + s;
            let gamma_minus = r - s;
            let coeff_b = (gamma_minus * displacement - velocity) / (gamma_minus - gamma_plus);
            let coeff_a = displacement - coeff_b;
            (
                coeff_a * (gamma_minus * delta_t).exp() + coeff_b * (gamma_plus * delta_t).exp(),
                coeff_a * gamma_minus * (gamma_minus * delta_t).exp()
                    + coeff_b * gamma_plus * (gamma_plus * delta_t).exp(),
            )
        } else if self.damping_ratio == 1.0 {
            let coeff_a = displacement;
            let coeff_b = velocity + natural_frequency * displacement;
            let nf_dt = -natural_frequency * delta_t;
            (
                (coeff_a + coeff_b * delta_t) * nf_dt.exp(),
                (coeff_a + coeff_b * delta_t) * nf_dt.exp() * -natural_frequency
                    + coeff_b * nf_dt.exp(),
            )
        } else {
            let damped_frequency = natural_frequency * (1.0 - damping_ratio_squared).sqrt();
            let cos_coeff = displacement;
            let sin_coeff = (1.0 / damped_frequency) * (-r * displacement + velocity);
            let df_dt = damped_frequency * delta_t;
            let displacement =
                (r * delta_t).exp() * (cos_coeff * df_dt.cos() + sin_coeff * df_dt.sin());
            (
                displacement,
                displacement * r
                    + (r * delta_t).exp()
                        * (-damped_frequency * cos_coeff * df_dt.sin()
                            + damped_frequency * sin_coeff * df_dt.cos()),
            )
        };
        SpringSample {
            value: (displacement + f64::from(self.target_value)) as f32,
            velocity: velocity as f32,
        }
    }

    /// Samples a scalar animation, returning its target and zero velocity on completion.
    pub fn sample(&self, play_time: Duration) -> SpringSample {
        if play_time >= self.duration {
            SpringSample {
                value: self.target_value,
                velocity: 0.0,
            }
        } else {
            self.raw_sample(play_time)
        }
    }
}

fn estimate_duration_millis(
    stiffness: f32,
    damping_ratio: f32,
    initial_velocity: f32,
    initial_displacement: f32,
) -> i64 {
    if damping_ratio == 0.0 {
        return i64::MAX / 1_000_000;
    }
    let stiffness = f64::from(stiffness);
    let damping_ratio = f64::from(damping_ratio);
    let initial_velocity = f64::from(initial_velocity);
    let initial_displacement = f64::from(initial_displacement);
    let damping_coefficient = 2.0 * damping_ratio * stiffness.sqrt();
    let partial_root = damping_coefficient * damping_coefficient - 4.0 * stiffness;
    let (partial_root_real, partial_root_imaginary) = if partial_root < 0.0 {
        (0.0, partial_root.abs().sqrt())
    } else {
        (partial_root.sqrt(), 0.0)
    };
    let first_root_real = (-damping_coefficient + partial_root_real) * 0.5;
    let first_root_imaginary = partial_root_imaginary * 0.5;
    let second_root_real = (-damping_coefficient - partial_root_real) * 0.5;

    if initial_displacement == 0.0 && initial_velocity == 0.0 {
        return 0;
    }
    let v0 = if initial_displacement < 0.0 {
        -initial_velocity
    } else {
        initial_velocity
    };
    let p0 = initial_displacement.abs();
    let seconds = if damping_ratio > 1.0 {
        estimate_over_damped(first_root_real, second_root_real, p0, v0)
    } else if damping_ratio < 1.0 {
        let c1 = p0;
        let c2 = (v0 - first_root_real * c1) / first_root_imaginary;
        let c = (c1 * c1 + c2 * c2).sqrt();
        (1.0 / c).ln() / first_root_real
    } else {
        estimate_critically_damped(first_root_real, p0, v0)
    };
    // Rust's saturating float-to-integer cast matches Kotlin Double.toLong(), including NaN.
    (seconds * 1000.0) as i64
}

fn estimate_critically_damped(r: f64, p0: f64, v0: f64) -> f64 {
    let c1 = p0;
    let c2 = v0 - r * c1;
    let t1 = (1.0 / c1).abs().ln() / r;
    let guess = (1.0 / c2).abs().ln();
    let mut t2 = guess;
    for _ in 0..6 {
        t2 = guess - (t2 / r).abs().ln();
    }
    t2 /= r;
    let mut t_curr = if !t1.is_finite() {
        t2
    } else if !t2.is_finite() {
        t1
    } else {
        t1.max(t2)
    };
    let t_inflection = -(r * c1 + c2) / (r * c2);
    let x_inflection = c1 * (r * t_inflection).exp() + c2 * t_inflection * (r * t_inflection).exp();
    let signed_delta = if t_inflection.is_nan() || t_inflection <= 0.0 {
        -1.0
    } else if t_inflection > 0.0 && -x_inflection < 1.0 {
        if c2 < 0.0 && c1 > 0.0 {
            t_curr = 0.0;
        }
        -1.0
    } else {
        // Start beyond the change in concavity to find the final threshold crossing.
        t_curr = -(2.0 / r) - (c1 / c2);
        1.0
    };
    let mut t_delta = f64::MAX;
    let mut iterations = 0;
    while t_delta > 0.001 && iterations < 100 {
        iterations += 1;
        let t_last = t_curr;
        let value = (c1 + c2 * t_curr) * (r * t_curr).exp() + signed_delta;
        let derivative = (c2 * (r * t_curr + 1.0) + c1 * r) * (r * t_curr).exp();
        t_curr -= value / derivative;
        t_delta = (t_last - t_curr).abs();
    }
    t_curr
}

fn estimate_over_damped(r1: f64, r2: f64, p0: f64, v0: f64) -> f64 {
    let c2 = (r1 * p0 - v0) / (r1 - r2);
    let c1 = p0 - c2;
    let t1 = (1.0 / c1).abs().ln() / r1;
    let t2 = (1.0 / c2).abs().ln() / r2;
    let mut t_curr = if !t1.is_finite() {
        t2
    } else if !t2.is_finite() {
        t1
    } else {
        t1.max(t2)
    };
    let t_inflection = ((c1 * r1) / (-c2 * r2)).ln() / (r2 - r1);
    let signed_delta = if t_inflection.is_nan() || t_inflection <= 0.0 {
        -1.0
    } else if t_inflection > 0.0
        && -(c1 * (r1 * t_inflection).exp() + c2 * (r2 * t_inflection).exp()) < 1.0
    {
        if c2 > 0.0 && c1 < 0.0 {
            t_curr = 0.0;
        }
        -1.0
    } else {
        // Start beyond the change in concavity to find the final threshold crossing.
        t_curr = (-(c2 * r2 * r2) / (c1 * r1 * r1)).ln() / (r1 - r2);
        1.0
    };
    if (c1 * r1 * (r1 * t_curr).exp() + c2 * r2 * (r2 * t_curr).exp()).abs() < 0.0001 {
        return t_curr;
    }
    let mut t_delta = f64::MAX;
    let mut iterations = 0;
    while t_delta > 0.001 && iterations < 100 {
        iterations += 1;
        let t_last = t_curr;
        let value = c1 * (r1 * t_curr).exp() + c2 * (r2 * t_curr).exp() + signed_delta;
        let derivative = c1 * r1 * (r1 * t_curr).exp() + c2 * r2 * (r2 * t_curr).exp();
        t_curr -= value / derivative;
        t_delta = (t_last - t_curr).abs();
    }
    t_curr
}
