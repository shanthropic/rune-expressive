// Copyright 2021 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Inherited contracts and native Surface drawing from Material3 1.6.0-alpha03,
//! revision `eb1a68925b0b9759246783c594a7533e600dbc8c`.
//! Sources: `Surface.kt`, `internal/ProvideContentColorTextStyle.kt`, and foundation `BorderRenderer.kt`.

use std::cell::{OnceCell, RefCell};
use std::sync::atomic::{AtomicU64, Ordering};

use rune::{Color, Cx, El, Provided, Shadow};

use crate::color::{ContentColor, content_color_for};
use crate::elevation::{
    AbsoluteTonalElevation, accumulated_tonal_elevation, apply_tonal_elevation,
};
use crate::shape::{Shape, ShapeConversionError};
use crate::typography::{DEFAULT_LAYOUT_DEFAULTS, TextStyleOverride};

use super::{ThemeValues, retained_value};

/// Why a native surface decoration could not be applied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceApplyError {
    /// Invalid geometry or a shape Rune's native primitives cannot represent.
    Shape(ShapeConversionError),
    /// Device scale and the scaled bounds must be finite and positive.
    InvalidDeviceScale,
    /// Border width must remain finite at the supplied scale.
    InvalidBorderWidth,
    /// Shadow geometry and color must be finite, with nonnegative blur.
    InvalidShadow,
}

impl std::fmt::Display for SurfaceApplyError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Shape(error) => std::fmt::Display::fmt(error, formatter),
            Self::InvalidDeviceScale => formatter
                .write_str("surface device scale and scaled bounds must be finite and positive"),
            Self::InvalidBorderWidth => formatter.write_str("surface border width must be finite"),
            Self::InvalidShadow => {
                formatter.write_str("surface shadow must be finite with nonnegative blur")
            }
        }
    }
}

impl std::error::Error for SurfaceApplyError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Shape(error) => Some(error),
            _ => None,
        }
    }
}

impl From<ShapeConversionError> for SurfaceApplyError {
    fn from(error: ShapeConversionError) -> Self {
        Self::Shape(error)
    }
}

/// Material surface colors, tonal elevation, and native drawing options.
///
/// The default is a rectangular, zero-elevation surface using the active scheme's surface color.
#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceStyle {
    /// `None` uses the active scheme's surface role.
    pub color: Option<Color>,
    /// `None` resolves the semantic foreground or inherits the content color.
    pub content_color: Option<Color>,
    pub tonal_elevation_dp: f32,
    pub shape: Shape,
    /// Solid border `(width_dp, color)`. Zero is a one-device-pixel hairline.
    pub border: Option<(f32, Color)>,
    /// Caller-supplied Rune decoration, independent of tonal elevation.
    /// This is not an Android elevation shadow or an official Material shadow recipe.
    pub shadow: Option<Shadow>,
}

impl Default for SurfaceStyle {
    fn default() -> Self {
        Self {
            color: None,
            content_color: None,
            tonal_elevation_dp: 0.0,
            shape: Shape::Rectangle,
            border: None,
            shadow: None,
        }
    }
}

/// Wraps content in a native surface at its final logical-point `size`.
///
/// A fresh outer box paints the background and optional caller-supplied Rune shadow; an inner
/// box clips content and bounded indications. The optional border draws last, above the content.
/// Border widths follow Compose: zero is a device-pixel hairline, positive widths round up to
/// device pixels, and negative widths draw nothing. The border takes no layout space.
/// Rune still rasterizes the rounded ring and snaps the box edges; this is not Skia pixel parity.
///
/// Both boxes retain the supplied size, so rebuild with the final size and current device scale
/// after resizing. Apply the surface's key, position, direction, and transforms to the returned
/// outer box; the supplied element is content, with its own layout and decorations. Shape corners
/// stay logical for Rune's RTL mirroring. Do not enable continuous corners on the surface.
/// Unsupported outlines return an error instead of a mismatched fill, clip, or shadow caster.
///
/// `background` should be the value returned by [`SurfaceScope::provide`] so accumulated tonal
/// elevation is reflected. The supplied shadow follows Rune's box-shadow rendering, including
/// its translucent-fill behavior. There is no conversion from tonal dp to an Android shadow.
/// Rune may use a uniform interior cutout for a translucent surface's shadow even with mixed
/// corner radii. Use an opaque surface when that renderer limitation is unacceptable.
/// Native clip precision, rounded-corner hit testing, and animation limits are documented in
/// [`crate::shape`]. This drawing adapter supplies no click handlers or expanded hit targets.
pub fn apply_surface(
    content: El,
    background: Color,
    shape: &Shape,
    size: [f32; 2],
    border: Option<(f32, Color)>,
    shadow: Option<Shadow>,
    device_scale: f32,
) -> Result<El, SurfaceApplyError> {
    native_surface(shape, size, border, shadow, device_scale, || {
        (content, background)
    })
}

/// Round inset borders up to whole device pixels. A hairline occupies one pixel.
/// Rune floors border widths, so keep the logical width at or above that count.
pub(crate) fn surface_border(
    border: Option<(f32, Color)>,
    size: [f32; 2],
    device_scale: f32,
) -> Result<Option<(f32, Color)>, SurfaceApplyError> {
    let Some((width, color)) = border else {
        return Ok(None);
    };
    if !width.is_finite() {
        return Err(SurfaceApplyError::InvalidBorderWidth);
    }
    if width < 0.0 {
        return Ok(None);
    }
    let pixels = if width == 0.0 {
        1.0
    } else {
        (width * device_scale).ceil()
    }
    .min((size[0].min(size[1]) * device_scale * 0.5).ceil());
    let mut width = pixels / device_scale;
    if !width.is_finite() {
        return Err(SurfaceApplyError::InvalidBorderWidth);
    }
    if width * device_scale < pixels {
        width = width.next_up();
    }
    Ok(Some((width, color)))
}

fn native_surface(
    shape: &Shape,
    size: [f32; 2],
    border: Option<(f32, Color)>,
    shadow: Option<Shadow>,
    device_scale: f32,
    build: impl FnOnce() -> (El, Color),
) -> Result<El, SurfaceApplyError> {
    let corners = shape.rune_element_corners(size)?;
    if !device_scale.is_finite()
        || device_scale <= 0.0
        || size.iter().any(|value| {
            let pixels = value * device_scale;
            !pixels.is_finite() || pixels <= 0.0
        })
    {
        return Err(SurfaceApplyError::InvalidDeviceScale);
    }
    if shadow.is_some_and(|shadow| {
        [
            shadow.x,
            shadow.y,
            shadow.blur,
            shadow.spread,
            shadow.color.r,
            shadow.color.g,
            shadow.color.b,
            shadow.color.a,
        ]
        .iter()
        .any(|value| !value.is_finite())
            || shadow.blur < 0.0
            || [shadow.x, shadow.y, shadow.blur, shadow.spread]
                .iter()
                .any(|value| !(value * device_scale).is_finite())
            || !(shadow.x.abs() + shadow.y.abs() + shadow.spread.max(0.0) + shadow.blur * 1.5)
                .is_finite()
    }) {
        return Err(SurfaceApplyError::InvalidShadow);
    }
    let border = surface_border(border, size, device_scale)?;

    let (content, background) = build();
    let mut inner = rune::el()
        .size(size[0], size[1])
        .corners(corners)
        .clip_corners(corners)
        .child(content);
    if let Some((width, color)) = border {
        inner = inner.child(
            rune::el()
                .absolute(0.0, 0.0)
                .size(size[0], size[1])
                .corners(corners)
                .border(width, color)
                .a11y_hidden(),
        );
    }
    // Rune clips an element's own shadow; only the inner box owns the content clip.
    let mut outer = rune::el()
        .size(size[0], size[1])
        .min_w(size[0])
        .max_w(size[0])
        .min_h(size[1])
        .max_h(size[1])
        .corners(corners)
        .fill(background)
        .child(inner);
    if let Some(shadow) = shadow {
        outer = outer.box_shadow(shadow);
    }
    Ok(outer)
}

/// One persistent `ProvideTextStyle` boundary, merging only specified attributes.
///
/// Retain one per site in application state. Its `Provided<TextStyleOverride>` is
/// reused while the merged value is equal, so unchanged descendants can reuse memos.
#[derive(Default)]
pub struct TextStyleScope {
    value: RefCell<Option<Provided<TextStyleOverride>>>,
    content_color: RefCell<Option<Provided<ContentColor>>>,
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

    /// Provides content color and a merged text style, matching `ProvideContentColorTextStyle`.
    /// The color remains a separate fallback: a specified text-style color still wins for text.
    /// Retain this scope per boundary so both providers reuse their identities while unchanged.
    pub fn provide_content_color<S: 'static, R>(
        &self,
        cx: &mut Cx<S>,
        content_color: Color,
        style: TextStyleOverride,
        build: impl FnOnce(&mut Cx<S>) -> R,
    ) -> R {
        let color = retained_value(&self.content_color, ContentColor(content_color));
        cx.provide(&color, |cx| self.provide(cx, style, build))
    }
}

/// Persistent content-color and tonal-elevation providers for one surface boundary.
///
/// [`Self::provide_surface`] builds the native fill, border, shadow, and supported rounded clip.
/// The caller owns interaction and semantics. Retain one scope per site.
#[derive(Default)]
pub struct SurfaceScope {
    content_color: RefCell<Option<Provided<ContentColor>>>,
    elevation: RefCell<Option<Provided<AbsoluteTonalElevation>>>,
    layout_key: OnceCell<String>,
}

impl SurfaceScope {
    pub fn new() -> Self {
        Self::default()
    }

    // Providers are replaced when inherited colors or elevation change.
    // Retain layout identity independently so focused descendants survive.
    pub(crate) fn layout_key(&self) -> &str {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        self.layout_key
            .get_or_init(|| format!("material-surface-{}", NEXT.fetch_add(1, Ordering::Relaxed)))
    }

    /// Adds the local elevation and supplies the semantic or explicit content color.
    /// `build` receives the background after applying the inherited overlay policy.
    /// Negative or non-finite elevation contributes zero. Overflow saturates to a finite total.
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

    /// Builds content with the surface's foreground and accumulated tonal elevation in scope,
    /// then wraps it in the native drawing layers described by [`apply_surface`].
    ///
    /// Invalid drawing parameters are rejected before invoking `build` or updating providers.
    /// The content uses Rune layout; input blocking, semantics, and minimum interactive sizing
    /// belong to the caller. Raw Rune text and icons still need the theme's explicit adapters.
    pub fn provide_surface<S: 'static>(
        &self,
        cx: &mut Cx<S>,
        style: &SurfaceStyle,
        size: [f32; 2],
        build: impl FnOnce(&mut Cx<S>, Color) -> El,
    ) -> Result<El, SurfaceApplyError> {
        let color = style
            .color
            .unwrap_or_else(|| ThemeValues::current(cx).color_scheme.surface);
        native_surface(
            &style.shape,
            size,
            style.border,
            style.shadow,
            cx.env().scale,
            || {
                self.provide(
                    cx,
                    color,
                    style.content_color,
                    style.tonal_elevation_dp,
                    |cx, background| (build(cx, background), background),
                )
            },
        )
    }
}
