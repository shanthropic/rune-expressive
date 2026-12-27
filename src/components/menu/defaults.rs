// Copyright 2022, 2025 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Vertical menu defaults from AndroidX Material3 1.6.0-alpha03 `Menu.kt` and
//! `MenuDefaults.kt` at `eb1a68925b0b9759246783c594a7533e600dbc8c`.
//! Segmented, standard and vibrant menu tokens use version 24.1.2; the shared
//! menu, list, shape and elevation tokens use 41.1.19.

use rune::{Color, Cx};

use crate::color::{ColorScheme, material_copy_alpha};
use crate::elevation::Elevation;
use crate::interaction::DISABLED_CONTENT_OPACITY;
use crate::layout::MeasurementToken;
use crate::shape::{CornerBasedShape, CornerSize, CornerTreatment, Shape};
use crate::theme::ThemeValues;

/// Vertical menu geometry and theme defaults. Precision-pointer sizing is off
/// by default in the pinned implementation.
pub struct MenuDefaults;

impl MenuDefaults {
    pub const GROUP_SPACING_DP: f32 = MeasurementToken::Space25.dp();
    pub const GROUP_VERTICAL_PADDING_DP: f32 = MeasurementToken::Space25.dp();
    pub const TONAL_ELEVATION_DP: f32 = Elevation::Level0.dp();
    pub const SHADOW_ELEVATION_DP: f32 = Elevation::Level2.dp();

    /// Preferred row dimensions inside the outer item padding.
    pub const ITEM_MIN_WIDTH_DP: f32 = 112.0;
    pub const ITEM_MAX_WIDTH_DP: f32 = 280.0;
    pub const ITEM_MIN_HEIGHT_DP: f32 = 44.0;
    pub const LEADING_ICON_SIZE_DP: f32 = MeasurementToken::Space250.dp();
    pub const TRAILING_ICON_SIZE_DP: f32 = MeasurementToken::Space250.dp();
    pub const LEADING_SPACING_DP: f32 = MeasurementToken::Space100.dp();
    pub const TRAILING_SPACING_DP: f32 = MeasurementToken::Space100.dp();

    /// Content padding inside the action, checkable or selectable surface.
    pub const ITEM_HORIZONTAL_PADDING_DP: f32 = MeasurementToken::Space150.dp();
    pub const ITEM_VERTICAL_PADDING_DP: f32 = MeasurementToken::Space150.dp();
    /// Inset the item surface from each side of its group.
    pub const ITEM_OUTER_HORIZONTAL_PADDING_DP: f32 = MeasurementToken::Space50.dp();
    /// Additional space above and below the surface when supporting text is present.
    pub const ITEM_WITH_SUPPORTING_TEXT_OUTER_VERTICAL_PADDING_DP: f32 =
        MeasurementToken::Space25.dp();

    pub const GROUP_LABEL_MIN_HEIGHT_DP: f32 = MeasurementToken::Space400.dp();
    pub const GROUP_LABEL_START_PADDING_DP: f32 = MeasurementToken::Space150.dp();
    pub const GROUP_LABEL_END_PADDING_DP: f32 = MeasurementToken::Space50.dp();
    pub const DIVIDER_HORIZONTAL_PADDING_DP: f32 = MeasurementToken::Space150.dp();
    pub const DIVIDER_VERTICAL_PADDING_DP: f32 = MeasurementToken::Space25.dp();

    /// Resolve the group at zero-based `index` among `count` groups in a popup.
    /// A single group uses the theme's large shape.
    pub fn group_shape<S: 'static>(cx: &Cx<S>, index: usize, count: usize) -> MenuGroupShapes {
        let shapes = ThemeValues::current(cx).shapes;
        let shape = if count == 1 {
            shapes.large.as_shape()
        } else if index == 0 {
            rounded(CornerSize::LARGE, CornerSize::SMALL)
        } else if count.checked_sub(1) == Some(index) {
            rounded(CornerSize::SMALL, CornerSize::LARGE)
        } else {
            shapes.small.as_shape()
        };
        MenuGroupShapes {
            shape,
            inactive_shape: shapes.small.as_shape(),
        }
    }

    /// Resolve the item at zero-based `index` among `count` items in its group.
    /// A single item shares the middle item's extra-small shape.
    pub fn item_shape<S: 'static>(cx: &Cx<S>, index: usize, count: usize) -> MenuItemShapes {
        let shapes = ThemeValues::current(cx).shapes;
        let shape = if count != 1 && index == 0 {
            rounded(CornerSize::MEDIUM, CornerSize::EXTRA_SMALL)
        } else if count != 1 && count.checked_sub(1) == Some(index) {
            rounded(CornerSize::EXTRA_SMALL, CornerSize::MEDIUM)
        } else {
            shapes.extra_small.as_shape()
        };
        MenuItemShapes {
            shape,
            selected_shape: shapes.medium.as_shape(),
        }
    }

    pub fn group_standard_container_color<S: 'static>(cx: &Cx<S>) -> Color {
        ThemeValues::current(cx).color_scheme.surface_container_low
    }

    pub fn group_vibrant_container_color<S: 'static>(cx: &Cx<S>) -> Color {
        ThemeValues::current(cx).color_scheme.tertiary_container
    }

    /// Standard actions use list content colors over a transparent surface.
    pub fn item_colors<S: 'static>(cx: &Cx<S>) -> MenuItemColors {
        let scheme = ThemeValues::current(cx).color_scheme;
        MenuItemColors::from_enabled(MenuItemPalette::standard(&scheme, Color::TRANSPARENT))
    }

    /// Vibrant actions retain the group's tertiary container in both states.
    pub fn item_vibrant_colors<S: 'static>(cx: &Cx<S>) -> MenuItemColors {
        let scheme = ThemeValues::current(cx).color_scheme;
        MenuItemColors::from_enabled(MenuItemPalette::vibrant(&scheme))
    }

    /// Standard checkable and selectable items use a tertiary container when selected.
    pub fn selectable_item_colors<S: 'static>(cx: &Cx<S>) -> SelectableMenuItemColors {
        let scheme = ThemeValues::current(cx).color_scheme;
        let unselected = MenuItemPalette::standard(&scheme, scheme.surface_container_low);
        SelectableMenuItemColors {
            unselected,
            selected: MenuItemPalette::vibrant(&scheme),
            disabled: unselected.disabled(),
        }
    }

    /// Vibrant checkable and selectable items use tertiary when selected.
    pub fn selectable_item_vibrant_colors<S: 'static>(cx: &Cx<S>) -> SelectableMenuItemColors {
        let scheme = ThemeValues::current(cx).color_scheme;
        let unselected = MenuItemPalette::vibrant(&scheme);
        SelectableMenuItemColors {
            unselected,
            selected: MenuItemPalette::uniform(scheme.tertiary, scheme.on_tertiary),
            disabled: unselected.disabled(),
        }
    }
}

// MenuDefaults builds the first and last shapes from raw corner values even
// when the theme overrides the corresponding semantic shape roles.
fn rounded(top: CornerSize, bottom: CornerSize) -> Shape {
    Shape::CornerBased(CornerBasedShape {
        corners: [top.clone(), top, bottom.clone(), bottom],
        treatment: CornerTreatment::Rounded,
    })
}

/// Group outline before and during hover, and after the pointer leaves.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuGroupShapes {
    pub shape: Shape,
    pub inactive_shape: Shape,
}

/// Resting and selected (or checked) item outlines. Selection determines the
/// shape even when the item is disabled.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuItemShapes {
    pub shape: Shape,
    pub selected_shape: Shape,
}

/// Resolved colors for one state. The label and supporting text share `text`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuItemPalette {
    pub container: Color,
    pub text: Color,
    pub leading_icon: Color,
    pub trailing_content: Color,
}

impl MenuItemPalette {
    fn standard(scheme: &ColorScheme, container: Color) -> Self {
        Self {
            container,
            text: scheme.on_surface,
            leading_icon: scheme.on_surface_variant,
            trailing_content: scheme.on_surface_variant,
        }
    }

    fn vibrant(scheme: &ColorScheme) -> Self {
        Self::uniform(scheme.tertiary_container, scheme.on_tertiary_container)
    }

    fn uniform(container: Color, content: Color) -> Self {
        Self {
            container,
            text: content,
            leading_icon: content,
            trailing_content: content,
        }
    }

    fn disabled(self) -> Self {
        Self::uniform(
            self.container,
            material_copy_alpha(self.text, DISABLED_CONTENT_OPACITY),
        )
    }
}

/// Action item colors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuItemColors {
    pub enabled: MenuItemPalette,
    pub disabled: MenuItemPalette,
}

impl MenuItemColors {
    fn from_enabled(enabled: MenuItemPalette) -> Self {
        Self {
            enabled,
            disabled: enabled.disabled(),
        }
    }

    pub fn resolve(&self, enabled: bool) -> MenuItemPalette {
        if enabled { self.enabled } else { self.disabled }
    }
}

/// Checkable and selectable item colors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SelectableMenuItemColors {
    pub unselected: MenuItemPalette,
    pub selected: MenuItemPalette,
    pub disabled: MenuItemPalette,
}

impl SelectableMenuItemColors {
    /// Disabled colors take precedence over selected or checked colors.
    pub fn resolve(&self, enabled: bool, selected: bool) -> MenuItemPalette {
        if !enabled {
            self.disabled
        } else if selected {
            self.selected
        } else {
            self.unselected
        }
    }
}
