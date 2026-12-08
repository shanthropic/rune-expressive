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
//! `MotionScheme.kt` and `ExpressiveMotionTokens.kt` define the six physical
//! springs. Spatial springs animate bounds and shape; effects springs animate
//! color and opacity without overshoot. Legacy duration/easing tokens and the
//! official web approximations are separate from these spring parameters.
//! Reduced motion is a runtime accessibility policy, not another static spring slot.
//! Components choose a slot; this module does not prescribe component recipes.
//! Consumers read Rune's current reduced-motion preference at runtime; a theme
//! must not set the commit-wide `Cx` override for a nested subtree.

use rune::{Curve, Easing, Spring};
use std::time::Duration;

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
    /// Preserves the physical parameters in Rune's duration/bounce representation.
    ///
    /// Rune's duration is the undamped period `2π / sqrt(stiffness)`, not the
    /// spring's settling time or the duration of a web fallback. This always
    /// creates a spring; represent instant motion with `Spring::NONE` or
    /// `Curve::Instant` explicitly.
    pub fn to_rune(self) -> Spring {
        assert!(self.stiffness.is_finite() && self.stiffness > 0.0);
        assert!(self.damping_ratio.is_finite() && self.damping_ratio > 0.0);
        Spring::from_omega_zeta(self.stiffness.sqrt(), self.damping_ratio)
    }
}

impl From<SpringSpec> for Spring {
    fn from(spec: SpringSpec) -> Self {
        spec.to_rune()
    }
}

impl From<SpringSpec> for Curve {
    fn from(spec: SpringSpec) -> Self {
        Self::Spring(spec.to_rune())
    }
}

/// The six motion slots in the AndroidX Material motion scheme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotionScheme {
    pub default_spatial: SpringSpec,
    pub fast_spatial: SpringSpec,
    pub slow_spatial: SpringSpec,
    pub default_effects: SpringSpec,
    pub fast_effects: SpringSpec,
    pub slow_effects: SpringSpec,
}

impl MotionScheme {
    /// Exact values from `ExpressiveMotionTokens.kt`, token version 41.1.19.
    pub const fn expressive() -> Self {
        Self {
            default_spatial: SpringSpec {
                stiffness: 380.0,
                damping_ratio: 0.8,
            },
            fast_spatial: SpringSpec {
                stiffness: 800.0,
                damping_ratio: 0.6,
            },
            slow_spatial: SpringSpec {
                stiffness: 200.0,
                damping_ratio: 0.8,
            },
            default_effects: DEFAULT_EFFECTS,
            fast_effects: FAST_EFFECTS,
            slow_effects: SLOW_EFFECTS,
        }
    }

    /// Exact values from `StandardMotionTokens.kt`, token version 41.1.19.
    pub const fn standard() -> Self {
        Self {
            default_spatial: SpringSpec {
                stiffness: 700.0,
                damping_ratio: 0.9,
            },
            fast_spatial: SpringSpec {
                stiffness: 1400.0,
                damping_ratio: 0.9,
            },
            slow_spatial: SpringSpec {
                stiffness: 300.0,
                damping_ratio: 0.9,
            },
            default_effects: DEFAULT_EFFECTS,
            fast_effects: FAST_EFFECTS,
            slow_effects: SLOW_EFFECTS,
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

/// Exact cubic Bézier tokens from `MotionTokens.kt`.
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

/// A fixed-duration fallback, separate from a physical spring.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TweenSpec {
    pub duration: Duration,
    pub easing: Easing,
}

impl TweenSpec {
    pub fn to_rune(self) -> Curve {
        Curve::tween(self.duration.as_secs_f32(), self.easing)
    }
}

/// Official web approximations for uninterrupted animations without gestures.
///
/// These come from the Material web conversion table, retrieved 2026-12-09:
/// <https://m3.material.io/styles/motion/overview/specs>.
/// Prefer the physical [`MotionScheme`] springs for interruptible Rune motion.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WebMotionFallbacks {
    pub default_spatial: TweenSpec,
    pub fast_spatial: TweenSpec,
    pub slow_spatial: TweenSpec,
    pub default_effects: TweenSpec,
    pub fast_effects: TweenSpec,
    pub slow_effects: TweenSpec,
}

impl WebMotionFallbacks {
    /// Official fallback curves for the Expressive scheme.
    pub const fn expressive() -> Self {
        Self {
            default_spatial: TweenSpec {
                duration: Duration::from_millis(500),
                easing: Easing::cubic(0.38, 1.21, 0.22, 1.0),
            },
            fast_spatial: TweenSpec {
                duration: Duration::from_millis(350),
                easing: Easing::cubic(0.42, 1.67, 0.21, 0.90),
            },
            slow_spatial: TweenSpec {
                duration: Duration::from_millis(650),
                easing: Easing::cubic(0.39, 1.29, 0.35, 0.98),
            },
            default_effects: TweenSpec {
                duration: Duration::from_millis(200),
                easing: Easing::cubic(0.34, 0.80, 0.34, 1.0),
            },
            fast_effects: TweenSpec {
                duration: Duration::from_millis(150),
                easing: Easing::cubic(0.31, 0.94, 0.34, 1.0),
            },
            slow_effects: TweenSpec {
                duration: Duration::from_millis(300),
                easing: Easing::cubic(0.34, 0.88, 0.34, 1.0),
            },
        }
    }

    /// Official fallback curves for the Standard scheme.
    pub const fn standard() -> Self {
        Self {
            default_spatial: TweenSpec {
                duration: Duration::from_millis(500),
                easing: Easing::cubic(0.27, 1.06, 0.18, 1.0),
            },
            fast_spatial: TweenSpec {
                duration: Duration::from_millis(350),
                easing: Easing::cubic(0.27, 1.06, 0.18, 1.0),
            },
            slow_spatial: TweenSpec {
                duration: Duration::from_millis(750),
                easing: Easing::cubic(0.27, 1.06, 0.18, 1.0),
            },
            default_effects: TweenSpec {
                duration: Duration::from_millis(200),
                easing: Easing::cubic(0.34, 0.80, 0.34, 1.0),
            },
            fast_effects: TweenSpec {
                duration: Duration::from_millis(150),
                easing: Easing::cubic(0.31, 0.94, 0.34, 1.0),
            },
            slow_effects: TweenSpec {
                duration: Duration::from_millis(300),
                easing: Easing::cubic(0.34, 0.88, 0.34, 1.0),
            },
        }
    }
}
