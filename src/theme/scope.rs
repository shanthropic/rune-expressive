//! Shared inherited contracts used by theme boundaries and future components.

use std::cell::RefCell;

use rune::{Color, Cx, Provided};

use crate::color::{ContentColor, content_color_for};
use crate::elevation::{
    AbsoluteTonalElevation, accumulated_tonal_elevation, apply_tonal_elevation,
};
use crate::typography::{DEFAULT_LAYOUT_DEFAULTS, TextStyleOverride};

use super::retained_value;

/// One persistent `ProvideTextStyle` boundary, merging only specified attributes.
///
/// Retain one per site in application state. Its `Provided<TextStyleOverride>` is
/// reused while the merged value is equal, so unchanged descendants can reuse memos.
#[derive(Default)]
pub struct TextStyleScope {
    value: RefCell<Option<Provided<TextStyleOverride>>>,
}

impl TextStyleScope {
    pub fn new() -> Self {
        Self::default()
    }

    /// The active partial style, with Material's paragraph metadata outside a scope.
    pub fn current<S: 'static>(cx: &Cx<S>) -> TextStyleOverride {
        cx.provided::<TextStyleOverride>().map_or(
            TextStyleOverride {
                layout_defaults: Some(DEFAULT_LAYOUT_DEFAULTS),
                ..TextStyleOverride::default()
            },
            |style| *style,
        )
    }

    pub fn provide<S: 'static, R>(
        &self,
        cx: &mut Cx<S>,
        value: TextStyleOverride,
        build: impl FnOnce(&mut Cx<S>) -> R,
    ) -> R {
        let merged = retained_value(&self.value, Self::current(cx).merge(value));
        cx.provide(&merged, build)
    }
}

/// Persistent content-color and tonal-elevation providers for one surface boundary.
///
/// This supplies foundation values and the resolved background color; the caller
/// owns drawing, clipping, shadows and input behavior. Retain one scope per site.
#[derive(Default)]
pub struct SurfaceScope {
    content_color: RefCell<Option<Provided<ContentColor>>>,
    elevation: RefCell<Option<Provided<AbsoluteTonalElevation>>>,
}

impl SurfaceScope {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds the local elevation and supplies the semantic or explicit content color.
    /// `build` receives the background after applying the inherited overlay policy.
    /// Invalid elevation contributes zero; overflow saturates to a finite total.
    pub fn provide<S: 'static, R>(
        &self,
        cx: &mut Cx<S>,
        color: Color,
        content_color: Option<Color>,
        tonal_elevation_dp: f32,
        build: impl FnOnce(&mut Cx<S>, Color) -> R,
    ) -> R {
        let content_color = retained_value(
            &self.content_color,
            ContentColor(content_color.unwrap_or_else(|| content_color_for(cx, color))),
        );
        let total =
            accumulated_tonal_elevation(AbsoluteTonalElevation::current(cx), tonal_elevation_dp);
        let elevation = retained_value(&self.elevation, AbsoluteTonalElevation(total));
        let background = apply_tonal_elevation(cx, color, total);
        cx.provide(&content_color, |cx| {
            cx.provide(&elevation, |cx| build(cx, background))
        })
    }
}
