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

//! Shared measurement and adaptive foundations from AndroidX Material3
//! 1.6.0-alpha03, commit `eb1a68925b0b9759246783c594a7533e600dbc8c`.
//!
//! Measurement values follow `MeasurementTokens.kt` (41.1.19); window classes
//! follow Material3 Adaptive's `WindowSizeClassHelper.kt` and V2 adaptive info.
//! Values are logical dp, not device pixels. Component padding, dimensions,
//! navigation selection, and pane layout are separate component recipes.

/// `LocalMinimumInteractiveComponentSize` from `InteractiveComponentSize.kt`.
///
/// Reserve at least this much layout space in both dimensions around an
/// interactive element, keeping smaller visuals centered. This value does not
/// enlarge hit testing by itself; the input implementation must provide a target
/// of at least 48×48dp as well.
pub const MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP: f32 = 48.0;

/// System insets are host-provided inputs and are not Material constants.

/// Shared accessibility semantic-bounds padding from `AccessibilityUtil.kt`.
/// It expands screen-reader bounds while preserving the visual and layout size.
pub const HORIZONTAL_SEMANTICS_BOUNDS_PADDING_DP: f32 = 10.0;
pub const VERTICAL_SEMANTICS_BOUNDS_PADDING_DP: f32 = 10.0;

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

/// Adaptive V2 width classes; each lower bound is inclusive.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum WindowWidthSizeClass {
    Compact,
    Medium,
    Expanded,
    Large,
    ExtraLarge,
}

impl WindowWidthSizeClass {
    pub const LEGACY_LOWER_BOUNDS_DP: [f32; 3] = [0.0, 600.0, 840.0];
    pub const V2_LOWER_BOUNDS_DP: [f32; 5] = [0.0, 600.0, 840.0, 1200.0, 1600.0];

    pub const fn lower_bound_dp(self) -> f32 {
        match self {
            Self::Compact => 0.0,
            Self::Medium => 600.0,
            Self::Expanded => 840.0,
            Self::Large => 1200.0,
            Self::ExtraLarge => 1600.0,
        }
    }

    /// Classifies legacy Compact/Medium/Expanded width. Panics on negative or
    /// non-finite input.
    pub fn from_width_dp_legacy(width_dp: f32) -> Self {
        assert!(width_dp.is_finite() && width_dp >= 0.0);
        if width_dp >= Self::Expanded.lower_bound_dp() {
            Self::Expanded
        } else if width_dp >= Self::Medium.lower_bound_dp() {
            Self::Medium
        } else {
            Self::Compact
        }
    }

    /// Classifies V2 width, which adds Large and ExtraLarge. Panics on negative
    /// or non-finite input.
    pub fn from_width_dp_v2(width_dp: f32) -> Self {
        assert!(width_dp.is_finite() && width_dp >= 0.0);
        if width_dp >= Self::ExtraLarge.lower_bound_dp() {
            Self::ExtraLarge
        } else if width_dp >= Self::Large.lower_bound_dp() {
            Self::Large
        } else if width_dp >= Self::Expanded.lower_bound_dp() {
            Self::Expanded
        } else if width_dp >= Self::Medium.lower_bound_dp() {
            Self::Medium
        } else {
            Self::Compact
        }
    }
}

/// Adaptive height classes; each lower bound is inclusive.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum WindowHeightSizeClass {
    Compact,
    Medium,
    Expanded,
}

impl WindowHeightSizeClass {
    pub const fn lower_bound_dp(self) -> f32 {
        match self {
            Self::Compact => 0.0,
            Self::Medium => 480.0,
            Self::Expanded => 900.0,
        }
    }

    /// Classifies available window height. Panics on negative or non-finite input.
    pub fn from_height_dp(height_dp: f32) -> Self {
        assert!(height_dp.is_finite() && height_dp >= 0.0);
        if height_dp >= Self::Expanded.lower_bound_dp() {
            Self::Expanded
        } else if height_dp >= Self::Medium.lower_bound_dp() {
            Self::Medium
        } else {
            Self::Compact
        }
    }
}

/// Independent width/height classes, not a navigation or pane-layout decision.
/// Folding posture and occluding hinges must be considered separately.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WindowSizeClass {
    pub width: WindowWidthSizeClass,
    pub height: WindowHeightSizeClass,
}

impl WindowSizeClass {
    /// Uses the five-width V2 classes by default.
    pub fn from_dp(width_dp: f32, height_dp: f32) -> Self {
        Self {
            width: WindowWidthSizeClass::from_width_dp_v2(width_dp),
            height: WindowHeightSizeClass::from_height_dp(height_dp),
        }
    }

    /// Uses the legacy three-width classes.
    pub fn from_dp_legacy(width_dp: f32, height_dp: f32) -> Self {
        Self {
            width: WindowWidthSizeClass::from_width_dp_legacy(width_dp),
            height: WindowHeightSizeClass::from_height_dp(height_dp),
        }
    }
}

/// A platform-reported hinge rectangle in window coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HingeBounds {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

/// Hinge geometry and state reported by the platform folding-feature API.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HingeInfo {
    pub bounds: HingeBounds,
    pub is_flat: bool,
    pub is_vertical: bool,
    pub is_separating: bool,
    pub is_occluding: bool,
}

/// Adaptive posture from platform folding-feature data; Material does not infer
/// posture or hardcode system insets.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Posture {
    pub is_tabletop: bool,
    pub hinges: Vec<HingeInfo>,
}

impl Posture {
    pub fn separating_vertical_hinges(&self) -> Vec<HingeBounds> {
        self.hinges
            .iter()
            .filter(|hinge| hinge.is_vertical && hinge.is_separating)
            .map(|hinge| hinge.bounds)
            .collect()
    }

    pub fn occluding_vertical_hinges(&self) -> Vec<HingeBounds> {
        self.hinges
            .iter()
            .filter(|hinge| hinge.is_vertical && hinge.is_occluding)
            .map(|hinge| hinge.bounds)
            .collect()
    }

    pub fn all_vertical_hinges(&self) -> Vec<HingeBounds> {
        self.hinges
            .iter()
            .filter(|hinge| hinge.is_vertical)
            .map(|hinge| hinge.bounds)
            .collect()
    }

    pub fn separating_horizontal_hinges(&self) -> Vec<HingeBounds> {
        self.hinges
            .iter()
            .filter(|hinge| !hinge.is_vertical && hinge.is_separating)
            .map(|hinge| hinge.bounds)
            .collect()
    }

    pub fn occluding_horizontal_hinges(&self) -> Vec<HingeBounds> {
        self.hinges
            .iter()
            .filter(|hinge| !hinge.is_vertical && hinge.is_occluding)
            .map(|hinge| hinge.bounds)
            .collect()
    }

    pub fn all_horizontal_hinges(&self) -> Vec<HingeBounds> {
        self.hinges
            .iter()
            .filter(|hinge| !hinge.is_vertical)
            .map(|hinge| hinge.bounds)
            .collect()
    }
}

/// Coefficient from AndroidX `HorizontalCenterOptically.kt`.
pub const CENTER_OPTICALLY_COEFFICIENT: f32 = 0.11;

/// Returns the logical start offset for asymmetric shape centering. Corner
/// averages and the result use the same unit; layouts apply RTL positioning.
pub fn horizontal_optical_centering_offset(avg_start_corner: f32, avg_end_corner: f32) -> f32 {
    CENTER_OPTICALLY_COEFFICIENT * (avg_start_corner - avg_end_corner)
}
