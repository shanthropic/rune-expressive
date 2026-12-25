//! Material Expressive defaults and Rune subtree scope, following AndroidX
//! Material3 1.6.0-alpha03 `MaterialTheme.kt` and `Text.kt`.

use std::cell::RefCell;

use rune::{Color, Cx, El, Provided, SelectionStyle, TextStyle};

use crate::color::{ColorRole, ColorScheme, ContentColor};
use crate::interaction::provide_default_indication;
use crate::motion::{MotionRole, MotionScheme, MotionSpec};
use crate::shape::{Shape, ShapeRole, Shapes};
use crate::typography::{
    TextLayoutError, TextLayoutOptions, TextStyleOverride, Typography, TypographyRole,
    TypographyStyle,
};

mod scope;

pub use crate::interaction::TextSelectionColors;
pub use scope::SurfaceApplyError;
pub use scope::SurfaceScope;
pub use scope::SurfaceStyle;
pub use scope::TextStyleScope;
pub use scope::apply_surface;
pub(crate) use scope::surface_border;

/// Resolved Material values. The handles are the same ones exposed to typed Rune readers.
///
/// Use [`Self::current`] in a view or `rune::provided::<ThemeValues>()` in a deferred
/// row built under a theme. Use [`MaterialExpressiveTheme::provide`] for overrides so
/// selection and the inherited text style update with their schemes.
#[derive(Clone, Debug)]
pub struct ThemeValues {
    pub color_scheme: Provided<ColorScheme>,
    pub motion_scheme: Provided<MotionScheme>,
    pub shapes: Provided<Shapes>,
    pub typography: Provided<Typography>,
}

impl ThemeValues {
    /// Reads the nearest resolved theme as a unit. Use a nested
    /// [`MaterialExpressiveTheme::provide`] to change any of its slots.
    /// Outside a theme, individual providers take precedence over Material's light
    /// colors, standard motion, default shapes and typography.
    pub fn current<S: 'static>(cx: &Cx<S>) -> Self {
        if let Some(values) = cx.provided::<Self>() {
            return (*values).clone();
        }
        STANDARD.with(|defaults| Self {
            color_scheme: cx
                .provided()
                .unwrap_or_else(|| defaults.color_scheme.clone()),
            motion_scheme: cx
                .provided()
                .unwrap_or_else(|| defaults.motion_scheme.clone()),
            shapes: cx.provided().unwrap_or_else(|| defaults.shapes.clone()),
            typography: cx.provided().unwrap_or_else(|| defaults.typography.clone()),
        })
    }

    pub fn color(&self, role: ColorRole) -> Color {
        self.color_scheme.color(role)
    }

    pub fn motion(&self, role: MotionRole) -> MotionSpec {
        self.motion_scheme.get(role)
    }

    pub fn shape(&self, role: ShapeRole) -> Shape {
        self.shapes.get(role)
    }

    pub fn text_style(&self, role: TypographyRole) -> TypographyStyle {
        self.typography.get(role)
    }
}

impl PartialEq for ThemeValues {
    fn eq(&self, other: &Self) -> bool {
        fn same<T: PartialEq + 'static>(a: &Provided<T>, b: &Provided<T>) -> bool {
            a.ptr_eq(b) || **a == **b
        }
        same(&self.color_scheme, &other.color_scheme)
            && same(&self.motion_scheme, &other.motion_scheme)
            && same(&self.shapes, &other.shapes)
            && same(&self.typography, &other.typography)
    }
}

// A bare public configuration or provider cannot establish LocalUsingExpressiveTheme.
struct ExpressiveBoundary;

// Compose SpanStyle defaults for attributes absent even after the call-site merge.
const DEFAULT_FONT: TextStyle = TextStyle::new(14.0, 400.0);

thread_local! {
    static STANDARD: ThemeValues = ThemeValues {
        color_scheme: Provided::new(ColorScheme::light()),
        motion_scheme: Provided::new(MotionScheme::standard()),
        shapes: Provided::new(Shapes::default()),
        typography: Provided::new(Typography::default()),
    };
    static EXPRESSIVE: ThemeValues = ThemeValues {
        color_scheme: Provided::new(ColorScheme::expressive_light()),
        motion_scheme: Provided::new(MotionScheme::expressive()),
        ..STANDARD.with(Clone::clone)
    };
}

/// Shareable overrides for Material Expressive subtrees.
///
/// Retain a `Provided<MaterialExpressiveTheme>` in application state and a separate
/// [`ThemeScope`] for each boundary. The first Expressive scope uses AndroidX defaults
/// for omitted slots; nested Expressive scopes inherit their parent.
/// The text helpers return `None` outside a [`Self::provide`] boundary. Layout helpers
/// report unsupported layout or metrics as `Some(Err(_))`.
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
pub struct ThemeScope {
    boundary: Provided<ExpressiveBoundary>,
    values: RefCell<Option<Provided<ThemeValues>>>,
    selection_colors: RefCell<Option<Provided<TextSelectionColors>>>,
    text_style: TextStyleScope,
}

impl Default for ThemeScope {
    fn default() -> Self {
        Self {
            boundary: Provided::new(ExpressiveBoundary),
            values: RefCell::default(),
            selection_colors: RefCell::default(),
            text_style: TextStyleScope::default(),
        }
    }
}

impl ThemeScope {
    pub fn new() -> Self {
        Self::default()
    }

    fn provide_values<S: 'static, R>(
        &self,
        cx: &mut Cx<S>,
        values: &Provided<ThemeValues>,
        build: impl FnOnce(&mut Cx<S>) -> R,
    ) -> R {
        cx.provide(&self.boundary, |cx| {
            cx.provide(values, |cx| {
                cx.provide(&values.color_scheme, |cx| {
                    cx.provide(&values.motion_scheme, |cx| {
                        cx.provide(&values.shapes, |cx| cx.provide(&values.typography, build))
                    })
                })
            })
        })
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
        let base = if cx.provided::<ExpressiveBoundary>().is_some() {
            ThemeValues::current(cx)
        } else {
            EXPRESSIVE.with(Clone::clone)
        };
        let values = retained_value(
            &scope.values,
            ThemeValues {
                color_scheme: theme.color_scheme.clone().unwrap_or(base.color_scheme),
                motion_scheme: theme.motion_scheme.clone().unwrap_or(base.motion_scheme),
                shapes: theme.shapes.clone().unwrap_or(base.shapes),
                typography: theme.typography.clone().unwrap_or(base.typography),
            },
        );
        let selection_colors = retained_value(
            &scope.selection_colors,
            TextSelectionColors::from_primary(values.color_scheme.primary),
        );

        cx.provide(theme, |cx| {
            scope.provide_values(cx, &values, |cx| {
                cx.provide(&selection_colors, |cx| {
                    provide_default_indication(cx, |cx| {
                        scope.text_style.provide(
                            cx,
                            values.typography.body_large.as_override(),
                            build,
                        )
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
        Self::apply_style(cx, TextStyleScope::current(cx).merge(style), text)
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
        Self::apply_style_with_layout(cx, TextStyleScope::current(cx).merge(style), options, text)
    }

    /// Applies the active merged style and per-call layout options without system text scaling.
    pub fn apply_text_style_unscaled_with_layout<S: 'static>(
        cx: &Cx<S>,
        style: TextStyleOverride,
        options: TextLayoutOptions,
        text: El,
    ) -> Option<Result<El, TextLayoutError>> {
        Self::apply_style_unscaled_with_layout(
            cx,
            TextStyleScope::current(cx).merge(style),
            options,
            text,
        )
    }

    /// Applies an explicit style, replacing the ambient style as Material's `Text(style)` does.
    ///
    /// Pass a [`TypographyStyle`] or `style.as_override().merge(attributes)` for sparse
    /// per-call attributes. Explicit color, including transparent, wins over style color,
    /// then the current content color supplies the fallback. Missing font fields use
    /// Compose defaults (14 sp, normal weight) before system scaling.
    pub fn apply_style<S: 'static>(
        cx: &Cx<S>,
        style: impl Into<TextStyleOverride>,
        text: El,
    ) -> Option<El> {
        cx.provided::<ExpressiveBoundary>()?;
        Some(
            style
                .into()
                .apply_to(cx, text, DEFAULT_FONT, ContentColor::current(cx)),
        )
    }

    /// Applies a replacement style as in [`Self::apply_style`] with per-call layout options.
    pub fn apply_style_with_layout<S: 'static>(
        cx: &Cx<S>,
        style: impl Into<TextStyleOverride>,
        options: TextLayoutOptions,
        text: El,
    ) -> Option<Result<El, TextLayoutError>> {
        cx.provided::<ExpressiveBoundary>()?;
        Some(options.apply(
            cx,
            text,
            style.into(),
            DEFAULT_FONT,
            ContentColor::current(cx),
        ))
    }

    /// Applies an explicit replacement style and per-call layout options without system scaling.
    pub fn apply_style_unscaled_with_layout<S: 'static>(
        cx: &Cx<S>,
        style: impl Into<TextStyleOverride>,
        options: TextLayoutOptions,
        text: El,
    ) -> Option<Result<El, TextLayoutError>> {
        cx.provided::<ExpressiveBoundary>()?;
        Some(options.apply_unscaled(
            cx,
            text,
            style.into(),
            DEFAULT_FONT,
            ContentColor::current(cx),
        ))
    }

    /// Applies an explicit style, replacing the ambient style without system scaling.
    pub fn apply_style_unscaled<S: 'static>(
        cx: &Cx<S>,
        style: impl Into<TextStyleOverride>,
        text: El,
    ) -> Option<El> {
        cx.provided::<ExpressiveBoundary>()?;
        Some(
            style
                .into()
                .apply_unscaled(cx, text, DEFAULT_FONT, ContentColor::current(cx)),
        )
    }

    /// Material's selection handle and 40% primary highlight for the active theme scope.
    pub fn selection_colors<S: 'static>(cx: &Cx<S>) -> Option<TextSelectionColors> {
        cx.provided::<ExpressiveBoundary>()?;
        cx.provided::<TextSelectionColors>().map(|colors| *colors)
    }

    /// Rune's per-element selection style matching Material's theme selection highlight.
    pub fn selection_style<S: 'static>(cx: &Cx<S>) -> Option<SelectionStyle> {
        Self::selection_colors(cx).map(|colors| SelectionStyle::new(colors.background))
    }
}

pub(crate) fn retained_value<T: PartialEq + 'static>(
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
