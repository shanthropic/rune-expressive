// Copyright 2023 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Call-site options from Material3 Text.kt and foundation LayoutUtils.kt /
//! MinLinesConstrainer.kt at AndroidX revision eb1a68925b0b9759246783c594a7533e600dbc8c.

use rune::text::{RichLayoutOptions, measure_with};
use rune::{Align, Color, Cx, El, LineHeightMode, TextStyle};

use super::TextStyleOverride;

/// Overflow policy for one static text call. See [`TextLayoutOptions`] for supported combinations.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextOverflow {
    /// Clip to the text element's rectangle, without adding an ellipsis.
    #[default]
    Clip,
    /// Replace the overflowing end with an ellipsis.
    Ellipsis,
    /// Replace the overflowing middle with an ellipsis; supported for one displayed line.
    MiddleEllipsis,
    /// Replace the overflowing start with an ellipsis; supported for one displayed line.
    StartEllipsis,
    /// Leave text unclipped and unelided. Ancestor clips still apply.
    Visible,
}

/// Why a text call cannot be represented by the pinned Rune API.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextLayoutError {
    /// Counts must satisfy 1 <= min <= max, and fit Rune's unsigned 32-bit line count.
    InvalidLineRange,
    /// Rune cannot cap the number of laid-out lines without inserting an ellipsis.
    LineLimitRequiresEllipsis,
    /// Rune needs an explicit line limit to elide wrapped text.
    EllipsisRequiresLineLimit,
    /// Android only supports start/middle ellipsis for a single displayed line.
    MultilineEllipsisUnsupported,
    /// Font metrics, scaling or the computed minimum height are invalid or unrepresentable.
    InvalidMetrics,
}

impl std::fmt::Display for TextLayoutError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::InvalidLineRange => "text line counts must satisfy 1 <= min <= max <= u32::MAX",
            Self::LineLimitRequiresEllipsis => "Rune line limits require an ellipsis overflow mode",
            Self::EllipsisRequiresLineLimit => {
                "wrapped ellipsis requires an explicit maximum line count"
            }
            Self::MultilineEllipsisUnsupported => {
                "start and middle ellipsis require one displayed line"
            }
            Self::InvalidMetrics => {
                "text metrics, scale or minimum height are invalid or unrepresentable"
            }
        })
    }
}

impl std::error::Error for TextLayoutError {}

/// Layout options for one Material `Text` call, independent of inherited text styles.
///
/// Defaults match Material: soft wrapping, clip overflow, one minimum line, unlimited maximum.
/// [`El::wrap_anywhere`] prefers normal word breaks and splits overlong words when needed,
/// including before a line limit. Unlike Compose, it also lowers the minimum content width.
/// `Clip` and `Visible` require an unlimited maximum: Rune's native line limit always elides.
/// Wrapped ellipsis requires a finite maximum. Start/middle ellipsis require one displayed line;
/// disabling soft wrap with any ellipsis forces one displayed line, as Compose's `finalMaxLines`
/// does. With clip/visible overflow, disabling wrapping retains authored hard line breaks.
///
/// Minimum-line reservation follows Compose's one/two reference-line measurement, using Rune's
/// resolved base font and run-height mode. Rune measures in logical points; the resulting height
/// rounds to device pixels. Font fallback, mixed-size spans, inline boxes and Android paragraph
/// edges can differ from that reference height. This is minimum space, not a fixed line pitch.
///
/// Apply to a freshly built, unpadded [`rune::text()`] or [`rune::rich()`] element before custom
/// clipping or native truncation. Supply a bounded width for wrapping/elision; Rune does not
/// derive the ellipsis line count from a height constraint. Place padding and unrelated minimum
/// sizes on a containing element. The adapter keeps Rune's source string, spans, handlers,
/// selection and accessibility. It does not implement `TextField`: use the style helpers with
/// Rune's input and `auto_grow` APIs for editing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextLayoutOptions {
    pub soft_wrap: bool,
    pub overflow: TextOverflow,
    /// Optional logical horizontal alignment for this text call.
    pub text_align: Option<Align>,
    /// Rune's paragraph line-height/run alignment mode; this is not AndroidX's
    /// line-height style alignment, trim, or minimum mode.
    pub line_height_mode: LineHeightMode,
    /// Minimum reserved lines; one keeps Rune's intrinsic height without an extra constraint.
    pub min_lines: usize,
    /// `None` is unlimited. A specified maximum must be positive and at least `min_lines`.
    pub max_lines: Option<usize>,
}

impl Default for TextLayoutOptions {
    fn default() -> Self {
        Self {
            soft_wrap: true,
            overflow: TextOverflow::Clip,
            text_align: None,
            line_height_mode: LineHeightMode::Absolute,
            min_lines: 1,
            max_lines: None,
        }
    }
}

impl TextLayoutOptions {
    /// Applies a final merged style and this call's layout, including system font scaling.
    ///
    /// Resolve the supplied style or ambient style first, then merge explicit attributes.
    /// Pass that same final style here so minimum-line metrics and glyphs use the same font.
    /// Unspecified style color falls back to `fallback_color`; an explicit transparent color wins.
    /// Unsupported combinations return an error before modifying the element.
    pub fn apply<S: 'static>(
        self,
        cx: &Cx<S>,
        text: El,
        style: TextStyleOverride,
        fallback_font: TextStyle,
        fallback_color: Color,
    ) -> Result<El, TextLayoutError> {
        self.apply_with_scale(
            cx,
            text,
            style,
            fallback_font,
            fallback_color,
            cx.system_text_scale(),
        )
    }

    /// Applies the same call without system scaling, retaining device-pixel height rounding.
    pub fn apply_unscaled<S: 'static>(
        self,
        cx: &Cx<S>,
        text: El,
        style: TextStyleOverride,
        fallback_font: TextStyle,
        fallback_color: Color,
    ) -> Result<El, TextLayoutError> {
        self.apply_with_scale(cx, text, style, fallback_font, fallback_color, 1.0)
    }

    fn apply_with_scale<S: 'static>(
        self,
        cx: &Cx<S>,
        text: El,
        style: TextStyleOverride,
        fallback_font: TextStyle,
        fallback_color: Color,
        scale: f32,
    ) -> Result<El, TextLayoutError> {
        let lines = self.validate()?;
        let device_scale = cx.env().scale;
        let font = style.resolve_scaled_font(fallback_font, scale, device_scale)?;
        let min_height = if self.min_lines > 1 {
            Some(minimum_height(
                font,
                self.line_height_mode,
                self.min_lines,
                device_scale,
            )?)
        } else {
            None
        };
        let text = style.apply_resolved(cx, text, font, fallback_color, self.line_height_mode);
        let text = match self.overflow {
            TextOverflow::Clip => text.clip_corners([0.0; 4]),
            TextOverflow::Visible => text,
            TextOverflow::Ellipsis => text.truncate(),
            TextOverflow::MiddleEllipsis => text.elide_middle(),
            TextOverflow::StartEllipsis => text.elide_head(),
        }
        .max_lines(lines.unwrap_or(0));
        // Rune's truncate clears emergency breaks and max_lines enables wrapping, even for 0.
        let mut text = if self.soft_wrap {
            text.wrap_anywhere()
        } else {
            text.nowrap()
        };
        if let Some(align) = self.text_align {
            text = text.align(align);
        }
        if let Some(height) = min_height {
            text = text.min_h(height);
        }
        Ok(text)
    }

    fn validate(self) -> Result<Option<usize>, TextLayoutError> {
        if self.min_lines == 0
            || self.min_lines > u32::MAX as usize
            || self
                .max_lines
                .is_some_and(|max| max < self.min_lines || max > u32::MAX as usize)
        {
            return Err(TextLayoutError::InvalidLineRange);
        }
        let ellipsis = !matches!(self.overflow, TextOverflow::Clip | TextOverflow::Visible);
        if !ellipsis && self.max_lines.is_some() {
            return Err(TextLayoutError::LineLimitRequiresEllipsis);
        }
        let lines = if ellipsis && !self.soft_wrap {
            Some(1)
        } else {
            self.max_lines
        };
        if ellipsis && lines.is_none() {
            return Err(TextLayoutError::EllipsisRequiresLineLimit);
        }
        if matches!(
            self.overflow,
            TextOverflow::StartEllipsis | TextOverflow::MiddleEllipsis
        ) && lines != Some(1)
        {
            return Err(TextLayoutError::MultilineEllipsisUnsupported);
        }
        Ok(lines)
    }
}

#[cfg(test)]
#[path = "text_layout_tests.rs"]
mod tests;

fn minimum_height(
    font: TextStyle,
    mode: LineHeightMode,
    lines: usize,
    device_scale: f32,
) -> Result<f32, TextLayoutError> {
    if lines == 0 {
        return Err(TextLayoutError::InvalidMetrics);
    }
    let options = RichLayoutOptions::new().line_height_mode(mode);
    let one = measure_with("HHHHHHHHHH", &[], font, None, options).1;
    let two = measure_with("HHHHHHHHHH\nHHHHHHHHHH", &[], font, None, options).1;
    if !one.is_finite() || one < 0.0 || !two.is_finite() || two < one {
        return Err(TextLayoutError::InvalidMetrics);
    }
    let height = f64::from(one) + (f64::from(two) - f64::from(one)) * (lines - 1) as f64;
    let height = ((height * f64::from(device_scale)).round() / f64::from(device_scale)) as f32;
    if !(height * device_scale).is_finite() {
        return Err(TextLayoutError::InvalidMetrics);
    }
    Ok(height)
}
