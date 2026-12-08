//! Material Expressive defaults and Rune subtree scope.

use std::cell::RefCell;

use rune::{Cx, El, Provided, SelectionStyle};

use crate::typography::TypographyStyle;
use crate::{ColorScheme, MotionScheme, Shapes, Typography};

pub use crate::interaction::TextSelectionColors;

/// Stable overrides for a Material Expressive subtree.
///
/// Clone and reuse a `Provided<MaterialExpressiveTheme>` across view builds. Omitted slots inherit
/// their enclosing Rune scope, falling back to AndroidX Material Expressive defaults at the root.
#[derive(Clone, Default)]
pub struct MaterialExpressiveTheme {
    color_scheme: Option<Provided<ColorScheme>>,
    motion_scheme: Option<Provided<MotionScheme>>,
    shapes: Option<Provided<Shapes>>,
    typography: Option<Provided<Typography>>,
    /// Optional explicit selection colors, normally derived from `color_scheme`.
    selection_colors: Option<Provided<TextSelectionColors>>,
    derived_selection_colors: RefCell<Option<(u64, Provided<TextSelectionColors>)>>,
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

    pub fn with_selection_colors(mut self, value: TextSelectionColors) -> Self {
        self.selection_colors = Some(Provided::new(value));
        self
    }

    pub fn with_typography(mut self, value: Typography) -> Self {
        self.typography = Some(Provided::new(value));
        self
    }

    /// Builds a subtree with this stable theme handle and its resolved slots in scope.
    pub fn provide<S: 'static, R>(
        theme: &Provided<Self>,
        cx: &mut Cx<S>,
        build: impl FnOnce(&mut Cx<S>) -> R,
    ) -> R {
        let color_scheme = theme
            .color_scheme
            .clone()
            .or_else(|| cx.provided::<ColorScheme>())
            .unwrap_or_else(default_color_scheme);
        let motion_scheme = theme
            .motion_scheme
            .clone()
            .or_else(|| cx.provided::<MotionScheme>())
            .unwrap_or_else(default_motion_scheme);
        let shapes = theme
            .shapes
            .clone()
            .or_else(|| cx.provided::<Shapes>())
            .unwrap_or_else(default_shapes);
        let typography = theme
            .typography
            .clone()
            .or_else(|| cx.provided::<Typography>())
            .unwrap_or_else(default_typography);
        let selection_colors = theme
            .selection_colors
            .clone()
            .or_else(|| cx.provided::<TextSelectionColors>())
            .unwrap_or_else(|| theme.selection_colors_for(&color_scheme));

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

    /// Material body-large typography from the active or inherited theme.
    pub fn body_large<S: 'static>(cx: &Cx<S>) -> Option<TypographyStyle> {
        cx.provided::<Typography>()
            .map(|typography| typography.body_large)
    }

    /// Applies body-large typography, including its absolute line-height mode, to a Rune element.
    pub fn apply_body_large<S: 'static>(cx: &Cx<S>, text: El) -> Option<El> {
        let typography = cx.provided::<Typography>()?;
        Some(
            typography
                .body_large
                .apply_to(text, typography.default_font_family),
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

    fn selection_colors_for(
        &self,
        color_scheme: &Provided<ColorScheme>,
    ) -> Provided<TextSelectionColors> {
        let id = color_scheme.id();
        let mut cached = self.derived_selection_colors.borrow_mut();
        if let Some((cached_id, colors)) = cached.as_ref()
            && *cached_id == id
        {
            return colors.clone();
        }

        let colors = Provided::new(TextSelectionColors::from_primary(color_scheme.primary));
        *cached = Some((id, colors.clone()));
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
