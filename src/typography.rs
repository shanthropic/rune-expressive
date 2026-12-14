// Copyright 2021 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Material 3 typography from AndroidX 1.6.0-alpha03, token version 41.1.19.
//!
//! Font sizes, line heights and tracking are in sp. At the default font scale,
//! one sp maps to one Rune logical point. Brand and plain both use sans serif;
//! the unused variable-typeface tokens do not select Roboto Flex.
//! Rune's host text scale is linear. Android's nonlinear sp conversion and
//! proportional line-height adjustment require platform-specific scale data.
//!
//! Inherited style attributes live in [`TextStyleOverride`]. Per-call wrapping,
//! overflow and line counts are applied separately through [`TextLayoutOptions`].
//! Both adapters use the theme's selection highlight when available. An explicit
//! [`rune::SelectionStyle`] takes precedence, and selectability stays with the caller.

use rune::{Color, Cx, El, Family, LineHeightMode, OpticalSize, TextStyle};

use crate::theme::MaterialExpressiveTheme;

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

    /// Resolves the font for both Rune measurement and drawing. Use [`Cx::system_text_scale`]
    /// for `scale`, or `1.0` for unscaled content. Positive line heights round up to whole
    /// device pixels. Zero keeps Rune's automatic line height.
    ///
    /// Returns [`TextLayoutError::InvalidMetrics`] for nonpositive scales, negative sizes or
    /// line heights, or nonfinite metrics. Negative tracking is supported.
    pub fn resolve_scaled_font(
        self,
        fallback: TextStyle,
        scale: f32,
        device_scale: f32,
    ) -> Result<TextStyle, TextLayoutError> {
        let mut font = self.resolve_font(fallback);
        if !scale.is_finite()
            || scale <= 0.0
            || !device_scale.is_finite()
            || device_scale <= 0.0
            || font.size < 0.0
            || !font.line_height.is_finite()
            || font.line_height < 0.0
            || !font.weight.is_finite()
            || matches!(font.optical_size, OpticalSize::Fixed(size) if !size.is_finite())
        {
            return Err(TextLayoutError::InvalidMetrics);
        }

        font.size *= scale;
        font.tracking *= scale;
        if font.line_height > 0.0 {
            let pixels = (font.line_height * scale * device_scale).ceil().max(1.0);
            font.line_height = pixels / device_scale;
            // Avoid a one-pixel baseline shift when Parley floors half-leading after scaling back.
            if font.line_height * device_scale < pixels {
                font.line_height = font.line_height.next_up();
            }
        }
        // Include Rune's automatic height and the final conversion to device pixels.
        if !(font.size * device_scale).is_finite()
            || !(font.line_px() * device_scale).is_finite()
            || !(font.tracking * device_scale).is_finite()
        {
            return Err(TextLayoutError::InvalidMetrics);
        }
        Ok(font)
    }

    /// Applies the final merged font style with system scaling and its resolved color.
    ///
    /// Explicit color should be merged last; a specified style color wins over
    /// `fallback_color`. Font fallback is used only for fields still unspecified.
    /// Positive requested line heights round up to whole device pixels after scaling.
    /// Invalid metrics leave `text` unchanged. Use [`Self::resolve_scaled_font`] or
    /// [`TextLayoutOptions::apply`] to receive the error.
    pub fn apply_to<S: 'static>(
        self,
        cx: &Cx<S>,
        text: El,
        fallback_font: TextStyle,
        fallback_color: Color,
    ) -> El {
        self.apply_with_scale(
            cx,
            text,
            fallback_font,
            fallback_color,
            cx.system_text_scale(),
        )
    }

    /// Applies the final merged font style without system scaling, for host-zoomed
    /// content. Positive requested line heights still round up to whole device pixels.
    /// Invalid metrics leave `text` unchanged, as in [`Self::apply_to`].
    pub fn apply_unscaled<S: 'static>(
        self,
        cx: &Cx<S>,
        text: El,
        fallback_font: TextStyle,
        fallback_color: Color,
    ) -> El {
        self.apply_with_scale(cx, text, fallback_font, fallback_color, 1.0)
    }

    fn apply_with_scale<S: 'static>(
        self,
        cx: &Cx<S>,
        text: El,
        fallback_font: TextStyle,
        fallback_color: Color,
        scale: f32,
    ) -> El {
        let Ok(font) = self.resolve_scaled_font(fallback_font, scale, cx.env().scale) else {
            return text;
        };
        self.apply_resolved(cx, text, font, fallback_color, LineHeightMode::Absolute)
    }

    fn apply_resolved<S: 'static>(
        self,
        cx: &Cx<S>,
        mut text: El,
        font: TextStyle,
        fallback_color: Color,
        line_height_mode: LineHeightMode,
    ) -> El {
        if let Some(colors) = MaterialExpressiveTheme::selection_colors(cx) {
            text = text.selection_color(colors.background);
        }
        text.font(font)
            .color(self.color.unwrap_or(fallback_color))
            .line_height_mode(line_height_mode)
    }
}

impl From<TypographyStyle> for TextStyleOverride {
    fn from(style: TypographyStyle) -> Self {
        style.as_override()
    }
}

macro_rules! typography_roles {
    ($($field:ident: $role:ident = $style:expr),+ $(,)?) => {
        /// A baseline or emphasized Material typography key.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum TypographyRole {
            $($role),+
        }

        impl TypographyRole {
            /// All 30 roles in AndroidX `Typography` constructor order.
            pub const ALL: [Self; 30] = [$(Self::$role),+];
        }

        /// All 15 baseline and 15 emphasized styles, independently customizable by field.
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct Typography {
            $(pub $field: TypographyStyle),+
        }

        impl Typography {
            /// Builds the token defaults with a shared family. Replacing a field with
            /// [`TypographyStyle::new`] specifies its own family, including [`Family::Sans`].
            /// For sparse overrides, merge a [`TextStyleOverride`] over the role's
            /// [`TypographyStyle::as_override`] so an omitted family inherits this default.
            pub const fn with_font_family(family: Family) -> Self {
                Self { $($field: $style.with_font_family(family)),+ }
            }

            /// Resolves a role against the current fields, including any overrides.
            pub const fn get(&self, role: TypographyRole) -> TypographyStyle {
                match role {
                    $(TypographyRole::$role => self.$field),+
                }
            }
        }
    };
}

typography_roles! {
    display_large: DisplayLarge = style(57.0, 400.0, 64.0, -0.25),
    display_medium: DisplayMedium = style(45.0, 400.0, 52.0, 0.0),
    display_small: DisplaySmall = style(36.0, 400.0, 44.0, 0.0),
    headline_large: HeadlineLarge = style(32.0, 400.0, 40.0, 0.0),
    headline_medium: HeadlineMedium = style(28.0, 400.0, 36.0, 0.0),
    headline_small: HeadlineSmall = style(24.0, 400.0, 32.0, 0.0),
    title_large: TitleLarge = style(22.0, 400.0, 28.0, 0.0),
    title_medium: TitleMedium = style(16.0, 500.0, 24.0, 0.15),
    title_small: TitleSmall = style(14.0, 500.0, 20.0, 0.1),
    body_large: BodyLarge = style(16.0, 400.0, 24.0, 0.5),
    body_medium: BodyMedium = style(14.0, 400.0, 20.0, 0.25),
    body_small: BodySmall = style(12.0, 400.0, 16.0, 0.4),
    label_large: LabelLarge = style(14.0, 500.0, 20.0, 0.1),
    label_medium: LabelMedium = style(12.0, 500.0, 16.0, 0.5),
    label_small: LabelSmall = style(11.0, 500.0, 16.0, 0.5),
    display_large_emphasized: DisplayLargeEmphasized = style(57.0, 500.0, 64.0, -0.25),
    display_medium_emphasized: DisplayMediumEmphasized = style(45.0, 500.0, 52.0, 0.0),
    display_small_emphasized: DisplaySmallEmphasized = style(36.0, 500.0, 44.0, 0.0),
    headline_large_emphasized: HeadlineLargeEmphasized = style(32.0, 500.0, 40.0, 0.0),
    headline_medium_emphasized: HeadlineMediumEmphasized = style(28.0, 500.0, 36.0, 0.0),
    headline_small_emphasized: HeadlineSmallEmphasized = style(24.0, 500.0, 32.0, 0.0),
    title_large_emphasized: TitleLargeEmphasized = style(22.0, 500.0, 28.0, 0.0),
    title_medium_emphasized: TitleMediumEmphasized = style(16.0, 700.0, 24.0, 0.15),
    title_small_emphasized: TitleSmallEmphasized = style(14.0, 700.0, 20.0, 0.1),
    body_large_emphasized: BodyLargeEmphasized = style(16.0, 500.0, 24.0, 0.5),
    body_medium_emphasized: BodyMediumEmphasized = style(14.0, 500.0, 20.0, 0.25),
    body_small_emphasized: BodySmallEmphasized = style(12.0, 500.0, 16.0, 0.4),
    label_large_emphasized: LabelLargeEmphasized = style(14.0, 700.0, 20.0, 0.1),
    label_medium_emphasized: LabelMediumEmphasized = style(12.0, 700.0, 16.0, 0.5),
    label_small_emphasized: LabelSmallEmphasized = style(11.0, 700.0, 16.0, 0.5),
}

impl Default for Typography {
    fn default() -> Self {
        Self::with_font_family(Family::Sans)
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
