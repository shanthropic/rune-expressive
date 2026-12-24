//! Static Material text backed by Rune's selectable text element.

use rune::{Cx, El, IntoTextStr};

use crate::theme::MaterialExpressiveTheme;
use crate::typography::{TextLayoutError, TextLayoutOptions, TextStyleOverride, TypographyStyle};

/// Creates body-large text using the active theme and Material's default layout policy.
///
/// Returns `None` outside a [`MaterialExpressiveTheme`] scope. Invalid runtime text metrics are
/// returned as `Some(Err(_))`.
/// Rune's compact text storage preserves `TextStr::Static` and `Rc<str>` without copying and
/// stores short strings inline (up to 22 UTF-8 bytes on 64-bit, 10 on 32-bit/`wasm32`); longer
/// `&str` slices allocate `TextStr::Owned`.
pub fn text<S: 'static>(
    cx: &Cx<S>,
    content: impl IntoTextStr,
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
    content: impl IntoTextStr,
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
    content: impl IntoTextStr,
    style: TypographyStyle,
    options: TextLayoutOptions,
) -> Option<Result<El, TextLayoutError>> {
    MaterialExpressiveTheme::apply_style_with_layout(cx, style, options, rune::text(content))
}
