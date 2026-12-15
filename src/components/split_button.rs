// Copyright 2024-2025 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Expressive split buttons from AndroidX Material3 1.6.0-alpha03 `SplitButton.kt`,
//! token version 41.1.19. Rune mirrors row order, padding and logical corners in RTL.
//! Provide [`crate::LayoutDirection`] alongside `El::dir` for the ripple and optical offset.

use rune::{Cx, El, GridTrack, el, row, text};

use super::button::{
    ButtonColors, ButtonDefaults, ButtonElevation, ButtonFace, ButtonInteractions, ButtonShapes,
    ButtonSize, ButtonSizing, ButtonStyle, button_direction, button_label,
};
use crate::interaction::RippleError;
use crate::layout::{MeasurementToken, MinimumInteractiveComponentSize};
use crate::shape::{CornerBasedShape, CornerSize, CornerTreatment, OpticalCentering};
use crate::theme::ThemeValues;

/// Geometry shared by filled, tonal, elevated and outlined split buttons.
pub struct SplitButtonDefaults;

impl SplitButtonDefaults {
    pub const SPACING_DP: f32 = MeasurementToken::Space25.dp();
    pub const MIN_WIDTH_DP: f32 = 48.0;

    /// Start and end padding in logical dp. Neither action adds vertical content padding.
    pub const fn leading_padding_dp(size: ButtonSize) -> [f32; 2] {
        use MeasurementToken::*;
        match size {
            ButtonSize::ExtraSmall => [Space150.dp(), Space125.dp()],
            ButtonSize::Small => [Space200.dp(), Space150.dp()],
            ButtonSize::Medium => [Space300.dp(); 2],
            ButtonSize::Large => [Space600.dp(); 2],
            ButtonSize::ExtraLarge => [Space800.dp(); 2],
        }
    }

    /// Equal start and end padding, also the limits for optical centering.
    pub const fn trailing_padding_dp(size: ButtonSize) -> f32 {
        match size {
            ButtonSize::ExtraSmall | ButtonSize::Small => 13.0,
            ButtonSize::Medium => 15.0,
            ButtonSize::Large => 29.0,
            ButtonSize::ExtraLarge => 43.0,
        }
    }

    pub const fn leading_icon_size_dp(size: ButtonSize) -> f32 {
        size.icon_size_dp()
    }

    pub const fn trailing_icon_size_dp(size: ButtonSize) -> f32 {
        match size {
            ButtonSize::ExtraSmall | ButtonSize::Small => 22.0,
            ButtonSize::Medium => 26.0,
            ButtonSize::Large => 38.0,
            ButtonSize::ExtraLarge => 50.0,
        }
    }

    // ShapeDefaults.CornerFull is 100%. The checked CircleShape uses 50% instead.
    const OUTER: CornerBasedShape = CornerBasedShape {
        corners: [const { CornerSize::FULL }; 4],
        treatment: CornerTreatment::Rounded,
    };

    fn inner_corners(size: ButtonSize) -> [CornerSize; 2] {
        match size {
            ButtonSize::ExtraSmall => [CornerSize::EXTRA_SMALL, CornerSize::SMALL],
            ButtonSize::Small | ButtonSize::Medium => [CornerSize::EXTRA_SMALL, CornerSize::MEDIUM],
            ButtonSize::Large => [CornerSize::SMALL, CornerSize::LARGE_INCREASED],
            ButtonSize::ExtraLarge => [CornerSize::MEDIUM, CornerSize::LARGE_INCREASED],
        }
    }

    pub fn leading_shapes(size: ButtonSize) -> ButtonShapes {
        let [rest, pressed] = Self::inner_corners(size);
        ButtonShapes {
            shape: Self::OUTER.start_with(rest).as_shape(),
            pressed_shape: Self::OUTER.start_with(pressed).as_shape(),
        }
    }

    /// Press takes precedence over the caller's checked state.
    pub fn trailing_shapes(size: ButtonSize, checked: bool) -> ButtonShapes {
        let [rest, pressed] = Self::inner_corners(size);
        ButtonShapes {
            shape: if checked {
                CornerBasedShape::FULL.as_shape()
            } else {
                Self::OUTER.end_with(rest).as_shape()
            },
            pressed_shape: Self::OUTER.end_with(pressed).as_shape(),
        }
    }
}

enum Segment {
    Leading,
    Trailing(Option<bool>),
}

/// One independently enabled action. The label names its target even with icon-only content.
#[derive(Clone)]
pub struct SplitButtonAction {
    pub label: String,
    pub enabled: bool,
    pub colors: Option<ButtonColors>,
    pub elevation: Option<ButtonElevation>,
    pub content: Option<El>,
}

impl SplitButtonAction {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            enabled: true,
            colors: None,
            elevation: None,
            content: None,
        }
    }

    /// Replaces the visible text with caller-styled content, retaining the accessible label.
    pub fn content(mut self, content: El) -> Self {
        self.content = Some(content);
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    fn view<S: 'static>(
        self,
        cx: &Cx<S>,
        style: ButtonStyle,
        size: ButtonSize,
        segment: Segment,
        interactions: Option<&ButtonInteractions>,
        on_press: impl Fn(&mut S) + 'static,
    ) -> Result<El, RippleError> {
        let theme = ThemeValues::current(cx);
        let scheme = &theme.color_scheme;
        let colors = self
            .colors
            .unwrap_or_else(|| ButtonColors::for_style(style, scheme))
            .resolve(self.enabled);
        let height = size.height_dp();
        let mut target = el().label(self.label.clone());
        if self.enabled {
            target = target.on_press(on_press);
        }
        let visual = el().self_stretch();
        let (shapes, [start, end], icon_size, optical) = match segment {
            Segment::Leading => (
                SplitButtonDefaults::leading_shapes(size),
                SplitButtonDefaults::leading_padding_dp(size),
                SplitButtonDefaults::leading_icon_size_dp(size),
                None,
            ),
            Segment::Trailing(checked) => {
                let padding = SplitButtonDefaults::trailing_padding_dp(size);
                (
                    SplitButtonDefaults::trailing_shapes(size, checked.unwrap_or(false)),
                    [padding; 2],
                    SplitButtonDefaults::trailing_icon_size_dp(size),
                    Some(OpticalCentering {
                        max_start_dp: padding,
                        max_end_dp: padding,
                    }),
                )
            }
        };
        let (content, width) = if let Some(content) = self.content {
            (content, icon_size)
        } else {
            let label_style = size.label_typography(&theme.typography);
            let width = self.label.chars().count() as f32 * label_style.font.size * 0.6;
            let label = button_label(
                cx,
                text(self.label).wrap_anywhere().shrink(),
                label_style,
                colors.1,
            );
            (label, width)
        };
        // The content supplies the preferred minima. Both clips still follow
        // the space assigned to them, even under tighter constraints.
        let content = row()
            .center()
            .shrink()
            .min_w(SplitButtonDefaults::MIN_WIDTH_DP)
            .min_h(height)
            .pl(start)
            .pr(end)
            .child(content);
        let button = ButtonFace {
            enabled: self.enabled,
            colors,
            shapes,
            elevation: self
                .elevation
                .unwrap_or_else(|| ButtonDefaults::elevation(style)),
            border: ButtonDefaults::border(style, self.enabled, scheme),
            size: [
                (start + width + end).max(SplitButtonDefaults::MIN_WIDTH_DP),
                height,
            ],
            direction: button_direction(cx),
            sizing: ButtonSizing::Split,
            optical,
            checked: match segment {
                Segment::Leading => None,
                Segment::Trailing(checked) => checked,
            },
        }
        .view(cx, interactions, target, visual, content)?;
        // Rune shares a width deficit proportionally. Give the trailing action
        // only a float-rounding share until the leading width reaches zero.
        Ok(match segment {
            Segment::Leading => button.shrink_by(f32::EPSILON.recip()),
            Segment::Trailing(_) => button.shrink(),
        })
    }
}

impl From<&str> for SplitButtonAction {
    fn from(label: &str) -> Self {
        Self::new(label)
    }
}

impl From<String> for SplitButtonAction {
    fn from(label: String) -> Self {
        Self::new(label)
    }
}

/// Two button targets sharing one minimum-size reservation. Pass a string for a text action
/// or a [`SplitButtonAction`] for an icon, a custom row, or a disabled action.
///
/// Rune stretches both faces to the taller content. Flex shrink weights approximate
/// Compose's trailing-first measurement. In tight widths the leading hit target
/// follows the remaining width, which can be less than 48 dp.
///
/// The pair reserves extra touch space around compact faces. Rune cannot distinguish
/// that space from a caller-specified height. To stretch compact faces to a forced
/// height, use `.h(height).items_stretch()` on the returned element.
#[derive(Clone)]
pub struct SplitButtonLayout {
    pub leading: SplitButtonAction,
    pub trailing: SplitButtonAction,
    pub size: ButtonSize,
    pub spacing_dp: f32,
    pub trailing_checked: Option<bool>,
    style: ButtonStyle,
}

impl SplitButtonLayout {
    /// A filled split button with a plain trailing action.
    pub fn new(
        leading: impl Into<SplitButtonAction>,
        trailing: impl Into<SplitButtonAction>,
    ) -> Self {
        Self {
            leading: leading.into(),
            trailing: trailing.into(),
            size: ButtonSize::Small,
            spacing_dp: SplitButtonDefaults::SPACING_DP,
            trailing_checked: None,
            style: ButtonStyle::Filled,
        }
    }

    pub fn filled_tonal(mut self) -> Self {
        self.style = ButtonStyle::FilledTonal;
        self
    }

    pub fn elevated(mut self) -> Self {
        self.style = ButtonStyle::Elevated;
        self
    }

    pub fn outlined(mut self) -> Self {
        self.style = ButtonStyle::Outlined;
        self
    }

    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    pub fn spacing(mut self, spacing_dp: f32) -> Self {
        self.spacing_dp = spacing_dp;
        self
    }

    /// Makes the trailing action a toggle. Its press callback updates caller-owned state.
    /// With [`Self::view_with_interactions`], selection changes morph the trailing
    /// corners using the theme's default effects motion. A held press takes precedence.
    pub fn trailing_checked(mut self, checked: bool) -> Self {
        self.trailing_checked = Some(checked);
        self
    }

    /// Builds both actions without retained ripples or corner motion.
    pub fn view<S: 'static>(
        self,
        cx: &Cx<S>,
        on_leading: impl Fn(&mut S) + 'static,
        on_trailing: impl Fn(&mut S) + 'static,
    ) -> Result<El, RippleError> {
        self.view_inner(cx, [None, None], on_leading, on_trailing)
    }

    /// Retain separate sources for the two actions and poll both with
    /// [`ButtonInteractions::poll_all`] from the app poll hook.
    pub fn view_with_interactions<S: 'static>(
        self,
        cx: &Cx<S>,
        leading: &ButtonInteractions,
        trailing: &ButtonInteractions,
        on_leading: impl Fn(&mut S) + 'static,
        on_trailing: impl Fn(&mut S) + 'static,
    ) -> Result<El, RippleError> {
        self.view_inner(cx, [Some(leading), Some(trailing)], on_leading, on_trailing)
    }

    fn view_inner<S: 'static>(
        self,
        cx: &Cx<S>,
        [leading, trailing]: [Option<&ButtonInteractions>; 2],
        on_leading: impl Fn(&mut S) + 'static,
        on_trailing: impl Fn(&mut S) + 'static,
    ) -> Result<El, RippleError> {
        let minimum = MinimumInteractiveComponentSize::current(cx)
            .dp()
            .max(ButtonDefaults::minimum_interactive_size_dp());
        let leading = self.leading.view(
            cx,
            self.style,
            self.size,
            Segment::Leading,
            leading,
            on_leading,
        )?;
        let trailing = self.trailing.view(
            cx,
            self.style,
            self.size,
            Segment::Trailing(self.trailing_checked),
            trailing,
            on_trailing,
        )?;
        let spacing = if self.spacing_dp.is_finite() {
            self.spacing_dp.max(0.0)
        } else {
            SplitButtonDefaults::SPACING_DP
        };
        // Let a forced height constrain both clips while preserving the touch
        // minimum for tall sizes. Compact sizes reserve the difference below.
        let buttons = row()
            .items_stretch()
            .min_h(self.size.height_dp().min(minimum))
            .gap(spacing)
            .child(leading)
            .child(trailing);
        // One flexible track keeps the natural width when unbounded, but lets
        // the row fit below the sum of the two content minima in a narrow column.
        let faces = el()
            .grid_columns(&[GridTrack::new(0.0, 1.0)])
            .shrink()
            .child(buttons);
        let mut layout = el()
            .w_fit()
            .h_fit()
            .shrink()
            .min_w(minimum)
            .justify_center()
            .child(faces);
        // Leave min-height automatic so horizontal shrink cannot collapse a
        // scrolling column's rows below their wrapped height. A zero-width
        // sibling reserves any extra touch space without stretching the faces.
        if self.size.height_dp() < minimum {
            layout = layout
                .items_center()
                .child(el().size(0.0, minimum).inert().a11y_hidden());
        }
        Ok(layout)
    }
}
