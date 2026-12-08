// Copyright 2021 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Material 3 typography from AndroidX 1.6.0-alpha03, token version 41.1.19.
//!
//! Font sizes, line heights and tracking are in sp. At the default font scale,
//! one sp maps to one Rune logical point. Brand and plain both use sans serif;
//! the unused variable-typeface tokens do not select Roboto Flex.

use rune_core::{El, Family, LineHeightMode, TextStyle};

/// Material's paragraph defaults that Rune's `TextStyle` cannot express.
///
/// The alignment is centered, line-height trim is disabled, and Android's
/// extra font padding is disabled. Line-height mode is the upstream fixed mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayoutDefaults {
    pub centered_line_height: bool,
    pub trim_line_height: bool,
    pub include_font_padding: bool,
    pub fixed_line_height: bool,
}

/// Material 3's `DefaultLineHeightStyle` and Android platform text defaults.
pub const DEFAULT_LAYOUT_DEFAULTS: LayoutDefaults = LayoutDefaults {
    centered_line_height: true,
    trim_line_height: false,
    include_font_padding: false,
    fixed_line_height: true,
};

/// A Material text style with its paragraph semantics retained.
///
/// `font` carries Rune's weight, size, absolute line height and tracking.
/// `font_family` is optional so a shared typography family only fills an absent
/// family; a supplied family, including sans, is retained. `layout_defaults`
/// records paragraph behavior Rune cannot apply.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypographyStyle {
    pub font: TextStyle,
    pub font_family: Option<Family>,
    pub layout_defaults: LayoutDefaults,
}

impl TypographyStyle {
    /// Creates a style with the Rune font family explicitly selected.
    pub const fn new(font: TextStyle) -> Self {
        Self {
            font,
            font_family: Some(font.family),
            layout_defaults: DEFAULT_LAYOUT_DEFAULTS,
        }
    }

    /// Lets the typography's shared default family supply this style's family.
    pub const fn inherit_font_family(mut self) -> Self {
        self.font_family = None;
        self
    }

    /// Converts the font properties to a Rune `TextStyle`, resolving an absent family.
    ///
    /// The `layout_defaults` value remains available because Rune cannot apply
    /// those paragraph behaviors; this conversion only returns font metrics.
    pub const fn to_rune_font(self, default_family: Family) -> TextStyle {
        self.font.family(match self.font_family {
            Some(family) => family,
            None => default_family,
        })
    }

    /// Applies this font and Material's fixed line-height mode to a Rune text element.
    ///
    /// AndroidX paragraph defaults that Rune cannot represent remain available
    /// in `layout_defaults`.
    pub fn apply_to(self, text: El, default_family: Family) -> El {
        text.font(self.to_rune_font(default_family))
            .line_height_mode(LineHeightMode::Absolute)
    }
}

/// The 15 baseline and 15 emphasized styles of this Material alpha.
///
/// Every emphasized default is independent of its baseline. Updating a baseline
/// field does not change the corresponding emphasized field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Typography {
    /// Family used only by styles whose `font_family` is `None`.
    pub default_font_family: Family,
    pub display_large: TypographyStyle,
    pub display_medium: TypographyStyle,
    pub display_small: TypographyStyle,
    pub headline_large: TypographyStyle,
    pub headline_medium: TypographyStyle,
    pub headline_small: TypographyStyle,
    pub title_large: TypographyStyle,
    pub title_medium: TypographyStyle,
    pub title_small: TypographyStyle,
    pub body_large: TypographyStyle,
    pub body_medium: TypographyStyle,
    pub body_small: TypographyStyle,
    pub label_large: TypographyStyle,
    pub label_medium: TypographyStyle,
    pub label_small: TypographyStyle,
    pub display_large_emphasized: TypographyStyle,
    pub display_medium_emphasized: TypographyStyle,
    pub display_small_emphasized: TypographyStyle,
    pub headline_large_emphasized: TypographyStyle,
    pub headline_medium_emphasized: TypographyStyle,
    pub headline_small_emphasized: TypographyStyle,
    pub title_large_emphasized: TypographyStyle,
    pub title_medium_emphasized: TypographyStyle,
    pub title_small_emphasized: TypographyStyle,
    pub body_large_emphasized: TypographyStyle,
    pub body_medium_emphasized: TypographyStyle,
    pub body_small_emphasized: TypographyStyle,
    pub label_large_emphasized: TypographyStyle,
    pub label_medium_emphasized: TypographyStyle,
    pub label_small_emphasized: TypographyStyle,
}

impl Default for Typography {
    fn default() -> Self {
        Self::with_font_family(Family::Sans)
    }
}

impl Typography {
    /// Builds all 30 token defaults with a shared fallback font family.
    ///
    /// An explicitly supplied style family still takes precedence.
    pub const fn with_font_family(family: Family) -> Self {
        Self {
            default_font_family: family,
            display_large: style(57.0, 400.0, 64.0, -0.25),
            display_medium: style(45.0, 400.0, 52.0, 0.0),
            display_small: style(36.0, 400.0, 44.0, 0.0),
            headline_large: style(32.0, 400.0, 40.0, 0.0),
            headline_medium: style(28.0, 400.0, 36.0, 0.0),
            headline_small: style(24.0, 400.0, 32.0, 0.0),
            title_large: style(22.0, 400.0, 28.0, 0.0),
            title_medium: style(16.0, 500.0, 24.0, 0.15),
            title_small: style(14.0, 500.0, 20.0, 0.1),
            body_large: style(16.0, 400.0, 24.0, 0.5),
            body_medium: style(14.0, 400.0, 20.0, 0.25),
            body_small: style(12.0, 400.0, 16.0, 0.4),
            label_large: style(14.0, 500.0, 20.0, 0.1),
            label_medium: style(12.0, 500.0, 16.0, 0.5),
            label_small: style(11.0, 500.0, 16.0, 0.5),
            display_large_emphasized: style(57.0, 500.0, 64.0, -0.25),
            display_medium_emphasized: style(45.0, 500.0, 52.0, 0.0),
            display_small_emphasized: style(36.0, 500.0, 44.0, 0.0),
            headline_large_emphasized: style(32.0, 500.0, 40.0, 0.0),
            headline_medium_emphasized: style(28.0, 500.0, 36.0, 0.0),
            headline_small_emphasized: style(24.0, 500.0, 32.0, 0.0),
            title_large_emphasized: style(22.0, 500.0, 28.0, 0.0),
            title_medium_emphasized: style(16.0, 700.0, 24.0, 0.15),
            title_small_emphasized: style(14.0, 700.0, 20.0, 0.1),
            body_large_emphasized: style(16.0, 500.0, 24.0, 0.5),
            body_medium_emphasized: style(14.0, 500.0, 20.0, 0.25),
            body_small_emphasized: style(12.0, 500.0, 16.0, 0.4),
            label_large_emphasized: style(14.0, 700.0, 20.0, 0.1),
            label_medium_emphasized: style(12.0, 700.0, 16.0, 0.5),
            label_small_emphasized: style(11.0, 700.0, 16.0, 0.5),
        }
    }
}

const fn style(size: f32, weight: f32, line_height: f32, tracking: f32) -> TypographyStyle {
    TypographyStyle {
        font: TextStyle::new(size, weight)
            .lh(line_height)
            .tracking(tracking),
        font_family: None,
        layout_defaults: DEFAULT_LAYOUT_DEFAULTS,
    }
}
