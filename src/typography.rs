// Copyright 2021 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Material 3 typography from AndroidX 1.6.0-alpha03, token version 41.1.19.
//!
//! Font sizes, line heights and tracking are in sp. At the default font scale,
//! one sp maps to one Rune logical point. Brand and plain both use sans serif;
//! the unused variable-typeface tokens do not select Roboto Flex.

use rune::{Cx, El, Family, LineHeightMode, TextStyle};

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
/// The font family is resolved directly into Rune's `TextStyle`. Paragraph behavior Rune
/// cannot apply remains available in `layout_defaults`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypographyStyle {
    pub font: TextStyle,
    pub layout_defaults: LayoutDefaults,
}

impl TypographyStyle {
    /// Creates a style with its Rune font family explicitly selected.
    pub const fn new(font: TextStyle) -> Self {
        Self {
            font,
            layout_defaults: DEFAULT_LAYOUT_DEFAULTS,
        }
    }

    const fn with_font_family(mut self, family: Family) -> Self {
        self.font = self.font.family(family);
        self
    }

    /// Applies this font with Rune's system text scale and Material's absolute line-height mode.
    pub(crate) fn apply_to<S: 'static>(self, cx: &Cx<S>, text: El) -> El {
        self.apply_with_scale(text, cx.system_text_scale())
    }

    /// Applies this font without system text scaling, for content already host-zoomed.
    pub(crate) fn apply_unscaled(self, text: El) -> El {
        self.apply_with_scale(text, 1.0)
    }

    fn apply_with_scale(self, text: El, scale: f32) -> El {
        let font = self.font;
        text.font(TextStyle {
            size: font.size * scale,
            line_height: font.line_height * scale,
            tracking: font.tracking * scale,
            ..font
        })
        .line_height_mode(LineHeightMode::Absolute)
    }
}

/// The 15 baseline and 15 emphasized styles of this Material alpha.
///
/// Every emphasized default is independent of its baseline. Updating a baseline
/// field does not change the corresponding emphasized field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Typography {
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
    /// Builds all 30 token defaults with the supplied family resolved into each style.
    pub const fn with_font_family(family: Family) -> Self {
        Self {
            display_large: style(57.0, 400.0, 64.0, -0.25).with_font_family(family),
            display_medium: style(45.0, 400.0, 52.0, 0.0).with_font_family(family),
            display_small: style(36.0, 400.0, 44.0, 0.0).with_font_family(family),
            headline_large: style(32.0, 400.0, 40.0, 0.0).with_font_family(family),
            headline_medium: style(28.0, 400.0, 36.0, 0.0).with_font_family(family),
            headline_small: style(24.0, 400.0, 32.0, 0.0).with_font_family(family),
            title_large: style(22.0, 400.0, 28.0, 0.0).with_font_family(family),
            title_medium: style(16.0, 500.0, 24.0, 0.15).with_font_family(family),
            title_small: style(14.0, 500.0, 20.0, 0.1).with_font_family(family),
            body_large: style(16.0, 400.0, 24.0, 0.5).with_font_family(family),
            body_medium: style(14.0, 400.0, 20.0, 0.25).with_font_family(family),
            body_small: style(12.0, 400.0, 16.0, 0.4).with_font_family(family),
            label_large: style(14.0, 500.0, 20.0, 0.1).with_font_family(family),
            label_medium: style(12.0, 500.0, 16.0, 0.5).with_font_family(family),
            label_small: style(11.0, 500.0, 16.0, 0.5).with_font_family(family),
            display_large_emphasized: style(57.0, 500.0, 64.0, -0.25).with_font_family(family),
            display_medium_emphasized: style(45.0, 500.0, 52.0, 0.0).with_font_family(family),
            display_small_emphasized: style(36.0, 500.0, 44.0, 0.0).with_font_family(family),
            headline_large_emphasized: style(32.0, 500.0, 40.0, 0.0).with_font_family(family),
            headline_medium_emphasized: style(28.0, 500.0, 36.0, 0.0).with_font_family(family),
            headline_small_emphasized: style(24.0, 500.0, 32.0, 0.0).with_font_family(family),
            title_large_emphasized: style(22.0, 500.0, 28.0, 0.0).with_font_family(family),
            title_medium_emphasized: style(16.0, 700.0, 24.0, 0.15).with_font_family(family),
            title_small_emphasized: style(14.0, 700.0, 20.0, 0.1).with_font_family(family),
            body_large_emphasized: style(16.0, 500.0, 24.0, 0.5).with_font_family(family),
            body_medium_emphasized: style(14.0, 500.0, 20.0, 0.25).with_font_family(family),
            body_small_emphasized: style(12.0, 500.0, 16.0, 0.4).with_font_family(family),
            label_large_emphasized: style(14.0, 700.0, 20.0, 0.1).with_font_family(family),
            label_medium_emphasized: style(12.0, 700.0, 16.0, 0.5).with_font_family(family),
            label_small_emphasized: style(11.0, 700.0, 16.0, 0.5).with_font_family(family),
        }
    }
}

const fn style(size: f32, weight: f32, line_height: f32, tracking: f32) -> TypographyStyle {
    TypographyStyle {
        font: TextStyle::new(size, weight)
            .lh(line_height)
            .tracking(tracking),
        layout_defaults: DEFAULT_LAYOUT_DEFAULTS,
    }
}
