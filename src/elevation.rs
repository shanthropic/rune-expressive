// Copyright 2021 The Android Open Source Project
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

//! Shared elevation levels from AndroidX Material3 1.6.0-alpha03,
//! commit `eb1a68925b0b9759246783c594a7533e600dbc8c`.
//!
//! `ElevationTokens.kt` defines distances, not shadow blur/offset recipes.
//! Components choose their own resting and interaction elevations. Tonal overlay
//! opacity follows `ColorScheme.surfaceColorAtElevation`; surface-container color
//! roles remain independent of shadow elevation.

use rune::color::{srgb_decode, srgb_encode};
use rune::{Color, Cx};

use crate::color::{packed_channel, same_material_color};
use crate::theme::ThemeValues;

mod interaction;
pub use interaction::AnimatedElevation;

/// Accumulated tonal elevation in dp, scoped with `Provided<AbsoluteTonalElevation>`.
/// A surface adds its local elevation; changing themes preserves the total.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AbsoluteTonalElevation(pub f32);

impl AbsoluteTonalElevation {
    /// The inherited total, or zero outside a surface scope.
    /// Negative and non-finite values are treated as zero.
    pub fn current<S: 'static>(cx: &Cx<S>) -> f32 {
        valid_elevation(cx.provided::<Self>().map_or(0.0, |value| value.0))
    }
}

/// Independent overlay policy, scoped with `Provided<TonalElevationEnabled>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TonalElevationEnabled(pub bool);

impl Default for TonalElevationEnabled {
    fn default() -> Self {
        Self(true)
    }
}

impl TonalElevationEnabled {
    pub fn current<S: 'static>(cx: &Cx<S>) -> bool {
        cx.provided::<Self>().is_none_or(|value| value.0)
    }
}

/// Applies an overlay only when enabled and `color` matches the current `surface` role.
/// In-gamut colors compare as packed sRGB8 including alpha. Extended values compare exactly.
/// The supplied elevation is the accumulated total, not the local surface elevation.
pub fn apply_tonal_elevation<S: 'static>(cx: &Cx<S>, color: Color, elevation_dp: f32) -> Color {
    let scheme = ThemeValues::current(cx).color_scheme;
    if TonalElevationEnabled::current(cx) && same_material_color(color, scheme.surface) {
        scheme.surface_color_at_elevation(elevation_dp)
    } else {
        color
    }
}

/// The six shared elevation tokens, in logical dp.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Elevation {
    #[default]
    Level0,
    Level1,
    Level2,
    Level3,
    Level4,
    Level5,
}

impl Elevation {
    pub const ALL: [Self; 6] = [
        Self::Level0,
        Self::Level1,
        Self::Level2,
        Self::Level3,
        Self::Level4,
        Self::Level5,
    ];

    pub const fn dp(self) -> f32 {
        match self {
            Self::Level0 => 0.0,
            Self::Level1 => 1.0,
            Self::Level2 => 3.0,
            Self::Level3 => 6.0,
            Self::Level4 => 8.0,
            Self::Level5 => 12.0,
        }
    }
}

/// Calculated opacity of `surface_tint` before Compose packs it into an sRGB color.
///
/// Parent and child tonal elevations are added before this calculation. A zero
/// elevation leaves the surface unchanged. The caller composites the tint and
/// decides which surfaces receive tonal elevation, as Compose's `Surface` does.
/// Negative or non-finite elevation is treated as zero.
pub fn tonal_overlay_opacity(elevation_dp: f32) -> f32 {
    let elevation_dp = valid_elevation(elevation_dp);
    if elevation_dp == 0.0 {
        0.0
    } else {
        (4.5 * (elevation_dp + 1.0).ln() + 2.0) / 100.0
    }
}

/// Adds local tonal elevation to its parent's accumulated tonal elevation.
/// This total controls color overlay only; shadow elevation is separate.
/// AndroidX adds signed dp directly. This adapter defensively treats each negative or
/// non-finite input as zero and saturates overflow at the largest finite value.
pub fn accumulated_tonal_elevation(parent_dp: f32, local_dp: f32) -> f32 {
    (valid_elevation(parent_dp) + valid_elevation(local_dp)).min(f32::MAX)
}

fn valid_elevation(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

/// Projects the inputs into Compose's 8-bit sRGB, composites the tint using the
/// elevation's alpha, and converts the packed result back to Rune's linear sRGB.
/// Returns the exact surface color at zero or invalid elevation.
pub fn surface_color_at_elevation(
    surface: rune::Color,
    surface_tint: rune::Color,
    accumulated_tonal_elevation_dp: f32,
) -> rune::Color {
    let overlay_opacity = tonal_overlay_opacity(accumulated_tonal_elevation_dp);
    if overlay_opacity == 0.0 {
        return surface;
    }

    let foreground_alpha = packed_channel(overlay_opacity);
    let background_alpha = packed_channel(surface.a);
    let remaining = 1.0 - foreground_alpha;
    let result_alpha = foreground_alpha + background_alpha * remaining;

    let composite = |foreground: f32, background: f32| {
        let foreground = packed_channel(srgb_encode(foreground));
        let background = packed_channel(srgb_encode(background));
        let channel = if result_alpha == 0.0 {
            0.0
        } else {
            (foreground * foreground_alpha + (background * background_alpha) * remaining)
                / result_alpha
        };
        srgb_decode(packed_channel(channel))
    };

    rune::Color {
        r: composite(surface_tint.r, surface.r),
        g: composite(surface_tint.g, surface.g),
        b: composite(surface_tint.b, surface.b),
        a: packed_channel(result_alpha),
    }
}
