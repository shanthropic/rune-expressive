// Copyright 2024 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Controlled Expressive toggle buttons from AndroidX Material3 1.6.0-alpha03,
//! `ToggleButton.kt` and button tokens 41.1.19.
//!
//! Keep one [`ButtonInteractions`] per action and call its `poll_button` from
//! the app poll hook. Press takes precedence over checked; both transitions use
//! `FastSpatial`. The outlined stroke uses `FastSpatial` for width and
//! `DefaultEffects` for color. The surrounding theme supplies the motion scheme.
//! When replacing a standalone action, change the returned element's Rune key.
//! Clearing the interactions only resets feedback; a held press still belongs
//! to the original Rune path.
//!
//! Rune's hit testing follows layout, so even compact visuals reserve at least
//! 48 dp for the outer checkbox. Native clipping and shadow limits are described
//! in [`crate::shape`]. As for regular buttons, provide a [`crate::shape::LayoutDirection`]
//! matching the Rune subtree for physical ripple masks in RTL.

use rune::{Color, Cx, El, el, row, text};

use super::button::{
    ButtonColors, ButtonDefaults, ButtonElevation, ButtonFace, ButtonInteractions, ButtonShapes,
    ButtonSize, ButtonSizing, ButtonStyle, button_direction, button_label, group_label,
};
use super::button_group::fit_vertical_corners;
use crate::color::{ColorScheme, material_copy_alpha};
use crate::interaction::{DISABLED_CONTENT_OPACITY, RippleError};
use crate::layout::MinimumInteractiveComponentSize;
use crate::shape::{Shape, ShapeRole, Shapes};
use crate::theme::ThemeValues;

/// Toggle buttons share all five size tokens with regular buttons.
pub use super::button::ButtonSize as ToggleButtonSize;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToggleButtonStyle {
    #[default]
    Filled,
    Elevated,
    FilledTonal,
    Outlined,
}

impl ToggleButtonStyle {
    const fn button_style(self) -> ButtonStyle {
        match self {
            Self::Filled => ButtonStyle::Filled,
            Self::Elevated => ButtonStyle::Elevated,
            Self::FilledTonal => ButtonStyle::FilledTonal,
            Self::Outlined => ButtonStyle::Outlined,
        }
    }
}

/// A single pressed shape is shared by both selection states.
#[derive(Clone, Debug, PartialEq)]
pub struct ToggleButtonShapes {
    pub shape: Shape,
    pub pressed_shape: Shape,
    pub checked_shape: Shape,
}

impl ToggleButtonShapes {
    pub fn resolve(self, checked: bool) -> ButtonShapes {
        ButtonShapes {
            shape: if checked {
                self.checked_shape
            } else {
                self.shape
            },
            pressed_shape: self.pressed_shape,
        }
    }
}

/// Checked and unchecked buttons use the same two disabled colors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToggleButtonColors {
    pub unchecked: ButtonColors,
    pub checked_container: Color,
    pub checked_content: Color,
}

impl ToggleButtonColors {
    pub fn resolve(self, checked: bool) -> ButtonColors {
        if checked {
            ButtonColors {
                container: self.checked_container,
                content: self.checked_content,
                ..self.unchecked
            }
        } else {
            self.unchecked
        }
    }
}

pub struct ToggleButtonDefaults;

impl ToggleButtonDefaults {
    pub const SIZE: ButtonSize = ButtonSize::Small;

    /// Small uses SelectedContainerShapeSquare; the other sizes use ContainerShapeSquare.
    pub fn shapes_for(size: ButtonSize, shapes: &Shapes) -> ToggleButtonShapes {
        let base = ButtonDefaults::shapes_for(size, shapes);
        ToggleButtonShapes {
            shape: base.shape,
            pressed_shape: base.pressed_shape,
            checked_shape: shapes.get(match size {
                ButtonSize::ExtraSmall | ButtonSize::Small => ShapeRole::Medium,
                ButtonSize::Medium => ShapeRole::Large,
                ButtonSize::Large | ButtonSize::ExtraLarge => ShapeRole::ExtraLarge,
            }),
        }
    }

    pub fn colors(style: ToggleButtonStyle, scheme: &ColorScheme) -> ToggleButtonColors {
        let (container, content, checked_container, checked_content) = match style {
            ToggleButtonStyle::Filled => (
                scheme.surface_container,
                scheme.on_surface_variant,
                scheme.primary,
                scheme.on_primary,
            ),
            ToggleButtonStyle::Elevated => (
                scheme.surface_container_low,
                scheme.primary,
                scheme.primary,
                scheme.on_primary,
            ),
            ToggleButtonStyle::FilledTonal => (
                scheme.secondary_container,
                scheme.on_secondary_container,
                scheme.secondary,
                scheme.on_secondary,
            ),
            ToggleButtonStyle::Outlined => (
                Color::TRANSPARENT,
                scheme.on_surface_variant,
                scheme.inverse_surface,
                scheme.inverse_on_surface,
            ),
        };
        // The outlined toggle uses DisabledOutlineColor for its disabled fill, too.
        let disabled = if style == ToggleButtonStyle::Outlined {
            scheme.outline_variant
        } else {
            scheme.on_surface
        };
        ToggleButtonColors {
            unchecked: ButtonColors {
                container,
                content,
                disabled_container: material_copy_alpha(disabled, 0.10),
                disabled_content: material_copy_alpha(
                    scheme.on_surface_variant,
                    DISABLED_CONTENT_OPACITY,
                ),
            },
            checked_container,
            checked_content,
        }
    }

    pub const fn elevation(style: ToggleButtonStyle) -> ButtonElevation {
        ButtonDefaults::elevation(style.button_style())
    }

    pub fn border(
        style: ToggleButtonStyle,
        enabled: bool,
        checked: bool,
        scheme: &ColorScheme,
    ) -> Option<(f32, Color)> {
        if checked {
            None
        } else {
            ButtonDefaults::border(style.button_style(), enabled, scheme)
        }
    }
}

/// One labeled checkbox. Activation requests the inverse of the supplied value;
/// the caller decides whether to apply it on the next build.
pub struct ToggleButton<'a> {
    pub style: ToggleButtonStyle,
    pub checked: bool,
    pub enabled: bool,
    pub size: ButtonSize,
    pub shapes: Option<ToggleButtonShapes>,
    pub colors: Option<ToggleButtonColors>,
    label: String,
    icon: Option<Box<dyn FnOnce(Color, f32) -> El + 'a>>,
    content: Option<El>,
    elevation: Option<ButtonElevation>,
    border: Option<Option<(f32, Color)>>,
    width_dp: Option<f32>,
}

pub(super) enum ToggleLayout {
    Standalone,
    Row(Option<ButtonShapes>),
    Column { frame: Shape, stacked: bool },
}

impl<'a> ToggleButton<'a> {
    pub fn new(label: impl Into<String>, checked: bool) -> Self {
        Self {
            style: ToggleButtonStyle::Filled,
            checked,
            enabled: true,
            size: ToggleButtonDefaults::SIZE,
            shapes: None,
            colors: None,
            label: label.into(),
            icon: None,
            content: None,
            elevation: None,
            border: None,
            width_dp: None,
        }
    }

    pub fn filled(label: impl Into<String>, checked: bool) -> Self {
        Self::new(label, checked)
    }

    pub fn elevated(label: impl Into<String>, checked: bool) -> Self {
        Self::new(label, checked).style(ToggleButtonStyle::Elevated)
    }

    pub fn filled_tonal(label: impl Into<String>, checked: bool) -> Self {
        Self::new(label, checked).style(ToggleButtonStyle::FilledTonal)
    }

    pub fn outlined(label: impl Into<String>, checked: bool) -> Self {
        Self::new(label, checked).style(ToggleButtonStyle::Outlined)
    }

    pub fn style(mut self, style: ToggleButtonStyle) -> Self {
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

    pub fn shapes(mut self, shapes: ToggleButtonShapes) -> Self {
        self.shapes = Some(shapes);
        self
    }

    pub fn colors(mut self, colors: ToggleButtonColors) -> Self {
        self.colors = Some(colors);
        self
    }

    pub fn elevation(mut self, elevation: ButtonElevation) -> Self {
        self.elevation = Some(elevation);
        self
    }

    /// Override the current state's solid stroke, or remove it with `None`.
    pub fn border(mut self, border: Option<(f32, Color)>) -> Self {
        self.border = Some(border);
        self
    }

    /// Set a fixed visual width in dp. The outer target retains its minimum size.
    pub fn width(mut self, width_dp: f32) -> Self {
        self.width_dp = (width_dp.is_finite() && width_dp > 0.0).then_some(width_dp);
        self
    }

    /// Decorative leading icon. The builder receives the resolved tint and side in dp.
    pub fn icon(mut self, build: impl FnOnce(Color, f32) -> El + 'a) -> Self {
        self.icon = Some(Box::new(build));
        self
    }

    /// Replace the visible label with explicitly styled content. The original
    /// label still names the checkbox; the content has no separate hit target.
    pub fn content(mut self, content: El) -> Self {
        self.content = Some(content);
        self
    }

    /// Compact activation with hover and focus feedback, without press motion.
    pub fn view<S: 'static>(
        self,
        cx: &Cx<S>,
        on_change: impl Fn(&mut S, bool) + 'static,
    ) -> Result<El, RippleError> {
        self.view_inner(cx, None, ToggleLayout::Standalone, on_change)
    }

    /// Retain the interactions across builds for ripple, elevation, outline and corner motion.
    pub fn view_with_interactions<S: 'static>(
        self,
        cx: &Cx<S>,
        interactions: &ButtonInteractions,
        on_change: impl Fn(&mut S, bool) + 'static,
    ) -> Result<El, RippleError> {
        self.view_inner(cx, Some(interactions), ToggleLayout::Standalone, on_change)
    }

    pub(super) fn view_inner<S: 'static>(
        self,
        cx: &Cx<S>,
        interactions: Option<&ButtonInteractions>,
        layout: ToggleLayout,
        on_change: impl Fn(&mut S, bool) + 'static,
    ) -> Result<El, RippleError> {
        let theme = ThemeValues::current(cx);
        let scheme = &theme.color_scheme;
        let checked = self.checked;
        let colors = self
            .colors
            .unwrap_or_else(|| ToggleButtonDefaults::colors(self.style, scheme))
            .resolve(checked)
            .resolve(self.enabled);
        let single_line = matches!(layout, ToggleLayout::Row(_));
        let stacked = matches!(layout, ToggleLayout::Column { stacked: true, .. });
        let border = self.border.unwrap_or_else(|| {
            ToggleButtonDefaults::border(self.style, self.enabled, checked, scheme)
        });
        let minimum = MinimumInteractiveComponentSize::current(cx)
            .dp()
            .max(ButtonDefaults::minimum_interactive_size_dp());
        let mut target = el().h_fit().min_w(minimum).label(&self.label);
        if self.enabled {
            target = target.on_press(move |s: &mut S| on_change(s, !checked));
        }
        let typography = self.size.label_typography(&theme.typography);
        let [padding, vertical] = ButtonDefaults::content_padding_dp(self.size);
        let height = self.size.height_dp();
        let icon_width = if self.icon.is_some() {
            self.size.icon_size_dp() + self.size.icon_spacing_dp()
        } else {
            0.0
        };
        let mut visual = el().min_h(height).py(vertical);
        // ToggleButton's row has only a minimum height. It does not inherit
        // the ordinary button's 58 dp minimum visual width.
        let width = if let Some(width) = self.width_dp {
            target = target.w(width);
            let em = typography.font.size * cx.system_text_scale();
            visual = visual
                .w(width)
                .px(padding.min((width - em - icon_width).max(0.0) * 0.5));
            width
        } else {
            target = if matches!(layout, ToggleLayout::Column { .. }) {
                target.w_fit().max_w_full()
            } else {
                target.w_fit().shrink()
            };
            visual = visual.px(padding);
            padding * 2.0 + icon_width + self.label.chars().count() as f32 * 10.0
        };
        let exact_width = self.width_dp.is_some();
        let mut reserve = minimum;
        let sizing = if stacked {
            let sizing = ButtonSizing::Stacked { exact_width };
            // 1 dp above and 7 dp below even a wrapped face. The next target
            // starts 6 dp before this one ends, leaving 1 dp of clear space.
            let extra = ButtonDefaults::minimum_interactive_size_dp()
                - ToggleButtonDefaults::SIZE.height_dp();
            let shift = sizing.center_offset_y();
            target = target.pt(extra * 0.5 + shift).pb(extra * 0.5 - shift);
            reserve -= extra;
            sizing
        } else if exact_width {
            ButtonSizing::ExactWidth
        } else {
            ButtonSizing::Intrinsic
        };
        let size = [width, height];
        let shapes = match layout {
            ToggleLayout::Column { frame, .. } => {
                let bounds =
                    interactions.map_or(size, |state| state.visual_size(size, exact_width));
                let frame = fit_vertical_corners(&frame, bounds, cx.env().scale)?;
                ButtonShapes {
                    shape: frame.clone(),
                    pressed_shape: frame,
                }
            }
            ToggleLayout::Row(Some(shapes)) if self.shapes.is_none() => shapes,
            _ => self
                .shapes
                .unwrap_or_else(|| ToggleButtonDefaults::shapes_for(self.size, &theme.shapes))
                .resolve(checked),
        };
        let mut content = self.content.unwrap_or_else(|| {
            let label = if single_line {
                group_label(self.label)
            } else {
                text(self.label).wrap_anywhere().shrink()
            };
            button_label(cx, label, typography, colors.1)
        });
        if let Some(icon) = self.icon {
            let side = self.size.icon_size_dp();
            content = row()
                .shrink()
                .items_center()
                .gap(self.size.icon_spacing_dp())
                .child(
                    el().size(side, side)
                        .center()
                        .child(icon(colors.1, side))
                        .a11y_hidden(),
                )
                .child(content);
        }
        let face = ButtonFace {
            enabled: self.enabled,
            colors,
            shapes,
            elevation: self
                .elevation
                .unwrap_or_else(|| ToggleButtonDefaults::elevation(self.style)),
            // Keep an invisible endpoint for both directions of border motion.
            border: if interactions.is_some() {
                Some(border.unwrap_or((0.0, Color::TRANSPARENT)))
            } else {
                border.filter(|(dp, _)| *dp > 0.0)
            },
            size,
            direction: button_direction(cx),
            optical: None,
            checked: Some(checked),
            sizing,
        }
        .view(cx, interactions, target, visual, content)?;
        // Keep min-height automatic for multiline labels, even at a fixed width.
        Ok(if height < reserve {
            face.child(el().size(0.0, reserve).inert().a11y_hidden())
        } else {
            face
        })
    }
}
