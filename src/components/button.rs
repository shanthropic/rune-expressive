// Copyright 2021 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Material 3 Expressive buttons from AndroidX 1.6.0-alpha03, token version 41.1.19.

use rune::{Color, Cx, El, Spring, TextStyle, el, text};

use crate::color::material_copy_alpha;
use crate::interaction::RippleError;
use crate::interaction::{RippleLayout, StateLayer};
use crate::shape::ShapeOutline;
use crate::theme::TextStyleScope;
use crate::typography::TextStyleOverride;
use crate::{ColorScheme, Typography, TypographyStyle};

mod interaction;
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
            Self::Small => 16.0,
            Self::Medium => 24.0,
            Self::Large => 48.0,
            Self::ExtraLarge => 64.0,
        }
    }

    pub const fn minimum_width_dp(self) -> f32 {
        58.0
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
            Self::ExtraSmall => 4.0,
            Self::Small | Self::Medium => 8.0,
            Self::Large => 12.0,
            Self::ExtraLarge => 16.0,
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
        match self {
            Self::ExtraSmall | Self::Small => typography.label_large.font,
            Self::Medium => typography.title_medium.font,
            Self::Large => typography.headline_small.font,
            Self::ExtraLarge => typography.headline_large.font,
        }
    }

    fn label_typography(self, typography: &Typography) -> TypographyStyle {
        match self {
            Self::ExtraSmall | Self::Small => typography.label_large,
            Self::Medium => typography.title_medium,
            Self::Large => typography.headline_small,
            Self::ExtraLarge => typography.headline_large,
        }
    }
}

/// Shared ButtonDefaults from the pinned Material expressive implementation.
pub struct ButtonDefaults;

impl ButtonDefaults {
    pub const MIN_WIDTH_DP: f32 = 58.0;
    pub const MIN_HEIGHT_DP: f32 = 40.0;
    pub const SMALL_HEIGHT_DP: f32 = 40.0;
    pub const MEDIUM_HEIGHT_DP: f32 = 56.0;
    pub const LARGE_HEIGHT_DP: f32 = 96.0;
    pub const EXTRA_LARGE_HEIGHT_DP: f32 = 136.0;
    pub const CONTENT_VERTICAL_PADDING_DP: f32 = 8.0;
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

    /// Button elevation defaults from component token files, in logical dp.
    pub const fn elevation(style: ButtonStyle) -> ButtonElevation {
        match style {
            ButtonStyle::Filled | ButtonStyle::FilledTonal => ButtonElevation {
                resting: 0.0,
                pressed: 0.0,
                focused: 0.0,
                hovered: 1.0,
                disabled: 0.0,
            },
            ButtonStyle::Elevated => ButtonElevation {
                resting: 1.0,
                pressed: 1.0,
                focused: 1.0,
                hovered: 3.0,
                disabled: 0.0,
            },
            ButtonStyle::Outlined | ButtonStyle::Text => ButtonElevation {
                resting: 0.0,
                pressed: 0.0,
                focused: 0.0,
                hovered: 0.0,
                disabled: 0.0,
            },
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

/// A single-line Material button. Use Rune's [`El::on_press`] on the returned element
/// or [`Self::view`] to attach activation. Input dispatch and click semantics remain Rune-owned.
#[derive(Clone)]
pub struct Button {
    pub style: ButtonStyle,
    pub size: ButtonSize,
    pub enabled: bool,
    pub colors: Option<ButtonColors>,
    pub minimum_interactive_size: bool,
    content: El,
    semantic_label: Option<String>,
    label_chars: Option<usize>,
    apply_label_style: bool,
}

impl Default for Button {
    fn default() -> Self {
        Self {
            style: ButtonStyle::default(),
            size: ButtonSize::default(),
            enabled: true,
            colors: None,
            minimum_interactive_size: true,
            content: text(String::new()),
            semantic_label: None,
            label_chars: None,
            apply_label_style: true,
        }
    }
}

impl Button {
    pub fn new(label: impl Into<String>) -> Self {
        let label = label.into();
        Self {
            enabled: true,
            minimum_interactive_size: true,
            content: text(label.clone()),
            semantic_label: Some(label.clone()),
            label_chars: Some(label.chars().count()),
            ..Self::default()
        }
    }

    /// Uses an already-built, explicitly styled Rune subtree. Its descendants do not inherit
    /// button text style or content color retroactively; use a content-builder view to build
    /// content inside the retained button text scope.
    pub fn with_content(content: El, semantic_label: Option<String>) -> Self {
        Self {
            enabled: true,
            minimum_interactive_size: true,
            content,
            semantic_label,
            label_chars: None,
            apply_label_style: false,
            ..Self::default()
        }
    }

    pub fn content(mut self, content: El) -> Self {
        self.content = content;
        self.label_chars = None;
        self.apply_label_style = false;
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

    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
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

    /// Builds a button from active theme providers without a press ripple. This compact path
    /// keeps Rune's built-in hover/focus indication; use retained interactions for Material's
    /// ripple and shape motion.
    pub fn view<S: 'static>(self, cx: &Cx<S>, on_press: impl Fn(&mut S) + 'static) -> El {
        let content = self.content.clone();
        let apply_label_style = self.apply_label_style;
        let radius = self.size.resting_corner_radius_dp();
        self.view_inner(cx, on_press, None, content, apply_label_style, radius)
    }

    /// Builds a button with retained ripple observation and hover/focus indication.
    ///
    /// Poll `interactions` from the app hook. Ordinary labels get a safe default geometry
    /// automatically; call `ButtonInteractions::sync` first for custom content or exact measured
    /// clips.
    /// Ordinary pointer/touch down and activation release are wired automatically; use the
    /// explicit press APIs only for custom gesture or cancellation paths.
    /// The overlay is appended above content. Unsupported live path clips return an error.
    /// Keep one interaction value per button in app state and poll them with
    /// [`ButtonInteractions::poll_all`] from the app poll hook.
    pub fn view_with_interactions<S: 'static>(
        self,
        cx: &Cx<S>,
        interactions: &ButtonInteractions,
        on_press: impl Fn(&mut S) + 'static,
    ) -> Result<El, RippleError> {
        let scheme = cx
            .provided::<ColorScheme>()
            .map_or_else(ColorScheme::light, |value| *value);
        let colors = self
            .colors
            .unwrap_or_else(|| ButtonColors::for_style(self.style, &scheme));
        let (_, foreground) = colors.resolve(self.enabled);
        let configuration = self
            .enabled
            .then(|| {
                crate::interaction::RippleParameters::default().resolve_in(cx, foreground, &scheme)
            })
            .flatten();
        interactions.ensure_default_layout(
            cx,
            self.size,
            configuration,
            self.default_visual_width(),
        )?;
        let radius = interactions.sync_button(cx, self.size, self.enabled)?;
        let overlay = interactions.overlay()?;
        let content = self.content.clone();
        let apply_label_style = self.apply_label_style;
        Ok(self.view_inner(
            cx,
            on_press,
            Some((interactions, overlay)),
            content,
            apply_label_style,
            radius,
        ))
    }

    /// Builds button content inside the component's retained text-style and content-color scope.
    ///
    /// Use this when content contains multiple text elements or explicit text-style overrides;
    /// the builder can apply `MaterialExpressiveTheme::apply_text_style` while the button's label
    /// style and content color are active. Retain `text_scope` per boundary.
    pub fn view_with_content_builder<S: 'static>(
        self,
        cx: &mut Cx<S>,
        text_scope: &TextStyleScope,
        build_content: impl FnOnce(&mut Cx<S>) -> El,
        on_press: impl Fn(&mut S) + 'static,
    ) -> El {
        self.view_with_content_builder_inner(cx, text_scope, None, build_content, on_press)
            .expect("button without interactions cannot fail to build")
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
        self.view_with_content_builder_inner(
            cx,
            text_scope,
            Some(interactions),
            build_content,
            on_press,
        )
    }

    fn view_with_content_builder_inner<S: 'static>(
        self,
        cx: &mut Cx<S>,
        text_scope: &TextStyleScope,
        interactions: Option<&ButtonInteractions>,
        build_content: impl FnOnce(&mut Cx<S>) -> El,
        on_press: impl Fn(&mut S) + 'static,
    ) -> Result<El, RippleError> {
        if let Some(interactions) = interactions {
            let scheme = cx
                .provided::<ColorScheme>()
                .map_or_else(ColorScheme::light, |value| *value);
            let colors = self
                .colors
                .unwrap_or_else(|| ButtonColors::for_style(self.style, &scheme));
            let (_, foreground) = colors.resolve(self.enabled);
            let configuration = self
                .enabled
                .then(|| {
                    crate::interaction::RippleParameters::default()
                        .resolve_in(cx, foreground, &scheme)
                })
                .flatten();
            interactions.ensure_default_layout(
                cx,
                self.size,
                configuration,
                self.default_visual_width(),
            )?;
        }
        let radius = if let Some(interactions) = interactions {
            interactions.sync_button(cx, self.size, self.enabled)?
        } else {
            self.size.resting_corner_radius_dp()
        };
        let overlay = interactions.map(ButtonInteractions::overlay).transpose()?;
        let scheme = cx
            .provided::<ColorScheme>()
            .map_or_else(ColorScheme::light, |value| *value);
        let colors = self
            .colors
            .unwrap_or_else(|| ButtonColors::for_style(self.style, &scheme));
        let (_, foreground) = colors.resolve(self.enabled);
        let typography = cx
            .provided::<Typography>()
            .map_or_else(Typography::default, |value| *value);
        let label_style = self.size.label_typography(&typography).as_override();
        Ok(
            text_scope.provide_content_color(cx, foreground, label_style, |cx| {
                let content = build_content(cx);
                self.view_inner(
                    cx,
                    on_press,
                    interactions.zip(overlay),
                    content,
                    false,
                    radius,
                )
            }),
        )
    }

    fn view_inner<S: 'static>(
        self,
        cx: &Cx<S>,
        on_press: impl Fn(&mut S) + 'static,
        interactions: Option<(&ButtonInteractions, El)>,
        content: El,
        apply_label_style: bool,
        corner_radius: f32,
    ) -> El {
        let scheme = cx
            .provided::<ColorScheme>()
            .map_or_else(ColorScheme::light, |v| *v);
        let typography = cx
            .provided::<Typography>()
            .map_or_else(Typography::default, |v| *v);
        let colors = self
            .colors
            .unwrap_or_else(|| ButtonColors::for_style(self.style, &scheme));
        let (container, foreground) = colors.resolve(self.enabled);
        let border = (self.style == ButtonStyle::Outlined).then(|| {
            if self.enabled {
                scheme.outline_variant
            } else {
                material_copy_alpha(scheme.outline_variant, 0.10)
            }
        });
        let mut target = el().role("button");
        if let Some(label) = self.semantic_label {
            target = target.label(label);
        }
        target = target
            .disabled(!self.enabled)
            .focusable(self.enabled)
            .press_on_return()
            .on_press(on_press)
            .min_w(self.size.minimum_width_dp())
            .min_h(if self.minimum_interactive_size {
                crate::layout::MinimumInteractiveComponentSize::current(cx)
                    .dp()
                    .max(ButtonDefaults::minimum_interactive_size_dp())
            } else {
                ButtonDefaults::minimum_interactive_size_dp()
            })
            .center();
        let label_style = self.size.label_typography(&typography);
        let content = if apply_label_style {
            TextStyleScope::current(cx)
                .merge(label_style.as_override())
                .merge(TextStyleOverride {
                    color: Some(foreground),
                    ..TextStyleOverride::default()
                })
                .apply_to(cx, content, label_style.font, foreground)
        } else {
            content
        };
        let state_layer =
            material_state_layer(container, foreground, StateLayer::Hovered.opacity());
        let mut visual = el()
            .min_h(self.size.height_dp())
            .min_w(self.size.minimum_width_dp())
            .px(self.size.horizontal_padding_dp())
            .py(self.size.vertical_padding_dp())
            .center()
            .radius(corner_radius)
            .clip_rounded(corner_radius)
            .motion(Spring::NONE)
            .fill(container)
            .child(content);
        if interactions.is_none() {
            if self.enabled {
                target = target.hover_group_pointer();
                visual = visual.group_fill(state_layer);
            }
            visual = visual.focus_highlight(material_copy_alpha(
                foreground,
                StateLayer::Focused.opacity(),
            ));
        }
        if let Some(color) = border {
            visual = visual.border(ButtonDefaults::OUTLINED_BORDER_WIDTH_DP, color);
        }
        if let Some((interactions, overlay)) = interactions {
            visual = visual.child(overlay);
            target = interactions.attach::<S>(target, self.enabled);
        }
        target.child(visual)
    }

    fn default_visual_width(&self) -> f32 {
        self.label_chars
            .map_or(self.size.minimum_width_dp(), |chars| {
                (self.size.horizontal_padding_dp() * 2.0 + chars as f32 * 10.0)
                    .max(self.size.minimum_width_dp())
            })
    }
}

fn material_state_layer(container: Color, content: Color, opacity: f32) -> Color {
    let foreground = material_copy_alpha(content, opacity);
    let alpha = foreground.a + container.a * (1.0 - foreground.a);
    if alpha == 0.0 {
        return Color::TRANSPARENT;
    }
    let over = |front: f32, back: f32| {
        (front * foreground.a + back * container.a * (1.0 - foreground.a)) / alpha
    };
    Color {
        r: over(foreground.r, container.r),
        g: over(foreground.g, container.g),
        b: over(foreground.b, container.b),
        a: alpha,
    }
}
