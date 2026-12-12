//! Material Expressive defaults and Rune subtree scope.

use std::cell::RefCell;

use rune::{Cx, El, Provided, SelectionStyle};

use crate::color::ContentColor;
use crate::interaction::provide_default_indication;
use crate::typography::{TextLayoutError, TextLayoutOptions, TextStyleOverride, TypographyStyle};
use crate::{ColorScheme, MotionScheme, Shapes, Typography};

mod scope;

pub use crate::interaction::TextSelectionColors;
pub use scope::SurfaceApplyError;
pub use scope::SurfaceScope;
pub use scope::SurfaceStyle;
pub use scope::TextStyleScope;
pub use scope::apply_surface;

/// Shareable overrides for Material Expressive subtrees.
///
/// Retain a `Provided<MaterialExpressiveTheme>` in application state and a separate
/// [`ThemeScope`] for each boundary. The first Expressive scope uses AndroidX defaults
/// for omitted slots; nested Expressive scopes inherit their parent.
#[derive(Clone, Default)]
pub struct MaterialExpressiveTheme {
    color_scheme: Option<Provided<ColorScheme>>,
    motion_scheme: Option<Provided<MotionScheme>>,
    shapes: Option<Provided<Shapes>>,
    typography: Option<Provided<Typography>>,
}

/// Persistent derived providers owned by one theme boundary.
///
/// Construct once per site in application state and reuse across view builds.
/// Two sites may share the same theme configuration, but must own separate scopes:
/// each inherits its own primary color and text style. Rune compares every provider
/// identity when deciding whether to reuse a memoized subtree.
#[derive(Default)]
pub struct ThemeScope {
    selection_colors: RefCell<Option<Provided<TextSelectionColors>>>,
    text_style: TextStyleScope,
}

impl ThemeScope {
    pub fn new() -> Self {
        Self::default()
    }
}

impl MaterialExpressiveTheme {
    pub fn with_color_scheme(mut self, value: ColorScheme) -> Self {
        self.color_scheme = Some(Provided::new(value));
        self
    }

    pub fn with_motion_scheme(mut self, value: MotionScheme) -> Self {
        self.motion_scheme = Some(Provided::new(value));
        self
    }

    pub fn with_shapes(mut self, value: Shapes) -> Self {
        self.shapes = Some(Provided::new(value));
        self
    }

    pub fn with_typography(mut self, value: Typography) -> Self {
        self.typography = Some(Provided::new(value));
        self
    }

    /// Builds a subtree with the resolved theme, selection, indication and merged body-large style.
    ///
    /// Keep `scope` in application state, one per boundary, even when sharing `theme`.
    /// Content color, accumulated elevation and independent interaction policies remain
    /// inherited. Rune text primitives consume the active style through
    /// [`Self::apply_body_large`] or [`Self::apply_text_style`].
    pub fn provide<S: 'static, R>(
        theme: &Provided<Self>,
        scope: &ThemeScope,
        cx: &mut Cx<S>,
        build: impl FnOnce(&mut Cx<S>) -> R,
    ) -> R {
        let nested = cx.provided::<Self>().is_some();
        let color_scheme = theme
            .color_scheme
            .clone()
            .or_else(|| {
                if nested {
                    cx.provided::<ColorScheme>()
                } else {
                    None
                }
            })
            .unwrap_or_else(default_color_scheme);
        let motion_scheme = theme
            .motion_scheme
            .clone()
            .or_else(|| {
                if nested {
                    cx.provided::<MotionScheme>()
                } else {
                    None
                }
            })
            .unwrap_or_else(default_motion_scheme);
        let shapes = theme
            .shapes
            .clone()
            .or_else(|| {
                if nested {
                    cx.provided::<Shapes>()
                } else {
                    None
                }
            })
            .unwrap_or_else(default_shapes);
        let typography = theme
            .typography
            .clone()
            .or_else(|| {
                if nested {
                    cx.provided::<Typography>()
                } else {
                    None
                }
            })
            .unwrap_or_else(default_typography);
        let selection_colors = retained_value(
            &scope.selection_colors,
            TextSelectionColors::from_primary(color_scheme.primary),
        );

        cx.provide(theme, |cx| {
            cx.provide(&color_scheme, |cx| {
                cx.provide(&motion_scheme, |cx| {
                    cx.provide(&shapes, |cx| {
                        cx.provide(&typography, |cx| {
                            cx.provide(&selection_colors, |cx| {
                                provide_default_indication(cx, |cx| {
                                    scope.text_style.provide(
                                        cx,
                                        typography.body_large.as_override(),
                                        build,
                                    )
                                })
                            })
                        })
                    })
                })
            })
        })
    }

    /// Applies the active merged style, initialized to body-large at theme entry.
    /// Text color falls back to the current content color when unspecified by the style.
    pub fn apply_body_large<S: 'static>(cx: &Cx<S>, text: El) -> Option<El> {
        Self::apply_text_style(cx, TextStyleOverride::default(), text)
    }

    /// Applies the active body-large style with per-call Material layout options.
    pub fn apply_body_large_with_layout<S: 'static>(
        cx: &Cx<S>,
        options: TextLayoutOptions,
        text: El,
    ) -> Option<Result<El, TextLayoutError>> {
        Self::apply_text_style_with_layout(cx, TextStyleOverride::default(), options, text)
    }

    /// Merges explicit text attributes over the active style, then applies system scaling.
    pub fn apply_text_style<S: 'static>(
        cx: &Cx<S>,
        style: TextStyleOverride,
        text: El,
    ) -> Option<El> {
        let typography = cx.provided::<Typography>()?;
        Some(TextStyleScope::current(cx).merge(style).apply_to(
            cx,
            text,
            typography.body_large.font,
            ContentColor::current(cx),
        ))
    }

    /// Applies the active merged style and per-call Material layout options.
    ///
    /// Wrapping, overflow, line counts, and minimum line reservation belong to this call rather
    /// than the inherited style. Returns `None` outside a Material theme.
    pub fn apply_text_style_with_layout<S: 'static>(
        cx: &Cx<S>,
        style: TextStyleOverride,
        options: TextLayoutOptions,
        text: El,
    ) -> Option<Result<El, TextLayoutError>> {
        let typography = cx.provided::<Typography>()?;
        Some(options.apply(
            cx,
            text,
            TextStyleScope::current(cx).merge(style),
            typography.body_large.font,
            ContentColor::current(cx),
        ))
    }

    /// Applies the active merged style and per-call layout options without system text scaling.
    pub fn apply_text_style_unscaled_with_layout<S: 'static>(
        cx: &Cx<S>,
        style: TextStyleOverride,
        options: TextLayoutOptions,
        text: El,
    ) -> Option<Result<El, TextLayoutError>> {
        let typography = cx.provided::<Typography>()?;
        Some(options.apply_unscaled(
            cx,
            text,
            TextStyleScope::current(cx).merge(style),
            typography.body_large.font,
            ContentColor::current(cx),
        ))
    }

    /// Applies an explicit style, replacing the ambient style as Material's `Text(style)` does.
    /// Its unspecified color uses the current content color. System scaling is applied.
    pub fn apply_style<S: 'static>(cx: &Cx<S>, style: TypographyStyle, text: El) -> Option<El> {
        let _typography = cx.provided::<Typography>()?;
        Some(
            style
                .as_override()
                .apply_to(cx, text, style.font, ContentColor::current(cx)),
        )
    }

    /// Applies an explicit replacement style and per-call Material layout options.
    pub fn apply_style_with_layout<S: 'static>(
        cx: &Cx<S>,
        style: TypographyStyle,
        options: TextLayoutOptions,
        text: El,
    ) -> Option<Result<El, TextLayoutError>> {
        cx.provided::<Typography>()?;
        Some(options.apply(
            cx,
            text,
            style.as_override(),
            style.font,
            ContentColor::current(cx),
        ))
    }

    /// Applies an explicit replacement style and per-call layout options without system scaling.
    pub fn apply_style_unscaled_with_layout<S: 'static>(
        cx: &Cx<S>,
        style: TypographyStyle,
        options: TextLayoutOptions,
        text: El,
    ) -> Option<Result<El, TextLayoutError>> {
        cx.provided::<Typography>()?;
        Some(options.apply_unscaled(
            cx,
            text,
            style.as_override(),
            style.font,
            ContentColor::current(cx),
        ))
    }

    /// Applies an explicit style, replacing the ambient style without system scaling.
    pub fn apply_style_unscaled<S: 'static>(
        cx: &Cx<S>,
        style: TypographyStyle,
        text: El,
    ) -> Option<El> {
        let _typography = cx.provided::<Typography>()?;
        Some(
            style
                .as_override()
                .apply_unscaled(cx, text, style.font, ContentColor::current(cx)),
        )
    }

    /// Material's selection handle and 40% primary highlight for the active theme scope.
    pub fn selection_colors<S: 'static>(cx: &Cx<S>) -> Option<TextSelectionColors> {
        cx.provided::<TextSelectionColors>().map(|colors| *colors)
    }

    /// Rune's per-element selection style matching Material's theme selection highlight.
    pub fn selection_style<S: 'static>(cx: &Cx<S>) -> Option<SelectionStyle> {
        Self::selection_colors(cx).map(|colors| SelectionStyle::new(colors.background))
    }
}

fn retained_value<T: PartialEq + 'static>(
    slot: &RefCell<Option<Provided<T>>>,
    value: T,
) -> Provided<T> {
    let mut slot = slot.borrow_mut();
    if let Some(current) = slot.as_ref()
        && **current == value
    {
        return current.clone();
    }
    let current = Provided::new(value);
    *slot = Some(current.clone());
    current
}

thread_local! {
    static DEFAULT_COLOR_SCHEME: Provided<ColorScheme> = Provided::new(ColorScheme::expressive_light());
    static DEFAULT_MOTION_SCHEME: Provided<MotionScheme> = Provided::new(MotionScheme::expressive());
    static DEFAULT_SHAPES: Provided<Shapes> = Provided::new(Shapes::default());
    static DEFAULT_TYPOGRAPHY: Provided<Typography> = Provided::new(Typography::default());
}

fn default_color_scheme() -> Provided<ColorScheme> {
    DEFAULT_COLOR_SCHEME.with(Clone::clone)
}

fn default_motion_scheme() -> Provided<MotionScheme> {
    DEFAULT_MOTION_SCHEME.with(Clone::clone)
}

fn default_shapes() -> Provided<Shapes> {
    DEFAULT_SHAPES.with(Clone::clone)
}

fn default_typography() -> Provided<Typography> {
    DEFAULT_TYPOGRAPHY.with(Clone::clone)
}
