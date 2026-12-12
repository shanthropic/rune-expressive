//! Static Material text backed by Rune's selectable text element.

use rune::{Cx, El};

use crate::theme::MaterialExpressiveTheme;
use crate::typography::{TextLayoutError, TextLayoutOptions, TextStyleOverride, TypographyStyle};

/// Creates body-large text using the active theme and Material's default layout policy.
///
/// Returns `None` outside a [`MaterialExpressiveTheme`] scope. Invalid runtime text metrics are
/// returned as `Some(Err(_))`.
pub fn text<S: 'static>(
    cx: &Cx<S>,
    content: impl Into<String>,
) -> Option<Result<El, TextLayoutError>> {
    MaterialExpressiveTheme::apply_body_large_with_layout(
        cx,
        TextLayoutOptions::default(),
        rune::text(content),
    )
}

/// Creates text by merging the supplied attributes over the active text style.
///
/// Returns `None` outside a theme scope. Unsupported Rune layout combinations are returned as
/// `Some(Err(_))`; no layout options are silently discarded.
pub fn with_override<S: 'static>(
    cx: &Cx<S>,
    content: impl Into<String>,
    style: TextStyleOverride,
    options: TextLayoutOptions,
) -> Option<Result<El, TextLayoutError>> {
    MaterialExpressiveTheme::apply_text_style_with_layout(cx, style, options, rune::text(content))
}

/// Creates text with a complete replacement style, matching Material `Text(style)` semantics.
///
/// Returns `None` outside a theme scope. The supplied style replaces inherited font attributes;
/// its unspecified color still uses the current content color.
pub fn with_style<S: 'static>(
    cx: &Cx<S>,
    content: impl Into<String>,
    style: TypographyStyle,
    options: TextLayoutOptions,
) -> Option<Result<El, TextLayoutError>> {
    MaterialExpressiveTheme::apply_style_with_layout(cx, style, options, rune::text(content))
}
