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
//!
//! [`ScrollViewport`] uses Android-style stretch by default and inherits
//! [`OverscrollPolicy`] independently of the theme's component motion scheme.

use crate::color::{ColorRole, ColorScheme, material_copy_alpha};
use rune::{Color, Cx, Easing, Provided};
use std::time::Duration;

mod binding;
pub use binding::IndicationBinding;

mod overscroll;
pub use overscroll::OverscrollPolicy;
pub use overscroll::ScrollViewport;
pub use overscroll::StretchOverscroll;
pub(crate) use overscroll::in_scroll_container;

mod press;
pub use press::{
    InteractionBatch, PressEventBatch, PressId, PressInput, PressInteraction,
    PressInteractionReceiver, PressInteractionSource, TouchPressAdapter, TouchPressCandidate,
    TouchTarget, arbitrate_touch_target,
};

mod ripple;
pub use ripple::{
    RippleCircle, RippleError, RippleFrame, RippleInteraction, RippleLayout, RippleState,
};

/// Matches the pinned Rune runtime's private radial touch threshold in points.
pub(crate) const TOUCH_SLOP: f32 = 8.0;

/// Fraction of the first drag displacement spent crossing Rune's gesture
/// threshold. `None` keeps the press pending. Mouse and pen use the platform
/// drag threshold per axis.
pub(crate) fn drag_slop_fraction(drag: &rune::Drag) -> Option<f32> {
    drag_slop_fraction_with_mouse(drag, rune::drag_out::DRAG_THRESHOLD)
}

/// Direct drags on a clickable target must use the same per-axis tolerance
/// as `El::click_slop`. Rune uses radial slop for touch in either case.
pub(crate) fn drag_slop_fraction_with_mouse(drag: &rune::Drag, mouse: f32) -> Option<f32> {
    let (distance, slop) = if drag.touch() {
        (drag.dx.hypot(drag.dy), TOUCH_SLOP)
    } else {
        (drag.dx.abs().max(drag.dy.abs()), mouse)
    };
    (distance > slop).then(|| slop / distance)
}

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

/// `LocalRippleThemeConfiguration`: selects the focus style for the whole subtree.
///
/// Override with a caller-owned `Provided<RippleThemeConfiguration>` passed to
/// `Cx::provide`, and reuse that handle across view builds. Material theme entry
/// installs an indication without resetting this independent scope.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum RippleThemeConfiguration {
    #[default]
    Opacity,
    InsetRing(InsetFocusRing),
}

impl RippleThemeConfiguration {
    pub fn current<S: 'static>(cx: &Cx<S>) -> Self {
        cx.provided::<Self>()
            .map(|value| *value)
            .unwrap_or_default()
    }
}

/// Per-ripple focus override. It only applies to the matching theme focus style.
/// Ring dimensions belong to [`RippleThemeConfiguration`]; colors belong here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RippleFocusConfiguration {
    Opacity,
    InsetRing {
        outer_stroke_color: Color,
        inner_stroke_color: Color,
    },
}

/// The alpha override retained by the pinned alpha's `RippleConfiguration` API.
/// These values replace, rather than multiply, the corresponding state tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RippleAlpha {
    pub dragged: f32,
    pub focused: f32,
    pub hovered: f32,
    pub pressed: f32,
}

impl Default for RippleAlpha {
    fn default() -> Self {
        Self {
            dragged: StateLayer::Dragged.opacity(),
            focused: StateLayer::Focused.opacity(),
            hovered: StateLayer::Hovered.opacity(),
            pressed: StateLayer::Pressed.opacity(),
        }
    }
}

/// Per-ripple overrides, independently inherited from the indication and focus theme.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RippleConfiguration {
    /// An explicit [`RippleParameters::color`] always wins over this override.
    pub color: Option<Color>,
    pub focus: Option<RippleFocusConfiguration>,
    pub ripple_alpha: Option<RippleAlpha>,
}

/// Nullable `LocalRippleConfiguration`; `None` disables all ripple indications.
///
/// Keep a `Provided<LocalRippleConfiguration>` in application state and pass it
/// to `Cx::provide`. A nested scope replaces the entire outer configuration;
/// `Some(RippleConfiguration::default())` re-enables indications inside a disabled
/// scope. An absent provider uses that same enabled default.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LocalRippleConfiguration(pub Option<RippleConfiguration>);

impl Default for LocalRippleConfiguration {
    fn default() -> Self {
        Self(Some(RippleConfiguration::default()))
    }
}

impl LocalRippleConfiguration {
    pub const DISABLED: Self = Self(None);

    pub fn current<S: 'static>(cx: &Cx<S>) -> Self {
        cx.provided::<Self>()
            .map(|value| *value)
            .unwrap_or_default()
    }
}

/// Individual ripple callsite policy. This describes behavior, not a renderer.
///
/// The component owns its stable focus-ring shape and clipping. If no shape is
/// supplied, Compose uses a rounded rectangle with `radius_dp`, or a rectangle
/// when the radius is unspecified. `bounded` only clips the opacity layers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RippleParameters {
    pub bounded: bool,
    /// `None` requests the automatic radius from [`RippleTokens::end_radius_dp`].
    pub radius_dp: Option<f32>,
    pub color: Option<Color>,
    pub enable_press_indication: bool,
    pub enable_focus_indication: bool,
    pub enable_hover_indication: bool,
    pub enable_drag_indication: bool,
}

impl Default for RippleParameters {
    fn default() -> Self {
        Self {
            bounded: RippleTokens::BOUNDED,
            radius_dp: None,
            color: None,
            enable_press_indication: true,
            enable_focus_indication: true,
            enable_hover_indication: true,
            enable_drag_indication: true,
        }
    }
}

/// Resolved focus indication; ring colors are independent of the ripple color.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ResolvedRippleFocus {
    Opacity(f32),
    InsetRing {
        geometry: InsetFocusRing,
        outer_stroke_color: Color,
        inner_stroke_color: Color,
    },
}

/// Effective policy for a future indication renderer. `None` fields disable that
/// interaction, while `Some(0.0)` retains an opacity indication with zero alpha.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResolvedRipple {
    pub bounded: bool,
    pub radius_dp: Option<f32>,
    pub color: Color,
    pub pressed_alpha: Option<f32>,
    pub focus: Option<ResolvedRippleFocus>,
    pub hovered_alpha: Option<f32>,
    pub dragged_alpha: Option<f32>,
}

impl RippleParameters {
    /// Resolves `Ripple.kt` precedence without allocating provider handles.
    ///
    /// `configuration == None` disables everything, including an explicitly
    /// colored ripple. Otherwise color is explicit, then configured, then current
    /// content color. A per-ripple focus override cannot change the theme's style.
    pub fn resolve(
        self,
        theme: RippleThemeConfiguration,
        configuration: Option<RippleConfiguration>,
        content_color: Color,
        color_scheme: &ColorScheme,
    ) -> Option<ResolvedRipple> {
        let configuration = configuration?;
        let alpha = configuration.ripple_alpha.unwrap_or_default();
        let focus = self.enable_focus_indication.then(|| match theme {
            RippleThemeConfiguration::Opacity => ResolvedRippleFocus::Opacity(alpha.focused),
            RippleThemeConfiguration::InsetRing(mut geometry) => {
                let (outer_stroke_color, inner_stroke_color) = match configuration.focus {
                    Some(RippleFocusConfiguration::InsetRing {
                        outer_stroke_color,
                        inner_stroke_color,
                    }) => (outer_stroke_color, inner_stroke_color),
                    _ => (color_scheme.secondary, color_scheme.on_secondary),
                };
                geometry.outer_stroke_inset_dp = geometry.outer_stroke_inset_dp.max(0.0);
                geometry.inner_stroke_inset_dp = geometry.inner_stroke_inset_dp.max(0.0);
                ResolvedRippleFocus::InsetRing {
                    geometry,
                    outer_stroke_color,
                    inner_stroke_color,
                }
            }
        });
        Some(ResolvedRipple {
            bounded: self.bounded,
            radius_dp: self.radius_dp,
            color: self.color.or(configuration.color).unwrap_or(content_color),
            pressed_alpha: self.enable_press_indication.then_some(alpha.pressed),
            focus,
            hovered_alpha: self.enable_hover_indication.then_some(alpha.hovered),
            dragged_alpha: self.enable_drag_indication.then_some(alpha.dragged),
        })
    }

    /// Reads the two independent ripple scopes. The caller supplies its current
    /// content color and color scheme, including any enclosing container override.
    pub fn resolve_in<S: 'static>(
        self,
        cx: &Cx<S>,
        content_color: Color,
        color_scheme: &ColorScheme,
    ) -> Option<ResolvedRipple> {
        self.resolve(
            RippleThemeConfiguration::current(cx),
            LocalRippleConfiguration::current(cx).0,
            content_color,
            color_scheme,
        )
    }
}

/// Material's `LocalIndication` contract, separate from both ripple scopes.
///
/// Keep overrides in a reusable `Provided<Indication>`. Explicit ripple callsites
/// resolve their own [`RippleParameters`]; only consumers of the inherited
/// indication consult this scope. This value does not install drawing or handlers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Indication {
    None,
    Ripple(RippleParameters),
}

impl Default for Indication {
    fn default() -> Self {
        Self::Ripple(RippleParameters::default())
    }
}

impl Indication {
    /// No Material indication is installed outside a providing scope.
    pub fn current<S: 'static>(cx: &Cx<S>) -> Option<Self> {
        cx.provided::<Self>().map(|value| *value)
    }
}

thread_local! {
    static DEFAULT_INDICATION: Provided<Indication> = Provided::new(Indication::default());
}

/// Installs MaterialTheme's default bounded ripple with stable provider identity.
/// Each theme boundary calls this, leaving the ripple configuration scopes intact.
pub fn provide_default_indication<S: 'static, R>(
    cx: &mut Cx<S>,
    build: impl FnOnce(&mut Cx<S>) -> R,
) -> R {
    DEFAULT_INDICATION.with(|indication| cx.provide(indication, build))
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

    /// Scrim paint at a clamped progress. A supplied color carries its own packed opacity.
    pub fn color_at(color_scheme: &ColorScheme, color: Option<Color>, progress: f32) -> Color {
        let color = color.map_or_else(
            || Self::container_color(color_scheme),
            |c| material_copy_alpha(c, c.a),
        );
        material_copy_alpha(color, color.a * progress.clamp(0.0, 1.0))
    }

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
