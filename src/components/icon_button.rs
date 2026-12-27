// Copyright 2021, 2025, 2026 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Expressive icon button actions from AndroidX Material3 1.6.0-alpha03
//! `IconButton.kt` and `IconButtonDefaults.kt`, token version 41.1.19.
//!
//! Rune's hit testing follows layout. The outer button keeps a minimum 48 dp
//! target even when the scoped layout reservation is smaller. The shared button
//! adapter handles clipping and reports unsupported live ripple geometry via
//! [`RippleError`].

use rune::{Color, Cx, El, el};

use super::button::{
    ButtonDefaults, ButtonElevation, ButtonFace, ButtonInteractions, ButtonSize, ButtonSizing,
    button_direction,
};
use crate::color::{ColorScheme, ContentColor, material_copy_alpha};
use crate::interaction::RippleError;
use crate::layout::{MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP, MinimumInteractiveComponentSize};
use crate::shape::{ShapeRole, Shapes};
use crate::theme::ThemeValues;

/// Enabled and disabled container and icon colors. See [`IconButtonDefaults::colors`].
pub use super::button::ButtonColors as IconButtonColors;
/// Resting and pressed shapes, animated with the theme's default effects motion.
pub use super::button::ButtonShapes as IconButtonShapes;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IconButtonStyle {
    #[default]
    Standard,
    Filled,
    FilledTonal,
    Outlined,
}

/// Container width at a given [`ButtonSize`]. Uniform is square before clipping.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IconButtonWidthOption {
    Narrow,
    #[default]
    Uniform,
    Wide,
}

pub struct IconButtonDefaults;

impl IconButtonDefaults {
    /// Recommended icon side length in logical dp. Small icon buttons use a 24 dp icon.
    pub const fn icon_size_dp(size: ButtonSize) -> f32 {
        match size {
            ButtonSize::ExtraSmall => 20.0,
            ButtonSize::Small | ButtonSize::Medium => 24.0,
            ButtonSize::Large => 32.0,
            ButtonSize::ExtraLarge => 40.0,
        }
    }

    /// Visual `[width, height]` in logical dp, excluding the minimum touch target.
    pub const fn container_size_dp(size: ButtonSize, width: IconButtonWidthOption) -> [f32; 2] {
        use crate::layout::MeasurementToken::*;

        let [narrow, uniform, wide] = match size {
            ButtonSize::ExtraSmall => [Space50, Space75, Space125],
            ButtonSize::Small => [Space50, Space100, Space175],
            ButtonSize::Medium => [Space150, Space200, Space300],
            ButtonSize::Large => [Space200, Space400, Space600],
            ButtonSize::ExtraLarge => [Space400, Space600, Space900],
        };
        let side = match width {
            IconButtonWidthOption::Narrow => narrow,
            IconButtonWidthOption::Uniform => uniform,
            IconButtonWidthOption::Wide => wide,
        };
        [Self::icon_size_dp(size) + 2.0 * side.dp(), size.height_dp()]
    }

    /// Round and pressed shape roles match the button tokens at all five sizes.
    pub fn shapes(size: ButtonSize, shapes: &Shapes) -> IconButtonShapes {
        ButtonDefaults::shapes_for(size, shapes)
    }

    /// Square container with the same pressed shape as the round variant.
    pub fn square_shapes(size: ButtonSize, shapes: &Shapes) -> IconButtonShapes {
        let square = match size {
            ButtonSize::ExtraSmall | ButtonSize::Small => ShapeRole::Medium,
            ButtonSize::Medium => ShapeRole::Large,
            ButtonSize::Large | ButtonSize::ExtraLarge => ShapeRole::ExtraLarge,
        };
        IconButtonShapes {
            shape: shapes.get(square),
            ..Self::shapes(size, shapes)
        }
    }

    /// Standard and outlined actions inherit the nearest surface's content color.
    /// Group toggles use the scheme's vibrant colors instead.
    pub fn colors(
        style: IconButtonStyle,
        scheme: &ColorScheme,
        inherited: Color,
    ) -> IconButtonColors {
        let (container, content) = match style {
            IconButtonStyle::Standard | IconButtonStyle::Outlined => {
                return IconButtonColors {
                    container: Color::TRANSPARENT,
                    content: inherited,
                    disabled_container: Color::TRANSPARENT,
                    disabled_content: material_copy_alpha(inherited, 0.38),
                };
            }
            IconButtonStyle::Filled => (scheme.primary, scheme.on_primary),
            IconButtonStyle::FilledTonal => {
                (scheme.secondary_container, scheme.on_secondary_container)
            }
        };
        IconButtonColors {
            container,
            content,
            disabled_container: material_copy_alpha(scheme.on_surface, 0.10),
            disabled_content: material_copy_alpha(scheme.on_surface, 0.38),
        }
    }

    /// AndroidX uses the small outline width for every size and resolves its color
    /// from the enclosing content color independently of any custom icon tint.
    pub fn outlined_border(enabled: bool, inherited: Color) -> (f32, Color) {
        let color = if enabled {
            inherited
        } else {
            material_copy_alpha(inherited, 0.38)
        };
        (1.0, color)
    }
}

/// A labeled action with caller-supplied icon content. The builder receives the
/// resolved tint and preferred side length, e.g. `|tint, dp| rune::icon(glyph, dp).color(tint)`.
/// Rune primitives need explicit styling. Use `|_, _| content` for a prebuilt subtree.
#[derive(Clone)]
pub struct IconButton {
    pub style: IconButtonStyle,
    pub size: ButtonSize,
    pub width: IconButtonWidthOption,
    pub enabled: bool,
    pub colors: Option<IconButtonColors>,
    pub shapes: Option<IconButtonShapes>,
    semantic_label: String,
    border: Option<Option<(f32, Color)>>,
    group_width_dp: Option<f32>,
    group_checked: Option<bool>,
}

impl IconButton {
    /// A small, uniform standard action. The label names the outer accessible button.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            style: IconButtonStyle::Standard,
            size: ButtonSize::Small,
            width: IconButtonWidthOption::Uniform,
            enabled: true,
            colors: None,
            shapes: None,
            semantic_label: label.into(),
            border: None,
            group_width_dp: None,
            group_checked: None,
        }
    }

    pub fn standard(label: impl Into<String>) -> Self {
        Self::new(label)
    }

    pub fn filled(label: impl Into<String>) -> Self {
        Self::new(label).style(IconButtonStyle::Filled)
    }

    pub fn filled_tonal(label: impl Into<String>) -> Self {
        Self::new(label).style(IconButtonStyle::FilledTonal)
    }

    pub fn outlined(label: impl Into<String>) -> Self {
        Self::new(label).style(IconButtonStyle::Outlined)
    }

    pub fn style(mut self, style: IconButtonStyle) -> Self {
        self.style = style;
        self
    }

    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    pub fn width(mut self, width: IconButtonWidthOption) -> Self {
        self.width = width;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn colors(mut self, colors: IconButtonColors) -> Self {
        self.colors = Some(colors);
        self
    }

    pub fn shapes(mut self, shapes: IconButtonShapes) -> Self {
        self.shapes = Some(shapes);
        self
    }

    pub(super) fn in_group(
        mut self,
        width_dp: f32,
        shapes: Option<IconButtonShapes>,
        checked: Option<bool>,
    ) -> Self {
        self.group_width_dp = Some(width_dp);
        self.shapes = self.shapes.or(shapes);
        self.group_checked = checked;
        self
    }

    /// Override the outlined action's `(width_dp, color)` or pass `None` to omit it.
    pub fn border(mut self, border: Option<(f32, Color)>) -> Self {
        self.border = Some(border);
        self
    }

    /// Compact activation with hover and focus feedback. Use [`Self::view_with_interactions`]
    /// for a press ripple and shape motion.
    pub fn view<S: 'static>(
        self,
        cx: &Cx<S>,
        icon: impl FnOnce(Color, f32) -> El,
        on_press: impl Fn(&mut S) + 'static,
    ) -> Result<El, RippleError> {
        self.view_inner(cx, None, icon, on_press)
    }

    /// Retain one [`ButtonInteractions`] per action and poll it from the app hook.
    pub fn view_with_interactions<S: 'static>(
        self,
        cx: &Cx<S>,
        interactions: &ButtonInteractions,
        icon: impl FnOnce(Color, f32) -> El,
        on_press: impl Fn(&mut S) + 'static,
    ) -> Result<El, RippleError> {
        self.view_inner(cx, Some(interactions), icon, on_press)
    }

    fn view_inner<S: 'static>(
        self,
        cx: &Cx<S>,
        interactions: Option<&ButtonInteractions>,
        icon: impl FnOnce(Color, f32) -> El,
        on_press: impl Fn(&mut S) + 'static,
    ) -> Result<El, RippleError> {
        let theme = ThemeValues::current(cx);
        let inherited = ContentColor::current(cx);
        let scheme = &theme.color_scheme;
        let checked = self.group_checked == Some(true);
        let colors = if let Some(colors) = self.colors {
            colors.resolve(self.enabled)
        } else {
            // IconButtonDefaults uses the same disabled pair in both states.
            match (self.style, self.group_checked) {
                (IconButtonStyle::Standard | IconButtonStyle::Outlined, Some(_))
                    if !self.enabled =>
                {
                    (
                        Color::TRANSPARENT,
                        material_copy_alpha(scheme.on_surface, 0.38),
                    )
                }
                (IconButtonStyle::Standard | IconButtonStyle::Outlined, Some(false)) => {
                    (Color::TRANSPARENT, scheme.on_surface_variant)
                }
                (IconButtonStyle::Standard, Some(true)) => (Color::TRANSPARENT, scheme.primary),
                (IconButtonStyle::Filled, Some(false)) if self.enabled => {
                    (scheme.surface_container, scheme.on_surface_variant)
                }
                (IconButtonStyle::FilledTonal, Some(true)) if self.enabled => {
                    (scheme.secondary, scheme.on_secondary)
                }
                (IconButtonStyle::Outlined, Some(true)) => {
                    (scheme.inverse_surface, scheme.inverse_on_surface)
                }
                _ => {
                    IconButtonDefaults::colors(self.style, scheme, inherited).resolve(self.enabled)
                }
            }
        };
        let border = if self.style == IconButtonStyle::Outlined {
            self.border.unwrap_or_else(|| {
                (!checked).then(|| {
                    let outline = if self.group_checked.is_some() {
                        scheme.outline_variant
                    } else {
                        inherited
                    };
                    IconButtonDefaults::outlined_border(self.enabled, outline)
                })
            })
        } else {
            None
        };
        let mut size = IconButtonDefaults::container_size_dp(self.size, self.width);
        if let Some(width) = self.group_width_dp {
            size[0] = width;
        }
        let minimum = MinimumInteractiveComponentSize::current(cx)
            .dp()
            .max(MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP);
        let mut target = el()
            .label(self.semantic_label)
            .w_fit()
            .h_fit()
            .min_w(minimum)
            .min_h(minimum);
        if self.enabled {
            target = target.on_press(on_press);
        }
        let visual = el().size(size[0], size[1]);
        let content = icon(colors.1, IconButtonDefaults::icon_size_dp(self.size));
        ButtonFace {
            enabled: self.enabled,
            colors,
            shapes: self.shapes.unwrap_or_else(|| {
                if checked {
                    IconButtonDefaults::square_shapes(self.size, &theme.shapes)
                } else {
                    IconButtonDefaults::shapes(self.size, &theme.shapes)
                }
            }),
            elevation: ButtonElevation::default(),
            border,
            size,
            direction: button_direction(cx),
            optical: None,
            checked: self.group_checked,
            sizing: ButtonSizing::Icon,
        }
        .view(cx, interactions, target, visual, content)
    }
}
