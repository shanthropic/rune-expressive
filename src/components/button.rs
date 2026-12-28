// Copyright 2021, 2024 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Material 3 Expressive buttons from AndroidX 1.6.0-alpha03, token version 41.1.19.
//!
//! Retain one [`ButtonInteractions`] per action and poll it from the app hook.
//! The five emphasis variants share the same shape, indication and elevation
//! lifecycle with icon buttons and both parts of a split button. The compact
//! [`Button::view`] path uses only the resting shape and Rune hover and focus.
//!
//! For RTL, provide [`crate::LayoutDirection::Rtl`] with `Cx::provide` alongside
//! the Rune subtree's `El::dir`. Rune resolves element corners during layout,
//! but the physical ripple mask and optical offset need the direction at build time.
//! Shadow distances follow Material elevation. Rune's blur is an approximation
//! of the Android platform shadow. See [`crate::shape`] for clip limitations.

use rune::{Color, Cx, El, TextStyle, el, text};

use crate::color::material_copy_alpha;
use crate::elevation::Elevation;
use crate::interaction::{RippleError, RippleLayout};
use crate::layout::{MeasurementToken, MinimumInteractiveComponentSize};
use crate::shape::{Shape, ShapeOutline, ShapeRole, Shapes};
use crate::theme::{TextStyleScope, ThemeValues};
use crate::{ColorScheme, Typography, TypographyStyle};

mod face;
mod interaction;

pub(super) use face::ButtonFace;
pub(super) use face::ButtonSizing;
pub(super) use face::button_direction;
pub use interaction::ButtonInteractions;

/// The five Material button emphasis variants.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonStyle {
    #[default]
    Filled,
    FilledTonal,
    Elevated,
    Outlined,
    Text,
}

/// Expressive button size, from ButtonXSmallTokens through ButtonXLargeTokens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum ButtonSize {
    ExtraSmall,
    #[default]
    Small,
    Medium,
    Large,
    ExtraLarge,
}

impl ButtonSize {
    pub const ALL: [Self; 5] = [
        Self::ExtraSmall,
        Self::Small,
        Self::Medium,
        Self::Large,
        Self::ExtraLarge,
    ];

    pub const fn height_dp(self) -> f32 {
        match self {
            Self::ExtraSmall => 32.0,
            Self::Small => 40.0,
            Self::Medium => 56.0,
            Self::Large => 96.0,
            Self::ExtraLarge => 136.0,
        }
    }

    pub const fn horizontal_padding_dp(self) -> f32 {
        match self {
            Self::ExtraSmall => 12.0,
            Self::Small => MeasurementToken::Space200.dp(),
            Self::Medium => MeasurementToken::Space300.dp(),
            Self::Large => MeasurementToken::Space600.dp(),
            Self::ExtraLarge => MeasurementToken::Space800.dp(),
        }
    }

    pub const fn minimum_width_dp(self) -> f32 {
        ButtonDefaults::MIN_WIDTH_DP
    }

    pub const fn vertical_padding_dp(self) -> f32 {
        match self {
            Self::ExtraSmall => 6.0,
            Self::Small => 10.0,
            Self::Medium => 16.0,
            Self::Large => 32.0,
            Self::ExtraLarge => 48.0,
        }
    }

    pub const fn icon_size_dp(self) -> f32 {
        match self {
            Self::ExtraSmall | Self::Small => 20.0,
            Self::Medium => 24.0,
            Self::Large => 32.0,
            Self::ExtraLarge => 40.0,
        }
    }

    pub const fn icon_spacing_dp(self) -> f32 {
        match self {
            Self::ExtraSmall => MeasurementToken::Space50.dp(),
            Self::Small | Self::Medium => MeasurementToken::Space100.dp(),
            Self::Large => MeasurementToken::Space150.dp(),
            Self::ExtraLarge => MeasurementToken::Space200.dp(),
        }
    }

    pub const fn resting_corner_radius_dp(self) -> f32 {
        self.height_dp() * 0.5
    }

    /// Full-rounded corner radius after layout has resolved the button's measured bounds.
    pub const fn resting_corner_radius_for_size(self, size: [f32; 2]) -> f32 {
        if size[0] < size[1] {
            size[0] * 0.5
        } else {
            size[1] * 0.5
        }
    }

    /// Pressed shape radius from the size token's PressedContainerShape.
    pub const fn pressed_corner_radius_dp(self) -> f32 {
        match self {
            Self::ExtraSmall | Self::Small => 8.0,
            Self::Medium => 12.0,
            Self::Large | Self::ExtraLarge => 16.0,
        }
    }

    /// Material's default expressive-effects motion slot, before any theme override.
    pub const fn shape_motion_slot(self) -> crate::motion::MotionSpec {
        crate::motion::MotionScheme::expressive().default_effects
    }

    /// Target radius for a pressed/released shape transition.
    pub const fn corner_radius_dp(self, pressed: bool) -> f32 {
        if pressed {
            self.pressed_corner_radius_dp()
        } else {
            self.resting_corner_radius_dp()
        }
    }

    /// Builds bounded ripple geometry for a measured button size, in logical points.
    pub fn ripple_layout(self, size: [f32; 2]) -> RippleLayout {
        let radius = self.resting_corner_radius_for_size(size);
        let shape = ShapeOutline::RoundedRectangle {
            rect: [0.0, 0.0, size[0], size[1]],
            radii: [radius; 4],
        };
        RippleLayout {
            size,
            bounded_clip: Some(shape.clone()),
            focus_ring_shape: Some(shape),
        }
    }

    /// Rune-native approximation of the default expressive effects spring for host adapters.
    /// The retained button path samples the active `MotionScheme` and rebuilds the rounded shape.
    pub fn shape_motion(self) -> Option<rune::Anim> {
        self.shape_motion_slot().to_rune_approx()
    }

    pub fn label_style(self, typography: &Typography) -> TextStyle {
        self.label_typography(typography).font
    }

    pub(super) fn label_typography(self, typography: &Typography) -> TypographyStyle {
        match self {
            Self::ExtraSmall | Self::Small => typography.label_large,
            Self::Medium => typography.title_medium,
            Self::Large => typography.headline_small,
            Self::ExtraLarge => typography.headline_large,
        }
    }
}

pub(super) fn button_label<S: 'static>(
    cx: &Cx<S>,
    label: El,
    style: TypographyStyle,
    foreground: Color,
) -> El {
    TextStyleScope::current(cx)
        .merge(style.as_override())
        .apply_to(cx, label, style.font, foreground)
}

// Rune's max_lines(1) also ellipsizes horizontal overflow. Limit only hard
// breaks in a compressible row, leaving the full accessible label on the target.
pub(super) fn group_label(mut label: String) -> El {
    if let Some(end) = label.find([
        '\r', '\n', '\u{b}', '\u{c}', '\u{85}', '\u{2028}', '\u{2029}',
    ]) {
        label.truncate(end);
    }
    text(label).nowrap()
}

/// Resting and pressed shapes. The active theme supplies both by default.
/// Logical corners retain their percentage sizes until the visual is measured.
#[derive(Clone, Debug, PartialEq)]
pub struct ButtonShapes {
    pub shape: Shape,
    pub pressed_shape: Shape,
}

/// Shared ButtonDefaults from the pinned Material expressive implementation.
pub struct ButtonDefaults;

impl ButtonDefaults {
    pub const MIN_WIDTH_DP: f32 = 58.0;
    pub const MIN_HEIGHT_DP: f32 = Self::SMALL_HEIGHT_DP;
    pub const EXTRA_SMALL_HEIGHT_DP: f32 = ButtonSize::ExtraSmall.height_dp();
    pub const SMALL_HEIGHT_DP: f32 = ButtonSize::Small.height_dp();
    pub const MEDIUM_HEIGHT_DP: f32 = ButtonSize::Medium.height_dp();
    pub const LARGE_HEIGHT_DP: f32 = ButtonSize::Large.height_dp();
    pub const EXTRA_LARGE_HEIGHT_DP: f32 = ButtonSize::ExtraLarge.height_dp();
    pub const CONTENT_VERTICAL_PADDING_DP: f32 = ButtonSize::Small.vertical_padding_dp();
    pub const OUTLINED_BORDER_WIDTH_DP: f32 = 1.0;

    pub const fn minimum_interactive_size_dp() -> f32 {
        crate::layout::MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP
    }

    pub const fn content_padding_dp(size: ButtonSize) -> [f32; 2] {
        [size.horizontal_padding_dp(), size.vertical_padding_dp()]
    }

    pub const fn icon_size_dp(size: ButtonSize) -> f32 {
        size.icon_size_dp()
    }

    pub const fn icon_spacing_dp(size: ButtonSize) -> f32 {
        size.icon_spacing_dp()
    }

    /// `ButtonDefaults.shapesFor` at each of the five token heights.
    pub fn shapes_for(size: ButtonSize, shapes: &Shapes) -> ButtonShapes {
        Self::shapes_for_state(size, shapes, false)
    }

    fn shapes_for_state(size: ButtonSize, shapes: &Shapes, checked: bool) -> ButtonShapes {
        // ToggleButtonDefaults.shapesFor uses SelectedContainerShapeSquare for
        // small and ContainerShapeSquare for the other four checked sizes.
        let (pressed, selected) = match size {
            ButtonSize::ExtraSmall | ButtonSize::Small => (ShapeRole::Small, ShapeRole::Medium),
            ButtonSize::Medium => (ShapeRole::Medium, ShapeRole::Large),
            ButtonSize::Large | ButtonSize::ExtraLarge => (ShapeRole::Large, ShapeRole::ExtraLarge),
        };
        ButtonShapes {
            shape: shapes.get(if checked { selected } else { ShapeRole::Full }),
            pressed_shape: shapes.get(pressed),
        }
    }

    /// The outlined overload uses the small outline token at every size.
    pub fn border(style: ButtonStyle, enabled: bool, scheme: &ColorScheme) -> Option<(f32, Color)> {
        (style == ButtonStyle::Outlined).then(|| {
            let color = if enabled {
                scheme.outline_variant
            } else {
                material_copy_alpha(scheme.outline_variant, 0.10)
            };
            (Self::OUTLINED_BORDER_WIDTH_DP, color)
        })
    }

    /// Button elevation defaults from component token files, in logical dp.
    pub const fn elevation(style: ButtonStyle) -> ButtonElevation {
        let (resting, hovered) = match style {
            ButtonStyle::Filled | ButtonStyle::FilledTonal => {
                (Elevation::Level0, Elevation::Level1)
            }
            ButtonStyle::Elevated => (Elevation::Level1, Elevation::Level2),
            ButtonStyle::Outlined | ButtonStyle::Text => (Elevation::Level0, Elevation::Level0),
        };
        ButtonElevation {
            resting: resting.dp(),
            pressed: resting.dp(),
            focused: resting.dp(),
            hovered: hovered.dp(),
            disabled: Elevation::Level0.dp(),
        }
    }
}

/// Material button elevation targets, in logical dp.
///
/// This is token data for [`crate::elevation::AnimatedElevation`]; it does not
/// prescribe or render a Rune shadow.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ButtonElevation {
    pub resting: f32,
    pub pressed: f32,
    pub focused: f32,
    pub hovered: f32,
    pub disabled: f32,
}

impl ButtonElevation {
    /// Resolves enabled interaction precedence used by Material ButtonElevation.
    pub const fn target(self, enabled: bool, pressed: bool, focused: bool, hovered: bool) -> f32 {
        if !enabled {
            self.disabled
        } else if pressed {
            self.pressed
        } else if focused {
            self.focused
        } else if hovered {
            self.hovered
        } else {
            self.resting
        }
    }
}

/// Material button colors for enabled and disabled states.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonColors {
    pub container: Color,
    pub content: Color,
    pub disabled_container: Color,
    pub disabled_content: Color,
}

impl ButtonColors {
    pub fn for_style(style: ButtonStyle, scheme: &ColorScheme) -> Self {
        match style {
            ButtonStyle::Filled => Self {
                container: scheme.primary,
                content: scheme.on_primary,
                disabled_container: material_copy_alpha(scheme.on_surface, 0.10),
                disabled_content: material_copy_alpha(scheme.on_surface_variant, 0.38),
            },
            ButtonStyle::FilledTonal => Self {
                container: scheme.secondary_container,
                content: scheme.on_secondary_container,
                disabled_container: material_copy_alpha(scheme.on_surface, 0.12),
                disabled_content: material_copy_alpha(scheme.on_surface, 0.38),
            },
            ButtonStyle::Elevated => Self {
                container: scheme.surface_container_low,
                content: scheme.primary,
                disabled_container: material_copy_alpha(scheme.on_surface, 0.10),
                disabled_content: material_copy_alpha(scheme.on_surface_variant, 0.38),
            },
            ButtonStyle::Outlined => Self {
                container: Color::TRANSPARENT,
                content: scheme.on_surface_variant,
                disabled_container: Color::TRANSPARENT,
                disabled_content: material_copy_alpha(scheme.on_surface_variant, 0.38),
            },
            ButtonStyle::Text => Self {
                container: Color::TRANSPARENT,
                content: scheme.primary,
                disabled_container: Color::TRANSPARENT,
                disabled_content: material_copy_alpha(scheme.on_surface_variant, 0.38),
            },
        }
    }

    pub const fn resolve(self, enabled: bool) -> (Color, Color) {
        if enabled {
            (self.container, self.content)
        } else {
            (self.disabled_container, self.disabled_content)
        }
    }
}

#[derive(Clone)]
enum ButtonContent {
    Label(String),
    GroupLabel(String),
    Custom(El),
}

/// A Material button with a single activation target. Rune owns input dispatch.
#[derive(Clone)]
pub struct Button {
    pub style: ButtonStyle,
    pub size: ButtonSize,
    pub enabled: bool,
    pub colors: Option<ButtonColors>,
    pub minimum_interactive_size: bool,
    shapes: Option<ButtonShapes>,
    width_dp: Option<f32>,
    content: ButtonContent,
    semantic_label: Option<String>,
    group_checked: Option<bool>,
}

impl Default for Button {
    fn default() -> Self {
        Self {
            style: ButtonStyle::default(),
            size: ButtonSize::default(),
            enabled: true,
            colors: None,
            minimum_interactive_size: true,
            shapes: None,
            width_dp: None,
            content: ButtonContent::Label(String::new()),
            semantic_label: None,
            group_checked: None,
        }
    }
}

impl Button {
    pub fn new(label: impl Into<String>) -> Self {
        let label = label.into();
        Self {
            content: ButtonContent::Label(label.clone()),
            semantic_label: Some(label),
            ..Self::default()
        }
    }

    /// Uses an already-built, explicitly styled Rune subtree. A content-builder view can
    /// build content inside the retained button text scope.
    ///
    /// Supply a semantic label for icon-only content. When the label is omitted,
    /// retained buttons use the content's accessible words. For [`Self::view`] on
    /// the web, give the content a unique Rune key or supply an explicit label.
    pub fn with_content(content: El, semantic_label: Option<String>) -> Self {
        Self {
            content: ButtonContent::Custom(content),
            semantic_label,
            ..Self::default()
        }
    }

    pub fn content(mut self, content: El) -> Self {
        self.content = ButtonContent::Custom(content);
        self
    }

    pub fn semantic_label(mut self, label: Option<String>) -> Self {
        self.semantic_label = label;
        self
    }

    pub fn filled(label: impl Into<String>) -> Self {
        Self::new(label).style(ButtonStyle::Filled)
    }

    pub fn filled_tonal(label: impl Into<String>) -> Self {
        Self::new(label).style(ButtonStyle::FilledTonal)
    }

    pub fn elevated(label: impl Into<String>) -> Self {
        Self::new(label).style(ButtonStyle::Elevated)
    }

    pub fn outlined(label: impl Into<String>) -> Self {
        Self::new(label).style(ButtonStyle::Outlined)
    }

    pub fn text(label: impl Into<String>) -> Self {
        Self::new(label).style(ButtonStyle::Text)
    }

    pub fn style(mut self, style: ButtonStyle) -> Self {
        self.style = style;
        self
    }

    pub fn colors(mut self, colors: ButtonColors) -> Self {
        self.colors = Some(colors);
        self
    }

    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Overrides both shapes, for example for a connected group member.
    pub fn shapes(mut self, shapes: ButtonShapes) -> Self {
        self.shapes = Some(shapes);
        self
    }

    pub(super) fn in_group(mut self, shapes: Option<ButtonShapes>, checked: Option<bool>) -> Self {
        self.shapes = self.shapes.or(shapes);
        self.group_checked = checked;
        if let ButtonContent::Label(label) = self.content {
            self.semantic_label.get_or_insert_with(|| label.clone());
            self.content = ButtonContent::GroupLabel(label);
        }
        self
    }

    /// Assign an exact visual width including padding. The target still reserves
    /// its interactive minimum. Nonpositive or nonfinite values restore intrinsic sizing.
    pub fn width(mut self, width_dp: f32) -> Self {
        self.width_dp = (width_dp.is_finite() && width_dp > 0.0).then_some(width_dp);
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Respects the scoped layout reservation while keeping the semantic target at least 48 dp.
    /// Rune does not expand hit testing independently of layout; this cannot opt into an
    /// out-of-layout touch target when the scoped reservation is disabled.
    pub fn minimum_interactive_size(mut self, enabled: bool) -> Self {
        self.minimum_interactive_size = enabled;
        self
    }

    /// Builds the resting button with Rune hover and keyboard focus feedback.
    /// For custom paths this compact path paints the fill at layout size. Rune
    /// cannot apply a matching path clip, border or shadow to live children.
    pub fn view<S: 'static>(self, cx: &Cx<S>, on_press: impl Fn(&mut S) + 'static) -> El {
        self.view_inner(cx, None, on_press)
            .expect("a resting button has no fallible interaction setup")
    }

    /// Builds a button with Material indication, shape motion and elevation.
    /// Keep one [`ButtonInteractions`] per button and call [`ButtonInteractions::poll_all`]
    /// in the app poll hook. The first layout refines the initial estimate. An
    /// explicit [`ButtonInteractions::sync`] supplies measured geometry instead.
    /// Unsupported live clips return an error.
    pub fn view_with_interactions<S: 'static>(
        self,
        cx: &Cx<S>,
        interactions: &ButtonInteractions,
        on_press: impl Fn(&mut S) + 'static,
    ) -> Result<El, RippleError> {
        self.view_inner(cx, Some(interactions), on_press)
    }

    /// Builds content inside the button's retained text style and content color scope.
    pub fn view_with_content_builder<S: 'static>(
        self,
        cx: &mut Cx<S>,
        text_scope: &TextStyleScope,
        build_content: impl FnOnce(&mut Cx<S>) -> El,
        on_press: impl Fn(&mut S) + 'static,
    ) -> El {
        self.build_content(cx, text_scope, build_content)
            .view(cx, on_press)
    }

    /// Content-builder counterpart to [`Self::view_with_interactions`].
    pub fn view_with_interactions_and_content_builder<S: 'static>(
        self,
        cx: &mut Cx<S>,
        text_scope: &TextStyleScope,
        interactions: &ButtonInteractions,
        build_content: impl FnOnce(&mut Cx<S>) -> El,
        on_press: impl Fn(&mut S) + 'static,
    ) -> Result<El, RippleError> {
        self.build_content(cx, text_scope, build_content)
            .view_with_interactions(cx, interactions, on_press)
    }

    fn build_content<S: 'static>(
        self,
        cx: &mut Cx<S>,
        scope: &TextStyleScope,
        build: impl FnOnce(&mut Cx<S>) -> El,
    ) -> Self {
        let theme = ThemeValues::current(cx);
        let (_, foreground) = self.resolved_colors(&theme.color_scheme);
        let label = self.size.label_typography(&theme.typography);
        self.content(scope.provide_content_color(cx, foreground, label.as_override(), build))
    }

    fn resolved_colors(&self, scheme: &ColorScheme) -> (Color, Color) {
        if let Some(colors) = self.colors {
            return colors.resolve(self.enabled);
        }
        match (self.style, self.group_checked) {
            // ToggleButton.kt uses DisabledOutlineColor for the outlined fill
            // even when checked, and the same disabled colors for both states.
            (style, Some(_)) if !self.enabled && style != ButtonStyle::Text => {
                let container = if style == ButtonStyle::Outlined {
                    scheme.outline_variant
                } else {
                    scheme.on_surface
                };
                (
                    material_copy_alpha(container, 0.10),
                    material_copy_alpha(scheme.on_surface_variant, 0.38),
                )
            }
            (ButtonStyle::Filled, Some(false)) => {
                (scheme.surface_container, scheme.on_surface_variant)
            }
            (ButtonStyle::FilledTonal, Some(true)) => (scheme.secondary, scheme.on_secondary),
            (ButtonStyle::Elevated, Some(true)) => (scheme.primary, scheme.on_primary),
            (ButtonStyle::Outlined, Some(true)) => {
                (scheme.inverse_surface, scheme.inverse_on_surface)
            }
            _ => ButtonColors::for_style(self.style, scheme).resolve(self.enabled),
        }
    }

    fn view_inner<S: 'static>(
        self,
        cx: &Cx<S>,
        interactions: Option<&ButtonInteractions>,
        on_press: impl Fn(&mut S) + 'static,
    ) -> Result<El, RippleError> {
        let theme = ThemeValues::current(cx);
        let colors = self.resolved_colors(&theme.color_scheme);
        // Text has no toggle counterpart but still exposes the group's checked state.
        let checked_toggle = self.group_checked == Some(true) && self.style != ButtonStyle::Text;
        let mut target = el().h_fit();
        if self.enabled {
            target = target.on_press(on_press);
        }
        let minimum = if self.minimum_interactive_size {
            MinimumInteractiveComponentSize::current(cx).dp()
        } else {
            0.0
        }
        .max(ButtonDefaults::minimum_interactive_size_dp());
        let mut visual = el()
            .min_h(self.size.height_dp())
            .py(self.size.vertical_padding_dp());
        if let Some(label) = self.semantic_label.filter(|s| !s.trim().is_empty()) {
            target = target.label(label);
        } else {
            match &self.content {
                ButtonContent::Label(label) | ButtonContent::GroupLabel(label) => {
                    target = target.label(label);
                }
                ButtonContent::Custom(content) => {
                    // The web mirror skips inert children when collecting a
                    // control's name. A relation can still read their words.
                    // Rune searches the parent scope, so sibling buttons need
                    // distinct, stable keys. Keep the caller's content key.
                    if let Some(state) = interactions {
                        let key =
                            format!("material-button-label-{}", state.press_source().source_id());
                        visual = visual.key(&key);
                        target = target.labelled_by(key);
                    } else if let Some(key) = content.key_ref() {
                        target = target.labelled_by(key);
                    }
                }
            }
        }
        let padding = self.size.horizontal_padding_dp();
        let width = if let Some(width) = self.width_dp {
            target = target.w(width).min_w(minimum).min_h(minimum);
            // Leave room for at least one em when a group compresses the label.
            let em = self.size.label_style(&theme.typography).size * cx.system_text_scale();
            visual = visual.w(width).px(padding.min((width - em).max(0.0) * 0.5));
            width
        } else {
            let min_width = self.size.minimum_width_dp();
            target = target.w_fit().shrink().min_w(minimum.max(min_width));
            visual = visual.min_w(min_width).px(padding);
            let estimated_text = match &self.content {
                ButtonContent::Label(label) | ButtonContent::GroupLabel(label) => {
                    label.chars().count() as f32 * 10.0
                }
                ButtonContent::Custom(_) => 0.0,
            };
            (padding * 2.0 + estimated_text).max(min_width)
        };
        let label = |content| {
            button_label(
                cx,
                content,
                self.size.label_typography(&theme.typography),
                colors.1,
            )
        };
        let content = match self.content {
            ButtonContent::Label(value) => label(text(value).wrap_anywhere().shrink()),
            ButtonContent::GroupLabel(value) => label(group_label(value)),
            ButtonContent::Custom(content) => content,
        };
        let button = ButtonFace {
            enabled: self.enabled,
            colors,
            shapes: self.shapes.unwrap_or_else(|| {
                ButtonDefaults::shapes_for_state(self.size, &theme.shapes, checked_toggle)
            }),
            elevation: ButtonDefaults::elevation(self.style),
            // Keep a zero-width endpoint for the retained outline, including
            // when the first build is already checked.
            border: if checked_toggle && self.style == ButtonStyle::Outlined {
                Some((0.0, Color::TRANSPARENT))
            } else {
                ButtonDefaults::border(self.style, self.enabled, &theme.color_scheme)
            },
            size: [width, self.size.height_dp()],
            direction: button_direction(cx),
            optical: None,
            checked: self.group_checked,
            sizing: if self.width_dp.is_some() {
                ButtonSizing::ExactWidth
            } else {
                ButtonSizing::Intrinsic
            },
        }
        .view(cx, interactions, target, visual, content)?;
        // Keep the intrinsic target's min-height automatic in a scrolling
        // column. A zero-width sibling reserves space for compact faces
        // without allowing a wrapped label to shrink to the touch minimum.
        Ok(
            if self.width_dp.is_none() && self.size.height_dp() < minimum {
                button.child(el().size(0.0, minimum).inert().a11y_hidden())
            } else {
                button
            },
        )
    }
}
