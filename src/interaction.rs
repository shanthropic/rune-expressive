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

//! Shared interaction foundations from AndroidX Material3 1.6.0-alpha03,
//! commit `eb1a68925b0b9759246783c594a7533e600dbc8c`.
//!
//! Sources: `StateLayerTokens.kt`, Material3 `Ripple.kt`, the common ripple
//! implementation, and `MaterialTheme.kt`. These values do not assign component
//! colors, selected containers, disabled containers, or elevation changes.
//! Selection is a persistent component state, not an additional state layer.

use crate::color::{ColorRole, ColorScheme, material_copy_alpha};
use rune::{Color, Easing};
use std::time::Duration;

/// `StateLayerTokens.DisabledOpacity`, applied to disabled content, not a layer.
pub const DISABLED_CONTENT_OPACITY: f32 = 0.38;

/// Opacity tokens shared by Material state layers and press ripples.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StateLayer {
    Hovered,
    Focused,
    Pressed,
    Dragged,
}

impl StateLayer {
    /// The layer's source color comes from the component's content or state token.
    /// Compose chooses the newest eligible hover, focus, or drag interaction;
    /// it does not add their opacities. Press is drawn as a ripple.
    pub const fn opacity(self) -> f32 {
        match self {
            Self::Hovered => 0.08,
            Self::Focused => 0.10,
            Self::Pressed => 0.10,
            Self::Dragged => 0.16,
        }
    }
}

/// Shared focus indication choices from `RippleDefaults`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FocusIndicator {
    /// Compose's default: the component's content color at 10% opacity.
    #[default]
    StateLayer,
    /// Optional two-stroke focus indication; replaces the focus opacity layer.
    InsetRing,
}

/// Material draws content, then the ripple, state layer, and optional inset focus ring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RippleDrawLayer {
    Content,
    Ripple,
    StateLayer,
    FocusRing,
}

impl RippleDrawLayer {
    pub const DRAW_ORDER: [Self; 4] = [
        Self::Content,
        Self::Ripple,
        Self::StateLayer,
        Self::FocusRing,
    ];
}

/// Geometry for `RippleDefaults.InsetFocusRingThemeConfiguration`.
///
/// Draw the inner stroke first in `on_secondary`, then the outer in `secondary`.
/// The component supplies its shape. Focusing uses the scheme's fast spatial
/// spring; unfocusing uses its fast effects spring.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InsetFocusRing {
    pub outer_stroke_inset_dp: f32,
    pub outer_stroke_width_dp: f32,
    pub inner_stroke_inset_dp: f32,
    pub inner_stroke_width_dp: f32,
}

impl Default for InsetFocusRing {
    fn default() -> Self {
        Self {
            outer_stroke_inset_dp: 0.0,
            outer_stroke_width_dp: 2.0,
            inner_stroke_inset_dp: 1.0,
            inner_stroke_width_dp: 3.0,
        }
    }
}

/// Default common ripple geometry and timings; Android uses a platform renderer.
///
/// Bounded ripples start at the press position, move toward the layout center,
/// and are clipped to the target bounds/shape. Unbounded ripples start centered.
/// These are shared indication defaults, not Expressive motion-scheme springs.
pub struct RippleTokens;

impl RippleTokens {
    pub const BOUNDED: bool = true;
    /// Radius is 30% of the largest dimension, making its diameter 60%.
    pub const START_RADIUS_FRACTION: f32 = 0.3;
    /// Added to half the layout diagonal for bounded ripples; add zero if unbounded.
    pub const BOUNDED_EXTRA_RADIUS_DP: f32 = 10.0;
    pub const FADE_IN_DURATION: Duration = Duration::from_millis(75);
    pub const RADIUS_DURATION: Duration = Duration::from_millis(225);
    pub const FADE_OUT_DURATION: Duration = Duration::from_millis(150);
    pub const FADE_EASING: Easing = Easing::Linear;
    pub const RADIUS_EASING: Easing = Easing::cubic(0.4, 0.0, 0.2, 1.0);
    pub const CENTER_EASING: Easing = Easing::Linear;

    /// Hover in/out and focus out use 15ms with linear easing.
    pub const STATE_LAYER_DURATION: Duration = Duration::from_millis(15);
    /// Focus and drag in use 45ms with linear easing.
    pub const FOCUS_DRAG_IN_DURATION: Duration = Duration::from_millis(45);
    pub const DRAG_OUT_DURATION: Duration = Duration::from_millis(150);
    pub const STATE_LAYER_EASING: Easing = Easing::Linear;

    /// Start radius in dp when layout dimensions are supplied in dp.
    pub fn start_radius_dp(width_dp: f32, height_dp: f32) -> f32 {
        assert!(width_dp.is_finite() && width_dp >= 0.0);
        assert!(height_dp.is_finite() && height_dp >= 0.0);
        width_dp.max(height_dp) * Self::START_RADIUS_FRACTION
    }

    /// End radius in dp; bounded ripples extend 10dp past the half diagonal.
    pub fn end_radius_dp(width_dp: f32, height_dp: f32, bounded: bool) -> f32 {
        assert!(width_dp.is_finite() && width_dp >= 0.0);
        assert!(height_dp.is_finite() && height_dp >= 0.0);
        width_dp.hypot(height_dp) * 0.5
            + if bounded {
                Self::BOUNDED_EXTRA_RADIUS_DP
            } else {
                0.0
            }
    }
}

/// Shared scrim token from `ScrimTokens.kt`; components provide its semantic color.
pub struct ScrimTokens;

impl ScrimTokens {
    pub const CONTAINER_COLOR: ColorRole = ColorRole::Scrim;
    pub const CONTAINER_OPACITY: f32 = 0.32;

    pub fn container_color(color_scheme: &ColorScheme) -> Color {
        material_copy_alpha(
            color_scheme.color(Self::CONTAINER_COLOR),
            Self::CONTAINER_OPACITY,
        )
    }
}

/// `MaterialTheme.TextSelectionBackgroundOpacity`; independent of selected controls.
pub const TEXT_SELECTION_BACKGROUND_OPACITY: f32 = 0.4;

/// Shared text-selection colors from `MaterialTheme.rememberTextSelectionColors`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextSelectionColors {
    pub handle: Color,
    pub background: Color,
}

impl TextSelectionColors {
    pub fn from_primary(primary: Color) -> Self {
        Self {
            handle: primary,
            background: material_copy_alpha(primary, TEXT_SELECTION_BACKGROUND_OPACITY),
        }
    }
}
