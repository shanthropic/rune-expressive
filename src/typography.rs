// Copyright 2021 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Material 3 typography from AndroidX 1.6.0-alpha03, token version 41.1.19.
//!
//! Font sizes, line heights and tracking are in sp. At the default font scale,
//! one sp maps to one Rune logical point. Brand and plain both use sans serif;
//! the unused variable-typeface tokens do not select Roboto Flex.
//!
//! Inherited style attributes live in [`TextStyleOverride`]. Per-call wrapping,
//! overflow and line counts are applied separately through [`TextLayoutOptions`].

use rune::{Color, Cx, El, Family, LineHeightMode, OpticalSize, TextStyle};

mod text_layout;

pub use text_layout::TextLayoutError;
pub use text_layout::TextLayoutOptions;
pub use text_layout::TextOverflow;

/// The complete raw `TypefaceTokens` inventory, including unused variable families.
pub struct TypefaceTokens;

impl TypefaceTokens {
    pub const BRAND: Family = Family::Sans;
    pub const PLAIN: Family = Family::Sans;
    pub const VARIABLE_BRAND: &'static str = "Roboto Flex";
    pub const VARIABLE_PLAIN: &'static str = "Roboto Flex";
    pub const WEIGHT_BOLD: f32 = 700.0;
    pub const WEIGHT_MEDIUM: f32 = 500.0;
    pub const WEIGHT_REGULAR: f32 = 400.0;
    pub const WEIGHT_SEMIBOLD: f32 = 600.0;
}

/// Descriptive AndroidX paragraph metadata, separate from Rune's executable controls.
///
/// The default Rune application path uses [`LineHeightMode::Absolute`]: Parley distributes
/// half-leading above and below each run, keeps first/last-line leading, and has no Android
/// font-padding mechanism. [`TextLayoutOptions::line_height_mode`] can select Rune's other
/// run-resolution modes, but AndroidX alignment, trimming, padding and minimum/fixed modes
/// are not reproduced exactly. In particular, mixed fonts or sizes can expand a
/// shared-baseline line beyond the requested height; absolute run height is not AndroidX's
/// paragraph-wide fixed mode. The adapter rounds positive requested line heights up to device
/// pixels, matching AndroidX Android's centered line-height calculation for the same font
/// metrics. Android's additional paragraph-edge space for glyph bounds or negative leading is
/// not reproduced; neither font backend metrics nor pixel parity are guaranteed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayoutDefaults {
    /// AndroidX line-height alignment is `Center` when true. Metadata only.
    pub centered_line_height: bool,
    /// AndroidX trims line-height leading at paragraph boundaries when true. Metadata only.
    pub trim_line_height: bool,
    /// AndroidX includes its platform font padding when true. Metadata only.
    pub include_font_padding: bool,
    /// AndroidX uses `LineHeightStyle.Mode.Fixed` when true. Metadata only.
    pub fixed_line_height: bool,
}

/// Material 3's `DefaultLineHeightStyle` and Android platform text defaults.
pub const DEFAULT_LAYOUT_DEFAULTS: LayoutDefaults = LayoutDefaults {
    centered_line_height: true,
    trim_line_height: false,
    include_font_padding: false,
    fixed_line_height: true,
};

/// A Material text style with descriptive AndroidX paragraph metadata.
///
/// The font is applied through Rune's absolute line-height mode. The separate
/// `layout_defaults` records AndroidX intent; see [`LayoutDefaults`] for renderer limits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypographyStyle {
    /// Unscaled Rune font metrics. On token styles, nondefault edits to italic,
    /// features, variations or optical sizing become explicit overrides. To specify
    /// their default values explicitly, use [`Self::new`] or [`TextStyleOverride`].
    pub font: TextStyle,
    pub layout_defaults: LayoutDefaults,
    font_fields: FontFields,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FontFields {
    Token,
    All,
}

impl TypographyStyle {
    /// Creates a style with every supplied Rune font field explicitly specified.
    ///
    /// This includes false, zero, empty strings and automatic optical sizing.
    pub const fn new(font: TextStyle) -> Self {
        Self {
            font,
            layout_defaults: DEFAULT_LAYOUT_DEFAULTS,
            font_fields: FontFields::All,
        }
    }

    const fn with_font_family(mut self, family: Family) -> Self {
        self.font = self.font.family(family);
        self
    }

    /// Converts specified font fields and metadata, leaving color unspecified.
    ///
    /// Tokens specify size, weight, family, line height and tracking. Their untouched
    /// remaining fields inherit; nondefault edits to those fields become specified.
    /// Styles created with [`Self::new`] specify every font field, including defaults.
    pub const fn as_override(self) -> TextStyleOverride {
        let all = matches!(self.font_fields, FontFields::All);
        TextStyleOverride {
            size: Some(self.font.size),
            weight: Some(self.font.weight),
            family: Some(self.font.family),
            line_height: Some(self.font.line_height),
            tracking: Some(self.font.tracking),
            variations: if all || !self.font.variations.is_empty() {
                Some(self.font.variations)
            } else {
                None
            },
            features: if all || !self.font.features.is_empty() {
                Some(self.font.features)
            } else {
                None
            },
            optical_size: if all || !matches!(self.font.optical_size, OpticalSize::Auto) {
                Some(self.font.optical_size)
            } else {
                None
            },
            italic: if all || self.font.italic {
                Some(self.font.italic)
            } else {
                None
            },
            color: None,
            layout_defaults: Some(self.layout_defaults),
        }
    }
}

/// A partial style for inherited `ProvideTextStyle` values and explicit text overrides.
///
/// `None` means unspecified; `Some(false)`, `Some(0.0)` and `Some("")` are explicit
/// values. Merge while fields are optional, then resolve the final font for Rune.
/// Sizes, line heights and tracking are in unscaled sp. Wrapping, overflow, line counts,
/// text alignment, and Rune's paragraph run-height mode belong to a text call; use
/// [`TextLayoutOptions`] to apply them. [`LayoutDefaults`] is descriptive metadata.
/// For Material `Text`, choose the supplied style or the active style, then merge
/// explicit attributes. `ProvideTextStyle` merges its value with the active style.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextStyleOverride {
    pub size: Option<f32>,
    pub weight: Option<f32>,
    pub family: Option<Family>,
    /// Requested line height in sp; zero explicitly selects Rune's automatic 1.25 × size.
    pub line_height: Option<f32>,
    /// Letter spacing in sp, added to the font's own tracking. Negative values tighten text.
    pub tracking: Option<f32>,
    pub variations: Option<&'static str>,
    pub features: Option<&'static str>,
    pub optical_size: Option<OpticalSize>,
    pub italic: Option<bool>,
    pub color: Option<Color>,
    pub layout_defaults: Option<LayoutDefaults>,
}

impl TextStyleOverride {
    /// Merges `overrides` into this style; only specified override fields win.
    pub fn merge(self, overrides: Self) -> Self {
        Self {
            size: overrides.size.or(self.size),
            weight: overrides.weight.or(self.weight),
            family: overrides.family.or(self.family),
            line_height: overrides.line_height.or(self.line_height),
            tracking: overrides.tracking.or(self.tracking),
            variations: overrides.variations.or(self.variations),
            features: overrides.features.or(self.features),
            optical_size: overrides.optical_size.or(self.optical_size),
            italic: overrides.italic.or(self.italic),
            color: overrides.color.or(self.color),
            layout_defaults: overrides.layout_defaults.or(self.layout_defaults),
        }
    }

    /// Resolves remaining unspecified font fields against the supplied unscaled fallback.
    ///
    /// Call after all inherited and explicit overrides have been merged. This does not
    /// alter the partial style or turn fallback values into inherited overrides.
    pub fn resolve_font(self, fallback: TextStyle) -> TextStyle {
        TextStyle {
            size: self.size.unwrap_or(fallback.size),
            weight: self.weight.unwrap_or(fallback.weight),
            family: self.family.unwrap_or(fallback.family),
            line_height: self.line_height.unwrap_or(fallback.line_height),
            tracking: self.tracking.unwrap_or(fallback.tracking),
            variations: self.variations.unwrap_or(fallback.variations),
            features: self.features.unwrap_or(fallback.features),
            optical_size: self.optical_size.unwrap_or(fallback.optical_size),
            italic: self.italic.unwrap_or(fallback.italic),
        }
    }

    /// Applies the final merged font style with system scaling and its resolved color.
    ///
    /// Explicit color should be merged last; a specified style color wins over
    /// `fallback_color`. Font fallback is used only for fields still unspecified.
    /// Positive requested line heights round up to whole device pixels after scaling.
    pub fn apply_to<S: 'static>(
        self,
        cx: &Cx<S>,
        text: El,
        fallback_font: TextStyle,
        fallback_color: Color,
    ) -> El {
        self.apply_with_scale(
            text,
            fallback_font,
            fallback_color,
            cx.system_text_scale(),
            cx.env().scale,
        )
    }

    /// Applies the final merged font style without system scaling, for host-zoomed
    /// content. Positive requested line heights still round up to whole device pixels.
    pub fn apply_unscaled<S: 'static>(
        self,
        cx: &Cx<S>,
        text: El,
        fallback_font: TextStyle,
        fallback_color: Color,
    ) -> El {
        self.apply_with_scale(text, fallback_font, fallback_color, 1.0, cx.env().scale)
    }

    fn apply_with_scale(
        self,
        text: El,
        fallback_font: TextStyle,
        fallback_color: Color,
        scale: f32,
        device_scale: f32,
    ) -> El {
        self.apply_resolved(
            text,
            scaled_font(self.resolve_font(fallback_font), scale, device_scale),
            fallback_color,
        )
    }

    fn apply_resolved(self, text: El, font: TextStyle, fallback_color: Color) -> El {
        text.font(font)
            .color(self.color.unwrap_or(fallback_color))
            .line_height_mode(LineHeightMode::Absolute)
    }
}

impl From<TypographyStyle> for TextStyleOverride {
    fn from(style: TypographyStyle) -> Self {
        style.as_override()
    }
}

fn scaled_font(font: TextStyle, scale: f32, device_scale: f32) -> TextStyle {
    let mut line_height = font.line_height * scale;
    if line_height > 0.0 {
        let pixels = (line_height * device_scale).ceil();
        line_height = pixels / device_scale;
        // Avoid a one-pixel baseline shift when Parley floors half-leading after scaling back.
        if line_height * device_scale < pixels {
            line_height = line_height.next_up();
        }
    }
    TextStyle {
        size: font.size * scale,
        line_height,
        tracking: font.tracking * scale,
        ..font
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
        font_fields: FontFields::Token,
    }
}
