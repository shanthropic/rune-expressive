//! Material Expressive defaults and Rune subtree scope.

use std::cell::RefCell;

use rune::{Color, Cx, El, Provided, SelectionStyle};

use crate::typography::TypographyStyle;
use crate::{ColorScheme, MotionScheme, Shapes, Typography};

pub use crate::interaction::TextSelectionColors;

/// Stable overrides for a Material Expressive subtree.
///
/// Clone and reuse a theme handle across view builds. The first Expressive scope uses
/// AndroidX defaults for omitted slots; nested Expressive scopes inherit their parent.
#[derive(Clone, Default)]
pub struct MaterialExpressiveTheme {
    color_scheme: Option<Provided<ColorScheme>>,
    motion_scheme: Option<Provided<MotionScheme>>,
    shapes: Option<Provided<Shapes>>,
    typography: Option<Provided<Typography>>,
    /// Keeps the derived handle stable while the active primary color is unchanged.
    derived_selection_colors: RefCell<Option<(Color, Provided<TextSelectionColors>)>>,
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

    /// Builds a subtree with this stable theme handle and its resolved slots in scope.
    ///
    /// Rune does not inherit text styles. Apply [`Self::apply_body_large`] to each text
    /// element that should use Material's default; styling a container does not style its children.
    pub fn provide<S: 'static, R>(
        theme: &Provided<Self>,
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
        let selection_colors = theme.selection_colors_for(&color_scheme);

        cx.provide(theme, |cx| {
            cx.provide(&color_scheme, |cx| {
                cx.provide(&motion_scheme, |cx| {
                    cx.provide(&shapes, |cx| {
                        cx.provide(&typography, |cx| cx.provide(&selection_colors, build))
                    })
                })
            })
        })
    }

    /// Applies the active theme's body-large default with system scaling and absolute line height.
    pub fn apply_body_large<S: 'static>(cx: &Cx<S>, text: El) -> Option<El> {
        let typography = cx.provided::<Typography>()?;
        Some(typography.body_large.apply_to(cx, text))
    }

    /// Applies the supplied style in a Material scope with system scaling and absolute line height.
    pub fn apply_style<S: 'static>(cx: &Cx<S>, style: TypographyStyle, text: El) -> Option<El> {
        let _typography = cx.provided::<Typography>()?;
        Some(style.apply_to(cx, text))
    }

    /// Applies the supplied style in a Material scope without system scaling.
    pub fn apply_style_unscaled<S: 'static>(
        cx: &Cx<S>,
        style: TypographyStyle,
        text: El,
    ) -> Option<El> {
        let _typography = cx.provided::<Typography>()?;
        Some(style.apply_unscaled(text))
    }

    /// Material's selection handle and 40% primary highlight for the active theme scope.
    pub fn selection_colors<S: 'static>(cx: &Cx<S>) -> Option<TextSelectionColors> {
        cx.provided::<TextSelectionColors>().map(|colors| *colors)
    }

    /// Rune's per-element selection style matching Material's theme selection highlight.
    pub fn selection_style<S: 'static>(cx: &Cx<S>) -> Option<SelectionStyle> {
        Self::selection_colors(cx).map(|colors| SelectionStyle::new(colors.background))
    }

    fn selection_colors_for(
        &self,
        color_scheme: &Provided<ColorScheme>,
    ) -> Provided<TextSelectionColors> {
        let primary = color_scheme.primary;
        let mut cached = self.derived_selection_colors.borrow_mut();
        if let Some((cached_primary, colors)) = cached.as_ref()
            && *cached_primary == primary
        {
            return colors.clone();
        }

        let colors = Provided::new(TextSelectionColors::from_primary(primary));
        *cached = Some((primary, colors.clone()));
        colors
    }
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
