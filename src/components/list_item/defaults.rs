// Copyright 2022, 2025 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Segmented list defaults from AndroidX Material3 1.6.0-alpha03 `ListItem.kt`
//! and `ListItemDefaults.kt` at `eb1a68925b0b9759246783c594a7533e600dbc8c`.
//! `ListTokens.kt` and `ReorderListTokens.kt` use token version 41.1.19.

use rune::{Color, Cx};

use crate::color::material_copy_alpha;
use crate::elevation::Elevation;
use crate::interaction::DISABLED_CONTENT_OPACITY;
use crate::layout::{MeasurementToken, MinimumInteractiveComponentSize};
use crate::shape::{Shape, Shapes};
use crate::theme::ThemeValues;

/// Layout and appearance defaults for segmented list items.
pub struct ListItemDefaults;

impl ListItemDefaults {
    /// Vertical space between consecutive items in a group.
    pub const SEGMENTED_GAP_DP: f32 = MeasurementToken::Space25.dp();

    // The pinned Expressive line-based height fix is enabled by default.
    pub const ONE_LINE_MIN_HEIGHT_DP: f32 = 56.0;
    pub const TWO_LINE_MIN_HEIGHT_DP: f32 = 72.0;
    pub const THREE_LINE_MIN_HEIGHT_DP: f32 = 88.0;

    /// Space between each side slot and the text column.
    pub const INTERNAL_SPACING_DP: f32 = MeasurementToken::Space150.dp();

    /// `[start, top, end, bottom]` in dp. Precision-pointer sizing defaults to off.
    pub const CONTENT_PADDING_DP: [f32; 4] = [
        MeasurementToken::Space200.dp(),
        MeasurementToken::Space125.dp(),
        MeasurementToken::Space200.dp(),
        MeasurementToken::Space125.dp(),
    ];

    /// Top-align when the available height inside the padding reaches this value.
    pub const VERTICAL_ALIGNMENT_BREAKPOINT_DP: f32 =
        (Self::THREE_LINE_MIN_HEIGHT_DP + Self::TWO_LINE_MIN_HEIGHT_DP) / 2.0
            - Self::CONTENT_PADDING_DP[1]
            - Self::CONTENT_PADDING_DP[3];

    /// Layout reservation inside a leading or trailing slot. Pass its start or
    /// end padding respectively. Rune hit targets still need independent sizing.
    pub fn reduced_slot_min_size(
        current: MinimumInteractiveComponentSize,
        outer_padding_dp: f32,
    ) -> MinimumInteractiveComponentSize {
        let padding = outer_padding_dp + Self::INTERNAL_SPACING_DP;
        MinimumInteractiveComponentSize::from_dp(current.dp() - padding).unwrap_or(current)
    }

    /// Resolve the segmented and reorder colors from the current theme.
    pub fn segmented_colors<S: 'static>(cx: &Cx<S>) -> ListItemColors {
        let scheme = ThemeValues::current(cx).color_scheme;
        let disabled = material_copy_alpha(scheme.on_surface, DISABLED_CONTENT_OPACITY);
        ListItemColors {
            container: scheme.surface,
            content: scheme.on_surface,
            leading: scheme.on_surface_variant,
            trailing: scheme.on_surface_variant,
            overline: scheme.on_surface_variant,
            supporting: scheme.on_surface_variant,
            disabled_container: scheme.surface,
            disabled_content: disabled,
            disabled_leading: disabled,
            disabled_trailing: disabled,
            disabled_overline: disabled,
            disabled_supporting: disabled,
            selected_container: scheme.secondary_container,
            selected_content: scheme.on_secondary_container,
            selected_leading: scheme.on_secondary_container,
            selected_trailing: scheme.on_secondary_container,
            selected_overline: scheme.on_secondary_container,
            selected_supporting: scheme.on_secondary_container,
            dragged_container: scheme.tertiary_container,
            dragged_content: scheme.on_tertiary_container,
            dragged_leading: scheme.on_tertiary_container,
            dragged_trailing: scheme.on_tertiary_container,
            dragged_overline: scheme.on_tertiary_container,
            dragged_supporting: scheme.on_tertiary_container,
        }
    }

    /// Middle-item shapes, suitable for customization before [`Self::segmented_shapes`].
    pub fn shapes<S: 'static>(cx: &Cx<S>) -> ListItemShapes {
        Self::shapes_for(&ThemeValues::current(cx).shapes)
    }

    fn shapes_for(shapes: &Shapes) -> ListItemShapes {
        ListItemShapes {
            shape: shapes.extra_small.as_shape(),
            selected_shape: shapes.large.as_shape(),
            pressed_shape: shapes.large.as_shape(),
            focused_shape: shapes.large.as_shape(),
            hovered_shape: shapes.medium.as_shape(),
            dragged_shape: shapes.large.as_shape(),
        }
    }

    /// Apply the group's outer corners to the resting shape at zero-based `index`.
    /// A single item gets all four. Corner treatments, arbitrary paths and
    /// interaction shapes are preserved. Pass `None` for the theme defaults.
    /// Only native rounded corners can clip a live row; see [`ListItemShapes`].
    pub fn segmented_shapes<S: 'static>(
        cx: &Cx<S>,
        index: usize,
        count: usize,
        default_shapes: Option<ListItemShapes>,
    ) -> ListItemShapes {
        let shapes = ThemeValues::current(cx).shapes;
        let mut item = default_shapes.unwrap_or_else(|| Self::shapes_for(&shapes));
        if let Shape::CornerBased(base) = &mut item.shape {
            let outer = &shapes.large.corners;
            if count == 1 || index == 0 {
                base.corners[..2].clone_from_slice(&outer[..2]);
            }
            if count == 1 || count.checked_sub(1) == Some(index) {
                base.corners[2..].clone_from_slice(&outer[2..]);
            }
        }
        item
    }

    pub const fn elevation() -> ListItemElevation {
        ListItemElevation {
            elevation: Elevation::Level0.dp(),
            dragged_elevation: Elevation::Level4.dp(),
        }
    }
}

/// Colors for the container and five content slots. Disabled takes precedence
/// over dragged, then selected, then the resting colors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListItemColors {
    pub container: Color,
    pub content: Color,
    pub leading: Color,
    pub trailing: Color,
    pub overline: Color,
    pub supporting: Color,
    pub disabled_container: Color,
    pub disabled_content: Color,
    pub disabled_leading: Color,
    pub disabled_trailing: Color,
    pub disabled_overline: Color,
    pub disabled_supporting: Color,
    pub selected_container: Color,
    pub selected_content: Color,
    pub selected_leading: Color,
    pub selected_trailing: Color,
    pub selected_overline: Color,
    pub selected_supporting: Color,
    pub dragged_container: Color,
    pub dragged_content: Color,
    pub dragged_leading: Color,
    pub dragged_trailing: Color,
    pub dragged_overline: Color,
    pub dragged_supporting: Color,
}

impl ListItemColors {
    pub fn container_color(self, enabled: bool, selected: bool, dragged: bool) -> Color {
        self.resolve(enabled, selected, dragged)[0]
    }

    pub fn content_color(self, enabled: bool, selected: bool, dragged: bool) -> Color {
        self.resolve(enabled, selected, dragged)[1]
    }

    pub fn leading_color(self, enabled: bool, selected: bool, dragged: bool) -> Color {
        self.resolve(enabled, selected, dragged)[2]
    }

    pub fn trailing_color(self, enabled: bool, selected: bool, dragged: bool) -> Color {
        self.resolve(enabled, selected, dragged)[3]
    }

    pub fn overline_color(self, enabled: bool, selected: bool, dragged: bool) -> Color {
        self.resolve(enabled, selected, dragged)[4]
    }

    pub fn supporting_color(self, enabled: bool, selected: bool, dragged: bool) -> Color {
        self.resolve(enabled, selected, dragged)[5]
    }

    pub(super) fn resolve(self, enabled: bool, selected: bool, dragged: bool) -> [Color; 6] {
        if !enabled {
            [
                self.disabled_container,
                self.disabled_content,
                self.disabled_leading,
                self.disabled_trailing,
                self.disabled_overline,
                self.disabled_supporting,
            ]
        } else if dragged {
            [
                self.dragged_container,
                self.dragged_content,
                self.dragged_leading,
                self.dragged_trailing,
                self.dragged_overline,
                self.dragged_supporting,
            ]
        } else if selected {
            [
                self.selected_container,
                self.selected_content,
                self.selected_leading,
                self.selected_trailing,
                self.selected_overline,
                self.selected_supporting,
            ]
        } else {
            [
                self.container,
                self.content,
                self.leading,
                self.trailing,
                self.overline,
                self.supporting,
            ]
        }
    }
}

/// Resting and interaction shapes for one segmented item.
///
/// Every displayed shape must support [`Shape::rune_element_corners`]. Cut
/// corners, custom paths and radii beyond Rune's native clamp return
/// [`crate::RippleError::Shape`] when resolved for rendering. A path fill
/// alone cannot clip the live slots and bounded ripple.
#[derive(Clone, Debug, PartialEq)]
pub struct ListItemShapes {
    pub shape: Shape,
    pub selected_shape: Shape,
    pub pressed_shape: Shape,
    pub focused_shape: Shape,
    pub hovered_shape: Shape,
    pub dragged_shape: Shape,
}

impl ListItemShapes {
    /// Resolve the target shape in descending interaction priority.
    pub fn shape_for(
        &self,
        pressed: bool,
        dragged: bool,
        selected: bool,
        focused: bool,
        hovered: bool,
    ) -> &Shape {
        if pressed {
            &self.pressed_shape
        } else if dragged {
            &self.dragged_shape
        } else if selected {
            &self.selected_shape
        } else if focused {
            &self.focused_shape
        } else if hovered {
            &self.hovered_shape
        } else {
            &self.shape
        }
    }
}

/// Shadow elevations in dp for a resting or dragged item.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListItemElevation {
    pub elevation: f32,
    pub dragged_elevation: f32,
}
