// Copyright 2022 The Android Open Source Project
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

//! Material motion foundations from AndroidX Material3 1.6.0-alpha03,
//! commit `eb1a68925b0b9759246783c594a7533e600dbc8c`.
//!
//! `MotionScheme.kt` and its token files define six physical springs. Their
//! AndroidX stiffness and damping-ratio values remain available as-is. Spatial
//! tokens are underdamped and effects tokens critically damped; a trajectory's
//! overshoot also depends on its starting velocity. Legacy duration and easing
//! tokens are separate from these spring parameters.
//! [`SpringSpec::animation`] evaluates animation-core 1.13.0-alpha03's reference
//! motion; conversion to Rune's native springs is explicitly approximate.
//! Reduced motion is a runtime accessibility policy, not another static spring slot.

use rune::{Anim, Blend, Curve, Easing, Spring, Velocity};

mod runtime;
pub use runtime::*;
mod scalar;
pub(crate) use scalar::ScalarMotion;
mod spring;
pub use spring::{DEFAULT_VISIBILITY_THRESHOLD, SpringAnimation, SpringSample};
mod tween;
mod value;
pub use tween::MaterialEasing;
pub use tween::TweenAnimation;
pub use value::*;

const DEFAULT_EFFECTS: SpringSpec = SpringSpec {
    stiffness: 1600.0,
    damping_ratio: 1.0,
};
const FAST_EFFECTS: SpringSpec = SpringSpec {
    stiffness: 3800.0,
    damping_ratio: 1.0,
};
const SLOW_EFFECTS: SpringSpec = SpringSpec {
    stiffness: 800.0,
    damping_ratio: 1.0,
};

/// A mass-one spring, in Compose's stiffness and damping-ratio representation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringSpec {
    pub stiffness: f32,
    pub damping_ratio: f32,
}

impl SpringSpec {
    fn is_valid(self) -> bool {
        self.stiffness.is_finite()
            && self.stiffness > 0.0
            && self.damping_ratio.is_finite()
            && self.damping_ratio >= 0.0
    }

    /// Approximates these AndroidX parameters with Rune's duration/bounce spring.
    ///
    /// Rune derives duration as `2π / sqrt(stiffness)` and bounce from the
    /// damping ratio. Rune requires bounce strictly between -1 and 1; the f32
    /// conversion rejects values that round to either excluded endpoint.
    /// Returns `None` for parameters outside Rune's range. Use [`Self::animation`]
    /// when the exact AndroidX parameters and sampling behavior matter.
    /// This conversion does not promise matching sampled values or a matching
    /// completion time to AndroidX's finite animation spec.
    pub fn to_rune_approx(self) -> Option<Spring> {
        if !self.is_valid() || self.damping_ratio == 0.0 {
            return None;
        }

        let duration = std::f32::consts::TAU / self.stiffness.sqrt();
        let bounce = if self.damping_ratio <= 1.0 {
            1.0 - self.damping_ratio
        } else {
            1.0 / self.damping_ratio - 1.0
        };
        valid_rune_spring(duration, bounce).then(|| Spring::new(duration, bounce))
    }
}

fn valid_rune_spring(duration: f32, bounce: f32) -> bool {
    duration > 0.0 && duration < 1e4 && bounce > -1.0 && bounce < 1.0
}

fn valid_native_curve(curve: Curve) -> bool {
    match curve {
        Curve::Instant => true,
        Curve::Decay(_) => false,
        Curve::Spring(spring) => valid_rune_spring(spring.duration, spring.bounce),
        Curve::Tween { duration, easing } => {
            duration.is_finite() && duration >= 0.0 && valid_easing(easing)
        }
        Curve::Hermite {
            duration,
            end_velocity,
        } => duration.is_finite() && duration >= 0.0 && end_velocity.is_finite(),
    }
}

fn valid_easing(easing: Easing) -> bool {
    match easing {
        Easing::Linear => true,
        Easing::CubicBezier(c) => {
            (0.0..=1.0).contains(&c.x1)
                && (0.0..=1.0).contains(&c.x2)
                && c.y1.is_finite()
                && c.y2.is_finite()
        }
        Easing::Steps(count, _) => count > 0,
        Easing::Piecewise(stops) => {
            !stops.is_empty()
                && stops.iter().flatten().all(|value| value.is_finite())
                && stops.windows(2).all(|pair| pair[0][0] <= pair[1][0])
        }
    }
}

/// An AndroidX spring or a Rune-native finite curve in one motion slot.
///
/// AndroidX accepts generic finite animation specs; Rune expresses animations as
/// scalar curves. Conversion rejects decay and invalid timing/physics parameters.
/// Easing parameters follow Rune's native contract.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MotionSpec {
    Spring(SpringSpec),
    Curve(Curve),
}

impl MotionSpec {
    /// Checks the reference spring or the controls of a finite Rune override.
    pub(crate) fn validate(self) -> Result<(), MotionError> {
        match self {
            Self::Spring(spring) if !spring.is_valid() => Err(MotionError::InvalidSpring),
            Self::Curve(curve) if !valid_native_curve(curve) => Err(MotionError::NativeCurve),
            _ => Ok(()),
        }
    }

    /// Converts a Material spring approximately and returns its Rune animation policy.
    ///
    /// Tweens use zero incoming velocity. Rune springs retain their native merged,
    /// interruptible velocity; both use Rune's sampling and completion policy.
    /// Returns `None` for decay, invalid springs, durations or easing controls, and
    /// non-finite Hermite end velocities. Zero-duration tweens/Hermites are instant.
    /// Cubic and piecewise easings may overshoot. Piecewise stops must be finite,
    /// nonempty and ordered by nondecreasing input position.
    pub fn to_rune_approx(self) -> Option<Anim> {
        self.validate().ok()?;
        match self {
            Self::Spring(spec) => spec.to_rune_approx().map(|spring| Anim::new(spring.into())),
            Self::Curve(curve @ Curve::Tween { .. }) => Some(Anim {
                blend: Blend::Merge,
                velocity: Velocity::Zero,
                ..Anim::new(curve)
            }),
            Self::Curve(curve) => Some(Anim::new(curve)),
        }
    }
}

impl From<SpringSpec> for MotionSpec {
    fn from(value: SpringSpec) -> Self {
        Self::Spring(value)
    }
}

impl From<Curve> for MotionSpec {
    fn from(value: Curve) -> Self {
        Self::Curve(value)
    }
}

/// A semantic motion slot from AndroidX's `MotionSchemeKeyTokens`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MotionRole {
    DefaultSpatial,
    FastSpatial,
    SlowSpatial,
    DefaultEffects,
    FastEffects,
    SlowEffects,
}

/// The six AndroidX motion slots, with exact spring tokens or custom Rune curves.
///
/// Rune curves allow finite custom motion without reimplementing Compose's generic
/// `FiniteAnimationSpec` interface. [`SpringSpec::animation`] provides reference
/// spring behavior; native Rune conversion uses Rune's completion policy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotionScheme {
    pub default_spatial: MotionSpec,
    pub fast_spatial: MotionSpec,
    pub slow_spatial: MotionSpec,
    pub default_effects: MotionSpec,
    pub fast_effects: MotionSpec,
    pub slow_effects: MotionSpec,
}

impl MotionScheme {
    /// Resolves a role against the current scheme, including any curve override.
    pub const fn get(&self, role: MotionRole) -> MotionSpec {
        match role {
            MotionRole::DefaultSpatial => self.default_spatial,
            MotionRole::FastSpatial => self.fast_spatial,
            MotionRole::SlowSpatial => self.slow_spatial,
            MotionRole::DefaultEffects => self.default_effects,
            MotionRole::FastEffects => self.fast_effects,
            MotionRole::SlowEffects => self.slow_effects,
        }
    }

    /// Exact values from `ExpressiveMotionTokens.kt`, token version 41.1.19.
    pub const fn expressive() -> Self {
        Self {
            default_spatial: MotionSpec::Spring(SpringSpec {
                stiffness: 380.0,
                damping_ratio: 0.8,
            }),
            fast_spatial: MotionSpec::Spring(SpringSpec {
                stiffness: 800.0,
                damping_ratio: 0.6,
            }),
            slow_spatial: MotionSpec::Spring(SpringSpec {
                stiffness: 200.0,
                damping_ratio: 0.8,
            }),
            default_effects: MotionSpec::Spring(DEFAULT_EFFECTS),
            fast_effects: MotionSpec::Spring(FAST_EFFECTS),
            slow_effects: MotionSpec::Spring(SLOW_EFFECTS),
        }
    }

    /// Exact values from `StandardMotionTokens.kt`, token version 41.1.19.
    pub const fn standard() -> Self {
        Self {
            default_spatial: MotionSpec::Spring(SpringSpec {
                stiffness: 700.0,
                damping_ratio: 0.9,
            }),
            fast_spatial: MotionSpec::Spring(SpringSpec {
                stiffness: 1400.0,
                damping_ratio: 0.9,
            }),
            slow_spatial: MotionSpec::Spring(SpringSpec {
                stiffness: 300.0,
                damping_ratio: 0.9,
            }),
            default_effects: MotionSpec::Spring(DEFAULT_EFFECTS),
            fast_effects: MotionSpec::Spring(FAST_EFFECTS),
            slow_effects: MotionSpec::Spring(SLOW_EFFECTS),
        }
    }
}

impl Default for MotionScheme {
    fn default() -> Self {
        Self::expressive()
    }
}

/// Legacy durations from `MotionTokens.kt`, independent of the spring scheme.
pub mod duration {
    use std::time::Duration;

    pub const SHORT1: Duration = Duration::from_millis(50);
    pub const SHORT2: Duration = Duration::from_millis(100);
    pub const SHORT3: Duration = Duration::from_millis(150);
    pub const SHORT4: Duration = Duration::from_millis(200);
    pub const MEDIUM1: Duration = Duration::from_millis(250);
    pub const MEDIUM2: Duration = Duration::from_millis(300);
    pub const MEDIUM3: Duration = Duration::from_millis(350);
    pub const MEDIUM4: Duration = Duration::from_millis(400);
    pub const LONG1: Duration = Duration::from_millis(450);
    pub const LONG2: Duration = Duration::from_millis(500);
    pub const LONG3: Duration = Duration::from_millis(550);
    pub const LONG4: Duration = Duration::from_millis(600);
    pub const EXTRA_LONG1: Duration = Duration::from_millis(700);
    pub const EXTRA_LONG2: Duration = Duration::from_millis(800);
    pub const EXTRA_LONG3: Duration = Duration::from_millis(900);
    pub const EXTRA_LONG4: Duration = Duration::from_millis(1000);
}

/// Rune easings with the exact cubic Bézier control points from `MotionTokens.kt`.
/// Use [`crate::motion::MaterialEasing`] for Compose-compatible sampling.
pub mod easing {
    use rune::Easing;

    /// Compose's emphasized cubic token; this is not the web's emphasized path.
    pub const EMPHASIZED: Easing = Easing::cubic(0.2, 0.0, 0.0, 1.0);
    pub const EMPHASIZED_ACCELERATE: Easing = Easing::cubic(0.3, 0.0, 0.8, 0.15);
    pub const EMPHASIZED_DECELERATE: Easing = Easing::cubic(0.05, 0.7, 0.1, 1.0);
    pub const LEGACY: Easing = Easing::cubic(0.4, 0.0, 0.2, 1.0);
    pub const LEGACY_ACCELERATE: Easing = Easing::cubic(0.4, 0.0, 1.0, 1.0);
    pub const LEGACY_DECELERATE: Easing = Easing::cubic(0.0, 0.0, 0.2, 1.0);
    pub const LINEAR: Easing = Easing::cubic(0.0, 0.0, 1.0, 1.0);
    pub const STANDARD: Easing = Easing::cubic(0.2, 0.0, 0.0, 1.0);
    pub const STANDARD_ACCELERATE: Easing = Easing::cubic(0.3, 0.0, 1.0, 1.0);
    pub const STANDARD_DECELERATE: Easing = Easing::cubic(0.0, 0.0, 0.0, 1.0);
}
