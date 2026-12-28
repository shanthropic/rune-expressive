// Copyright 2022, 2026 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Chip.kt and the Chips, FilterChip and InputChip token tables (41.1.19).

use rune::Color;

use crate::color::{ColorScheme, material_copy_alpha};
use crate::elevation::Elevation;
use crate::interaction::{DISABLED_CONTENT_OPACITY, StateLayer};
use crate::shape::{Shape, ShapeRole, Shapes};

/// Logical shapes. A press takes priority over either resting state.
#[derive(Clone, Debug, PartialEq)]
pub struct ChipShapes {
    pub shape: Shape,
    pub selected_shape: Shape,
    pub pressed_shape: Shape,
}

impl ChipShapes {
    pub fn resolve(&self, selected: bool, pressed: bool) -> &Shape {
        if pressed {
            &self.pressed_shape
        } else if selected {
            &self.selected_shape
        } else {
            &self.shape
        }
    }
}

/// Resolved surface and slot colors for one chip state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChipPalette {
    pub container: Color,
    pub label: Color,
    pub leading_icon: Color,
    pub trailing_icon: Color,
}

/// Tonal palettes. Both disabled states share their foregrounds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SelectableChipColors {
    pub unselected: ChipPalette,
    pub selected: ChipPalette,
    pub disabled: ChipPalette,
    pub disabled_selected_container: Color,
}

impl SelectableChipColors {
    pub const fn resolve(self, enabled: bool, selected: bool) -> ChipPalette {
        match (enabled, selected) {
            (true, true) => self.selected,
            (true, false) => self.unselected,
            (false, true) => ChipPalette {
                container: self.disabled_selected_container,
                ..self.disabled
            },
            (false, false) => self.disabled,
        }
    }
}

/// Shadow distances in dp. The newest active interaction wins, independent of selection.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SelectableChipElevation {
    pub resting: f32,
    pub pressed: f32,
    pub focused: f32,
    pub hovered: f32,
    pub dragged: f32,
    pub disabled: f32,
}

impl SelectableChipElevation {
    pub const fn resolve(self, enabled: bool, interaction: Option<StateLayer>) -> f32 {
        if !enabled {
            return self.disabled;
        }
        match interaction {
            Some(StateLayer::Pressed) => self.pressed,
            Some(StateLayer::Focused) => self.focused,
            Some(StateLayer::Hovered) => self.hovered,
            Some(StateLayer::Dragged) => self.dragged,
            None => self.resting,
        }
    }
}

/// Defaults shared by flat and elevated filter chips.
pub struct FilterChipDefaults;

impl FilterChipDefaults {
    pub const HEIGHT_DP: f32 = 32.0;
    pub const ICON_SIZE_DP: f32 = 18.0;
    pub const HORIZONTAL_SPACING_DP: f32 = 8.0;
    pub const COMPACT_HORIZONTAL_SPACING_DP: f32 = 4.0;
    pub const CONTENT_PADDING: [f32; 4] = [8.0, 0.0, 8.0, 0.0];

    pub fn shapes(shapes: &Shapes) -> ChipShapes {
        ChipShapes {
            shape: shapes.get(ShapeRole::Medium),
            selected_shape: shapes.get(ShapeRole::Full),
            pressed_shape: shapes.get(ShapeRole::Small),
        }
    }

    /// Spacing of the leading and trailing boxes around the label, including empty boxes.
    pub const fn horizontal_arrangement(leading: bool, trailing: bool) -> [f32; 2] {
        let compact = Self::COMPACT_HORIZONTAL_SPACING_DP;
        let regular = Self::HORIZONTAL_SPACING_DP;
        [
            if leading { compact } else { regular },
            if trailing { compact } else { regular },
        ]
    }

    pub fn tonal_filter_chip_colors(scheme: &ColorScheme) -> SelectableChipColors {
        let disabled = material_copy_alpha(scheme.on_surface, DISABLED_CONTENT_OPACITY);
        SelectableChipColors {
            unselected: ChipPalette {
                container: Color::TRANSPARENT,
                label: scheme.on_surface_variant,
                leading_icon: scheme.on_surface_variant,
                trailing_icon: scheme.on_surface_variant,
            },
            selected: ChipPalette {
                container: scheme.secondary_container,
                label: scheme.on_secondary_container,
                leading_icon: scheme.on_secondary_container,
                trailing_icon: scheme.on_secondary_container,
            },
            disabled: ChipPalette {
                container: Color::TRANSPARENT,
                label: disabled,
                leading_icon: disabled,
                trailing_icon: disabled,
            },
            disabled_selected_container: material_copy_alpha(scheme.on_surface, 0.12),
        }
    }

    pub fn tonal_elevated_filter_chip_colors(scheme: &ColorScheme) -> SelectableChipColors {
        let mut colors = Self::tonal_filter_chip_colors(scheme);
        colors.unselected.container = scheme.surface_container_low;
        colors.disabled.container = colors.disabled_selected_container;
        colors
    }

    pub fn filter_chip_border(
        scheme: &ColorScheme,
        enabled: bool,
        selected: bool,
    ) -> Option<(f32, Color)> {
        // Chip.kt uses FilterChipTokens and InputChipTokens (12%) here.
        (!selected).then(|| {
            (
                1.0,
                if enabled {
                    scheme.outline_variant
                } else {
                    material_copy_alpha(scheme.on_surface, 0.12)
                },
            )
        })
    }

    pub const fn filter_chip_elevation() -> SelectableChipElevation {
        // Chip.kt uses FlatSelectedHoverContainerElevation in both states.
        SelectableChipElevation {
            hovered: Elevation::Level1.dp(),
            ..InputChipDefaults::input_chip_elevation()
        }
    }

    pub const fn elevated_filter_chip_elevation() -> SelectableChipElevation {
        SelectableChipElevation {
            resting: Elevation::Level1.dp(),
            pressed: Elevation::Level1.dp(),
            focused: Elevation::Level1.dp(),
            hovered: Elevation::Level2.dp(),
            dragged: Elevation::Level4.dp(),
            disabled: Elevation::Level0.dp(),
        }
    }
}

/// Input chip defaults, including the leading avatar slot.
pub struct InputChipDefaults;

impl InputChipDefaults {
    pub const HEIGHT_DP: f32 = FilterChipDefaults::HEIGHT_DP;
    pub const ICON_SIZE_DP: f32 = FilterChipDefaults::ICON_SIZE_DP;
    pub const AVATAR_SIZE_DP: f32 = 24.0;
    pub const HORIZONTAL_SPACING_DP: f32 = FilterChipDefaults::HORIZONTAL_SPACING_DP;
    pub const COMPACT_HORIZONTAL_SPACING_DP: f32 =
        FilterChipDefaults::COMPACT_HORIZONTAL_SPACING_DP;

    pub fn shapes(shapes: &Shapes) -> ChipShapes {
        FilterChipDefaults::shapes(shapes)
    }

    pub const fn horizontal_arrangement(avatar: bool, leading: bool, trailing: bool) -> [f32; 2] {
        FilterChipDefaults::horizontal_arrangement(avatar || leading, trailing)
    }

    /// Logical `[start, top, end, bottom]` padding in dp.
    pub const fn content_padding(avatar: bool, leading: bool, trailing: bool) -> [f32; 4] {
        [
            if avatar || !leading { 4.0 } else { 8.0 },
            0.0,
            if trailing { 8.0 } else { 4.0 },
            0.0,
        ]
    }

    pub fn tonal_input_chip_colors(scheme: &ColorScheme) -> SelectableChipColors {
        // The tonal factory replaces only the unselected leading icon tint.
        let mut colors = FilterChipDefaults::tonal_filter_chip_colors(scheme);
        colors.selected.leading_icon = scheme.primary;
        colors
    }

    pub fn input_chip_border(
        scheme: &ColorScheme,
        enabled: bool,
        selected: bool,
    ) -> Option<(f32, Color)> {
        FilterChipDefaults::filter_chip_border(scheme, enabled, selected)
    }

    pub const fn input_chip_elevation() -> SelectableChipElevation {
        SelectableChipElevation {
            resting: Elevation::Level0.dp(),
            pressed: Elevation::Level0.dp(),
            focused: Elevation::Level0.dp(),
            hovered: Elevation::Level0.dp(),
            dragged: Elevation::Level4.dp(),
            disabled: Elevation::Level0.dp(),
        }
    }
}
