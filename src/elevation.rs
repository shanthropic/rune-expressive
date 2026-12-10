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
/// Panics on negative or non-finite elevation.
pub fn tonal_overlay_opacity(elevation_dp: f32) -> f32 {
    assert!(elevation_dp.is_finite() && elevation_dp >= 0.0);
    if elevation_dp == 0.0 {
        0.0
    } else {
        (4.5 * (elevation_dp + 1.0).ln() + 2.0) / 100.0
    }
}

/// Adds local tonal elevation to its parent's accumulated tonal elevation.
/// This total controls color overlay only; shadow elevation is separate.
pub fn accumulated_tonal_elevation(parent_dp: f32, local_dp: f32) -> f32 {
    assert!(parent_dp.is_finite() && parent_dp >= 0.0);
    assert!(local_dp.is_finite() && local_dp >= 0.0);
    parent_dp + local_dp
}

/// Projects the inputs into Compose's 8-bit sRGB, composites the tint using the
/// elevation's alpha, and converts the packed result back to Rune's linear sRGB.
/// Returns the exact surface color at zero elevation.
pub fn surface_color_at_elevation(
    surface: rune::Color,
    surface_tint: rune::Color,
    accumulated_tonal_elevation_dp: f32,
) -> rune::Color {
    let overlay_opacity = tonal_overlay_opacity(accumulated_tonal_elevation_dp);
    if accumulated_tonal_elevation_dp == 0.0 {
        return surface;
    }

    // Compose's sRGB Color constructor and component getters round-trip through an ARGB byte.
    let packed = |value: f32| f32::from((value.clamp(0.0, 1.0) * 255.0 + 0.5) as u8) / 255.0;
    let foreground_alpha = packed(overlay_opacity);
    let background_alpha = packed(surface.a);
    let remaining = 1.0 - foreground_alpha;
    let result_alpha = foreground_alpha + background_alpha * remaining;

    let composite = |foreground: f32, background: f32| {
        let foreground = packed(srgb_encode(foreground));
        let background = packed(srgb_encode(background));
        let channel = if result_alpha == 0.0 {
            0.0
        } else {
            (foreground * foreground_alpha + (background * background_alpha) * remaining)
                / result_alpha
        };
        srgb_decode(packed(channel))
    };

    rune::Color {
        r: composite(surface_tint.r, surface.r),
        g: composite(surface_tint.g, surface.g),
        b: composite(surface_tint.b, surface.b),
        a: packed(result_alpha),
    }
}
