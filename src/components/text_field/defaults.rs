// Copyright 2022 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! `TextFieldDefaults.kt` tonal palettes, AndroidX Material3 1.6.0-alpha03.

use rune::Color;

use crate::color::{ColorScheme, material_copy_alpha};
use crate::interaction::DISABLED_CONTENT_OPACITY;
use crate::shape::{CornerBasedShape, CornerSize, CornerTreatment, Shapes};

/// Geometry shared by the two tonal treatments and their secure counterparts.
pub struct TextFieldDefaults;

impl TextFieldDefaults {
    pub const MIN_WIDTH_DP: f32 = 280.0;
    pub const MIN_HEIGHT_DP: f32 = 56.0;
    pub const ICON_SIZE_DP: f32 = 24.0;
    pub const PADDING_DP: f32 = 16.0;
    pub const LABELED_VERTICAL_PADDING_DP: f32 = 8.0;
    pub const AFFIX_GAP_DP: f32 = 2.0;
    pub const SUPPORTING_TOP_PADDING_DP: f32 = 4.0;
    pub const CONNECTED_GAP_DP: f32 = 2.0;
    pub const CONNECTED_OUTER_CORNER_DP: f32 = 12.0;
    pub const CONNECTED_INNER_CORNER_DP: f32 = 4.0;

    pub fn rounded_shape(shapes: &Shapes) -> CornerBasedShape {
        shapes.medium.clone()
    }

    /// Adjacent containers meet only where no supporting row separates them.
    pub fn connected_shape(join_above: bool, join_below: bool) -> CornerBasedShape {
        let radius = |joined| {
            CornerSize::Dp(if joined {
                Self::CONNECTED_INNER_CORNER_DP
            } else {
                Self::CONNECTED_OUTER_CORNER_DP
            })
        };
        CornerBasedShape {
            corners: [
                radius(join_above),
                radius(join_above),
                radius(join_below),
                radius(join_below),
            ],
            treatment: CornerTreatment::Rounded,
        }
    }

    pub fn tonal_colors(scheme: &ColorScheme) -> TextFieldColors {
        let variant = scheme.on_surface_variant;
        let disabled = |color| material_copy_alpha(color, DISABLED_CONTENT_OPACITY);
        let unfocused = TextFieldPalette {
            container: scheme.surface_container,
            border: Color::TRANSPARENT,
            input: scheme.on_surface,
            cursor: scheme.primary,
            label: variant,
            leading_icon: variant,
            trailing_icon: variant,
            supporting: scheme.on_background,
            placeholder: variant,
            prefix: variant,
            suffix: variant,
        };
        TextFieldColors {
            unfocused,
            focused: TextFieldPalette {
                input: scheme.on_background,
                prefix: scheme.on_background,
                suffix: scheme.on_background,
                ..unfocused
            },
            disabled: TextFieldPalette {
                container: disabled(scheme.surface_container),
                input: disabled(scheme.on_surface),
                label: disabled(variant),
                leading_icon: disabled(variant),
                trailing_icon: disabled(variant),
                supporting: disabled(scheme.on_background),
                placeholder: disabled(variant),
                prefix: disabled(variant),
                suffix: disabled(variant),
                ..unfocused
            },
            error: TextFieldPalette {
                container: scheme.error_container,
                input: scheme.on_background,
                cursor: scheme.error,
                label: scheme.error,
                trailing_icon: scheme.error,
                supporting: scheme.error,
                ..unfocused
            },
            selection: None,
        }
    }
}

/// The outlined overload uses the same inside padding and label layout.
pub struct OutlinedTextFieldDefaults;

impl OutlinedTextFieldDefaults {
    pub const MIN_WIDTH_DP: f32 = TextFieldDefaults::MIN_WIDTH_DP;
    pub const MIN_HEIGHT_DP: f32 = TextFieldDefaults::MIN_HEIGHT_DP;
    pub const UNFOCUSED_BORDER_DP: f32 = 1.0;
    // The Container overload supplies 2 dp even though the token table says 3.
    pub const FOCUSED_BORDER_DP: f32 = 2.0;

    pub fn rounded_shape(shapes: &Shapes) -> CornerBasedShape {
        shapes.medium.clone()
    }

    pub fn tonal_colors(scheme: &ColorScheme) -> TextFieldColors {
        let mut colors = TextFieldDefaults::tonal_colors(scheme);
        for palette in [
            &mut colors.focused,
            &mut colors.unfocused,
            &mut colors.disabled,
            &mut colors.error,
        ] {
            palette.container = Color::TRANSPARENT;
            palette.border = scheme.outline_variant;
        }
        colors.error.border = scheme.error;
        colors
    }
}

/// Slot colors for a single resolved state. Filled fields ignore `border`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextFieldPalette {
    pub container: Color,
    pub border: Color,
    pub input: Color,
    pub cursor: Color,
    pub label: Color,
    pub leading_icon: Color,
    pub trailing_icon: Color,
    pub supporting: Color,
    pub placeholder: Color,
    pub prefix: Color,
    pub suffix: Color,
}

/// Override individual slots on the matching defaults object's `tonal_colors`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextFieldColors {
    pub unfocused: TextFieldPalette,
    pub focused: TextFieldPalette,
    pub disabled: TextFieldPalette,
    pub error: TextFieldPalette,
    /// `None` inherits the theme's selection background.
    pub selection: Option<Color>,
}

impl TextFieldColors {
    pub fn resolve(&self, enabled: bool, is_error: bool, focused: bool) -> TextFieldPalette {
        match (enabled, is_error, focused) {
            (false, _, _) => self.disabled,
            (_, true, _) => self.error,
            (_, _, true) => self.focused,
            _ => self.unfocused,
        }
    }
}
