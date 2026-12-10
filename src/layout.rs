// Copyright 2026 The Android Open Source Project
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

//! Shared layout values from AndroidX Material3 1.6.0-alpha03,
//! commit `eb1a68925b0b9759246783c594a7533e600dbc8c`.
//!
//! Measurement values follow `MeasurementTokens.kt` (41.1.19) and are expressed
//! in logical dp, independent of device pixels.

use rune::Cx;

/// `LocalMinimumInteractiveComponentSize` from `InteractiveComponentSize.kt`.
///
/// Reserve at least this much layout space in both dimensions around an
/// interactive element, keeping smaller visuals centered. This value does not
/// enlarge hit testing by itself. Accessible hit targets belong to the input
/// implementation's independent policy (48 by 48 dp by default in Compose).
pub const MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP: f32 = 48.0;

/// Scoped layout reservation corresponding to `LocalMinimumInteractiveComponentSize`.
///
/// Keep a `Provided<MinimumInteractiveComponentSize>` in application state and
/// install it with `Cx::provide`. The nearest scope wins; theme boundaries leave
/// it intact. Disabling this reservation does not disable accessible hit targets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MinimumInteractiveComponentSize(f32);

impl Default for MinimumInteractiveComponentSize {
    fn default() -> Self {
        Self(MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP)
    }
}

impl MinimumInteractiveComponentSize {
    /// Equivalent to zero or unspecified dp in Compose's layout modifier.
    pub const DISABLED: Self = Self(0.0);

    /// Negative sizes coerce to zero as in Compose. Numeric inputs must be finite;
    /// use [`Self::DISABLED`] for an unspecified size instead of a NaN sentinel.
    pub fn from_dp(size_dp: f32) -> Option<Self> {
        size_dp.is_finite().then(|| Self(size_dp.max(0.0)))
    }

    pub fn current<S: 'static>(cx: &Cx<S>) -> Self {
        cx.provided::<Self>()
            .map(|value| *value)
            .unwrap_or_default()
    }

    pub const fn dp(self) -> f32 {
        self.0
    }

    /// Reserves space around already measured visuals, in logical dp. The
    /// component centers the visuals within the result; pixel rounding and layout
    /// constraints belong to its layout implementation. This does not change input.
    pub fn reserve_dp(self, width_dp: f32, height_dp: f32) -> (f32, f32) {
        assert!(width_dp.is_finite() && width_dp >= 0.0);
        assert!(height_dp.is_finite() && height_dp >= 0.0);
        (width_dp.max(self.0), height_dp.max(self.0))
    }
}

/// The complete shared spacing scale in the pinned `MeasurementTokens.kt`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MeasurementToken {
    Space0,
    Space25,
    Space50,
    Space75,
    Space100,
    Space125,
    Space150,
    Space175,
    Space200,
    Space250,
    Space300,
    Space400,
    Space450,
    Space500,
    Space600,
    Space700,
    Space800,
    Space900,
}

impl MeasurementToken {
    pub const ALL: [Self; 18] = [
        Self::Space0,
        Self::Space25,
        Self::Space50,
        Self::Space75,
        Self::Space100,
        Self::Space125,
        Self::Space150,
        Self::Space175,
        Self::Space200,
        Self::Space250,
        Self::Space300,
        Self::Space400,
        Self::Space450,
        Self::Space500,
        Self::Space600,
        Self::Space700,
        Self::Space800,
        Self::Space900,
    ];

    pub const fn dp(self) -> f32 {
        match self {
            Self::Space0 => 0.0,
            Self::Space25 => 2.0,
            Self::Space50 => 4.0,
            Self::Space75 => 6.0,
            Self::Space100 => 8.0,
            Self::Space125 => 10.0,
            Self::Space150 => 12.0,
            Self::Space175 => 14.0,
            Self::Space200 => 16.0,
            Self::Space250 => 20.0,
            Self::Space300 => 24.0,
            Self::Space400 => 32.0,
            Self::Space450 => 36.0,
            Self::Space500 => 40.0,
            Self::Space600 => 48.0,
            Self::Space700 => 56.0,
            Self::Space800 => 64.0,
            Self::Space900 => 72.0,
        }
    }
}
