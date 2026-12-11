// Copyright 2021 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Material 3 semantic shapes from AndroidX 1.6.0-alpha03, tokens 41.1.19,
//! at `eb1a68925b0b9759246783c594a7533e600dbc8c`.
//!
//! Logical corner order is top-start, top-end, bottom-end, bottom-start.
//! Dp values map to Rune logical points; full rounding retains its 50% size
//! semantics until bounds are known. Rune element corners stay logical because
//! Rune mirrors them in RTL; standalone paint geometry resolves direction
//! explicitly. The adapters require finite, positive bounds. Rounded corners
//! beyond Rune's native radius clamp use a path outline instead. Custom outlines
//! are application-supplied Rune path builders. The rounded fallback approximates
//! each quarter-circle with one cubic (maximum radial error about 0.0273% of the
//! radius), then Rune flattens it to line segments; it is not an exact arc.
//!
//! Renderer contract at Rune `40da3c0`:
//!
//! | Outline | Fill | Child and bounded-ripple clip | Shadow caster |
//! | --- | --- | --- | --- |
//! | Rectangle / native rounded rectangle | `Shape::rect` / `rounded_rect_corners` | `El::clip_corners` (uniform: `clip_rounded`) | `El::corners` + `box_shadow` |
//! | Oversized rounded corners | Cubic path fallback | Requires expanded intersecting masks | No built-in matching caster |
//! | Cut / custom / catalog / morph path | `Shape::fill_path` | No built-in path clip | No built-in path caster |
//!
//! [`Shape::resolve_outline`] preserves the outline separately from painting.
//! [`ShapeOutline::rune_paint_corners`] reports whether Rune can use its native
//! corner primitives; [`Shape::rune_element_corners`] supplies their logical
//! counterpart for element fills and box shadows. [`Shape::clip_children`]
//! installs the corresponding child/ripple clip or returns a typed error. Put
//! outer shadows on a separate, unclipped element. These adapters describe Rune
//! geometry support, not Android shadow rendering or pixel parity: mixed clip
//! radii are packed at 0.5 or 2 device-pixel steps, capped at 254 device pixels;
//! uniform clip radii retain float precision. Re-resolve after resizing, keep
//! fill/clip geometry in sync during animation, and do not set `continuous_corners`.
//!
//! [`CompositorClip`] carries resolved geometry and can mask an existing image
//! or Rune CPU-captured subtree snapshot. It does not replace or clip a live
//! subtree in the current Rune frame.
//! `capture_subtree` masks a CPU-rendered snapshot; Rune may degrade or omit
//! some GPU-only effects in that source snapshot. It never presents that result
//! as the still-live subtree. `El::shader(ElementShader)` also draws the subtree
//! **unmasked** on CPU, when layer isolation is unavailable, or on shader failure. Rune's
//! `Compositor`, `Frame::paint_subtree_at_scale` and `Frame::draw_scaled_range_with`
//! can render into an application-owned texture for custom masking. Both routes
//! require application rendering work; neither is a built-in arbitrary-path clip
//! guarantee. `pixels_tint` masks only
//! that image, `cutout_circles` removes circular holes, and `cache`/`layer_opacity`
//! do not accept path masks. A blurred path fill can provide a decorative shadow,
//! but it is not the Android elevation shadow model. SVG arcs are also converted
//! to cubics and flattened; they do not fix the oversized-corner approximation.
//! Expanded uniform rounded masks can retain circular oversized corners: anchor
//! one large rounded rectangle at each corner, put its other corners beyond the
//! original bounds, and intersect all masks with the original rectangle. This
//! avoids the radius clamp and mixed-radius packing, but needs extra elements,
//! layer intersections and coordinated layout/transforms. The single-element
//! clip helper reports `UnsupportedRadius` for this case; the fill adapter keeps
//! its cubic fallback. Neither route establishes Skia edge-pixel equivalence.
//! These constraints follow Rune's `el/visuals/paint.rs`, `el/shader.rs`,
//! `compose.rs`, `render/instance.rs` and `shaders/clip.wgsl` at the pinned revision.
//!
//! Accessible input remains rectangular and independent of decorative outlines.
//! Rune rounded clips restrict hit testing to their rectangle, including clipped
//! corners; shape fills and custom shaders do not supply shape hit testing. Put
//! handlers and accessibility semantics on an outer target with the required
//! accessible size (normally at least 48 dp), outside the smaller clipped visual.
//! Disabling Material minimum layout reservation does not enlarge Rune hit targets.

mod mask;

pub use mask::{CompositorClip, ShapeMaskError};

use rune::{Color, El, Path, Shape as RuneShape};
use std::rc::Rc;

/// A corner in logical dp, percent of the smaller dimension, or a custom size function.
#[derive(Clone)]
pub enum CornerSize {
    Dp(f32),
    Percent(f32),
    /// Resolves a logical-point corner size from `[width, height]` in logical points.
    Custom(Rc<dyn Fn([f32; 2]) -> f32>),
}

impl CornerSize {
    /// Builds a custom corner size from the final logical-point bounds.
    pub fn custom(resolve: impl Fn([f32; 2]) -> f32 + 'static) -> Self {
        Self::Custom(Rc::new(resolve))
    }

    fn resolve(&self, size: [f32; 2]) -> Result<f32, ShapeConversionError> {
        let min_dimension = size[0].min(size[1]);
        match self {
            Self::Dp(value) if value.is_finite() && *value >= 0.0 => Ok(*value),
            Self::Percent(value) if value.is_finite() && (0.0..=100.0).contains(value) => {
                Ok(min_dimension * (*value / 100.0))
            }
            Self::Custom(resolve) => {
                let value = resolve(size);
                if value.is_finite() && value >= 0.0 {
                    Ok(value)
                } else {
                    Err(ShapeConversionError::InvalidCorner)
                }
            }
            _ => Err(ShapeConversionError::InvalidCorner),
        }
    }
}

impl std::fmt::Debug for CornerSize {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Dp(value) => formatter.debug_tuple("Dp").field(value).finish(),
            Self::Percent(value) => formatter.debug_tuple("Percent").field(value).finish(),
            Self::Custom(_) => formatter.write_str("Custom(..)"),
        }
    }
}

impl PartialEq for CornerSize {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Dp(a), Self::Dp(b)) | (Self::Percent(a), Self::Percent(b)) => a == b,
            (Self::Custom(a), Self::Custom(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}

/// Direction used to map start/end corners to Rune's physical corner order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutDirection {
    Ltr,
    Rtl,
}

/// Geometry shared by all four corners, matching the standard AndroidX shapes.
#[derive(Clone)]
pub enum CornerTreatment {
    Rounded,
    /// Straight cuts whose corner sizes are the lengths of both triangle legs.
    Cut,
    /// An application outline receiving `[x, y, width, height]` and fitted
    /// physical TL, TR, BR, BL corner sizes. Only start/end pair fitting applies.
    /// The builder must return finite geometry; Rune does not mirror this path.
    Custom(Rc<dyn Fn([f32; 4], [f32; 4]) -> Path>),
}

impl CornerTreatment {
    /// Supplies custom Rune path geometry for a resolved corner-based outline.
    pub fn custom(build: impl Fn([f32; 4], [f32; 4]) -> Path + 'static) -> Self {
        Self::Custom(Rc::new(build))
    }
}

impl std::fmt::Debug for CornerTreatment {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Rounded => formatter.write_str("Rounded"),
            Self::Cut => formatter.write_str("Cut"),
            Self::Custom(_) => formatter.write_str("Custom(..)"),
        }
    }
}

impl PartialEq for CornerTreatment {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Rounded, Self::Rounded) | (Self::Cut, Self::Cut) => true,
            (Self::Custom(a), Self::Custom(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}

/// Why a foundation shape cannot be converted at the supplied bounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeConversionError {
    InvalidBounds,
    InvalidCorner,
    /// Morph progress must be finite.
    InvalidProgress,
    /// Rune could not construct fill geometry from this path.
    InvalidPath,
    /// A single Rune native fill, clip or shadow primitive clamps this radius.
    /// `try_to_rune` supplies an approximate fill path, not a matching native clip/caster.
    UnsupportedRadius,
    /// Rune's native corner, child/ripple clip and shadow APIs cannot represent this path.
    UnsupportedCornerTreatment,
    /// Rune has no native arbitrary-path child clip.
    UnsupportedPathClip,
}

impl std::fmt::Display for ShapeConversionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::InvalidBounds => "shape bounds must be finite with positive width and height",
            Self::InvalidCorner => {
                "corners must be finite and nonnegative; percentages at most 100"
            }
            Self::InvalidProgress => "morph progress must be finite",
            Self::InvalidPath => "shape path has no rasterizable fill geometry",
            Self::UnsupportedRadius => "Rune native corner primitives clamp this radius",
            Self::UnsupportedCornerTreatment => {
                "Rune corner-radius APIs only support rounded corners"
            }
            Self::UnsupportedPathClip => "Rune has no native arbitrary-path child clip",
        })
    }
}

impl std::error::Error for ShapeConversionError {}

/// Resolved physical geometry, before choosing paint or native element integration.
///
/// Bounds are `[x, y, width, height]`; rounded radii are TL, TR, BR, BL.
/// [`Shape::resolve_outline`] validates bounds and retains AndroidX-fitted radii,
/// including values Rune would clamp. A path is already flattened by Rune.
#[derive(Clone, Debug, PartialEq)]
pub enum ShapeOutline {
    Rectangle {
        rect: [f32; 4],
    },
    RoundedRectangle {
        rect: [f32; 4],
        radii: [f32; 4],
    },
    /// A nonzero-winding fill outline. The caller must supply finite geometry.
    Path(Path),
}

impl ShapeOutline {
    /// Physical radii when native rectangle/rounded fill, clip and shadow
    /// primitives can represent this outline. Paths and oversized radii return
    /// typed errors; painting a path does not satisfy those capabilities.
    ///
    /// For an element use [`Shape::rune_element_corners`] instead: Rune mirrors
    /// element corners in RTL. Native clipping still has the precision limits
    /// documented in this module.
    pub fn rune_paint_corners(&self) -> Result<[f32; 4], ShapeConversionError> {
        match self {
            Self::Rectangle { rect } => {
                validate_rect(*rect)?;
                Ok([0.0; 4])
            }
            Self::RoundedRectangle { rect, radii } => {
                validate_rect(*rect)?;
                if radii.iter().any(|r| !r.is_finite() || *r < 0.0) {
                    return Err(ShapeConversionError::InvalidCorner);
                }
                let half = rect[2].min(rect[3]) * 0.5;
                if radii.iter().any(|r| *r > half) {
                    return Err(ShapeConversionError::UnsupportedRadius);
                }
                Ok(*radii)
            }
            Self::Path(_) => Err(ShapeConversionError::UnsupportedCornerTreatment),
        }
    }

    /// Paints this resolved outline. It does not clip descendants, set hit
    /// bounds, or change the element's shadow caster. Oversized rounded corners
    /// use the cubic approximation described in this module.
    pub fn try_to_rune(&self, color: Color) -> Result<RuneShape, ShapeConversionError> {
        match self {
            Self::Rectangle { rect } => {
                validate_rect(*rect)?;
                Ok(RuneShape::new().rect(*rect, color))
            }
            Self::RoundedRectangle { rect, radii } => match self.rune_paint_corners() {
                Ok(radii) => Ok(RuneShape::new().rounded_rect_corners(*rect, radii, color)),
                Err(ShapeConversionError::UnsupportedRadius) => {
                    let [x, y, width, height] = *rect;
                    let path = rounded_rect_path([x, y, x + width, y + height], *radii);
                    Ok(RuneShape::new().fill_path(&path, color))
                }
                Err(error) => Err(error),
            },
            Self::Path(path) => Ok(RuneShape::new().fill_path(path, color)),
        }
    }
}

fn validate_rect(rect: [f32; 4]) -> Result<(), ShapeConversionError> {
    if rect.iter().any(|value| !value.is_finite())
        || rect[2] <= 0.0
        || rect[3] <= 0.0
        || !(rect[0] + rect[2]).is_finite()
        || !(rect[1] + rect[3]).is_finite()
    {
        Err(ShapeConversionError::InvalidBounds)
    } else {
        Ok(())
    }
}

/// A rounded, cut, or application-defined shape with four logical corners.
#[derive(Clone, Debug, PartialEq)]
pub struct CornerBasedShape {
    /// Corner sizes in top-start, top-end, bottom-end, bottom-start order.
    pub corners: [CornerSize; 4],
    pub treatment: CornerTreatment,
}

impl CornerBasedShape {
    pub const fn rounded(radius_dp: f32) -> Self {
        Self {
            corners: [
                CornerSize::Dp(radius_dp),
                CornerSize::Dp(radius_dp),
                CornerSize::Dp(radius_dp),
                CornerSize::Dp(radius_dp),
            ],
            treatment: CornerTreatment::Rounded,
        }
    }

    pub const fn cut(size_dp: f32) -> Self {
        Self {
            corners: [
                CornerSize::Dp(size_dp),
                CornerSize::Dp(size_dp),
                CornerSize::Dp(size_dp),
                CornerSize::Dp(size_dp),
            ],
            treatment: CornerTreatment::Cut,
        }
    }

    /// Equivalent to AndroidX's `CircleShape`, including capsule-shaped bounds.
    pub const FULL: Self = Self {
        corners: [const { CornerSize::Percent(50.0) }; 4],
        treatment: CornerTreatment::Rounded,
    };

    /// Resolves corner sizes into physical TL, TR, BR, BL order.
    ///
    /// AndroidX `CornerBasedShape.createOutline` first shrinks start and end
    /// pairs independently against the smaller dimension, even for tall bounds.
    /// Rounded corners also undergo `RoundRect` edge fitting; cut and custom
    /// treatments keep the base shape's sizes. Values survive even when Rune's
    /// native rounded-rectangle renderer would clamp them.
    pub fn resolved_corners(
        &self,
        size: [f32; 2],
        direction: LayoutDirection,
    ) -> Result<[f32; 4], ShapeConversionError> {
        if size.iter().any(|value| !value.is_finite() || *value <= 0.0) {
            return Err(ShapeConversionError::InvalidBounds);
        }
        let min_dimension = size[0].min(size[1]);
        let mut radii = [0.0; 4];
        for (radius, corner) in radii.iter_mut().zip(&self.corners) {
            *radius = corner.resolve(size)?;
        }
        for [top, bottom] in [[0, 3], [1, 2]] {
            let sum = radii[top] + radii[bottom];
            if sum > min_dimension {
                let scale = min_dimension / sum;
                radii[top] *= scale;
                radii[bottom] *= scale;
            }
        }
        if matches!(self.treatment, CornerTreatment::Rounded) {
            let mut scale = 1.0_f32;
            for (edge, sum) in [
                (size[0], radii[0] + radii[1]),
                (size[1], radii[1] + radii[2]),
                (size[0], radii[2] + radii[3]),
                (size[1], radii[3] + radii[0]),
            ] {
                if sum > edge {
                    scale = scale.min(edge / sum);
                }
            }
            radii = radii.map(|radius| radius * scale);
        }
        Ok(match direction {
            LayoutDirection::Ltr => radii,
            LayoutDirection::Rtl => [radii[1], radii[0], radii[3], radii[2]],
        })
    }

    /// Logical TS, TE, BE, BS radii for Rune's `El::corners`.
    ///
    /// Rune's `mirror_visual` maps these to physical corners under the element's
    /// inherited direction. Do not resolve RTL before passing them to an element.
    /// Resolve again after resizing. Cuts and radii that Rune would clamp return
    /// an error; do not enable Rune's `continuous_corners` for Material outlines.
    pub fn rune_element_corners(&self, size: [f32; 2]) -> Result<[f32; 4], ShapeConversionError> {
        self.rune_paint_corners(size, LayoutDirection::Ltr)
    }

    /// Physical TL, TR, BR, BL radii for Rune's `Shape::rounded_rect_corners`.
    ///
    /// These are for standalone painting: passing them to an RTL element's
    /// `corners` would mirror them twice. Cuts and radii that Rune would clamp
    /// return an error. [`Self::resolved_corners`] retains the source sizes.
    pub fn rune_paint_corners(
        &self,
        size: [f32; 2],
        direction: LayoutDirection,
    ) -> Result<[f32; 4], ShapeConversionError> {
        let radii = self.resolved_corners(size, direction)?;
        if !matches!(self.treatment, CornerTreatment::Rounded) {
            return Err(ShapeConversionError::UnsupportedCornerTreatment);
        }
        let half = size[0].min(size[1]) * 0.5;
        if radii.iter().any(|radius| *radius > half) {
            return Err(ShapeConversionError::UnsupportedRadius);
        }
        Ok(radii)
    }

    /// Creates Rune paint geometry at `[x, y, width, height]`.
    ///
    /// The shape uses these fixed logical-point bounds; resizing it requires
    /// resolving the foundation shape again. Geometry is already physical and
    /// Rune does not mirror it with element corners. This fill does not clip
    /// children, change hit testing, or supply a shadow outline.
    /// Oversized rounded corners use cubic approximations flattened by Rune,
    /// as described in the module documentation.
    pub fn try_to_rune(
        &self,
        rect: [f32; 4],
        direction: LayoutDirection,
        color: Color,
    ) -> Result<RuneShape, ShapeConversionError> {
        self.resolve_outline(rect, direction)?.try_to_rune(color)
    }

    /// Resolves physical geometry while retaining oversized rounded radii.
    /// Use the outline's [`ShapeOutline::rune_paint_corners`] result to determine
    /// whether native clip and shadow primitives can follow it.
    pub fn resolve_outline(
        &self,
        rect: [f32; 4],
        direction: LayoutDirection,
    ) -> Result<ShapeOutline, ShapeConversionError> {
        validate_rect(rect)?;
        let radii = self.resolved_corners([rect[2], rect[3]], direction)?;
        match &self.treatment {
            CornerTreatment::Rounded => Ok(ShapeOutline::RoundedRectangle { rect, radii }),
            CornerTreatment::Cut => {
                let [tl, tr, br, bl] = radii;
                let [x, y, width, height] = rect;
                let (right, bottom) = (x + width, y + height);
                let path = Path::new()
                    .move_to([x, y + tl])
                    .line_to([x + tl, y])
                    .line_to([right - tr, y])
                    .line_to([right, y + tr])
                    .line_to([right, bottom - br])
                    .line_to([right - br, bottom])
                    .line_to([x + bl, bottom])
                    .line_to([x, bottom - bl])
                    .close();
                Ok(ShapeOutline::Path(path))
            }
            CornerTreatment::Custom(build) => Ok(ShapeOutline::Path(build(rect, radii))),
        }
    }

    pub fn top(&self) -> Self {
        let [top_start, top_end, _, _] = &self.corners;
        Self {
            corners: [
                top_start.clone(),
                top_end.clone(),
                CornerSize::Dp(0.0),
                CornerSize::Dp(0.0),
            ],
            treatment: self.treatment.clone(),
        }
    }

    pub fn start(&self) -> Self {
        let [top_start, _, _, bottom_start] = &self.corners;
        Self {
            corners: [
                top_start.clone(),
                CornerSize::Dp(0.0),
                CornerSize::Dp(0.0),
                bottom_start.clone(),
            ],
            treatment: self.treatment.clone(),
        }
    }

    pub fn end(&self) -> Self {
        let [_, top_end, bottom_end, _] = &self.corners;
        Self {
            corners: [
                CornerSize::Dp(0.0),
                top_end.clone(),
                bottom_end.clone(),
                CornerSize::Dp(0.0),
            ],
            treatment: self.treatment.clone(),
        }
    }

    pub fn as_shape(&self) -> Shape {
        Shape::CornerBased(self.clone())
    }
}

fn rounded_rect_path([left, top, right, bottom]: [f32; 4], [tl, tr, br, bl]: [f32; 4]) -> Path {
    // shortcut: Rune paths flatten polynomial cubics (SVG arcs too); replace when exact arcs are supported.
    const KAPPA: f32 = 0.552_284_8;
    Path::new()
        .move_to([left + tl, top])
        .line_to([right - tr, top])
        .cubic_to(
            [right - tr + tr * KAPPA, top],
            [right, top + tr - tr * KAPPA],
            [right, top + tr],
        )
        .line_to([right, bottom - br])
        .cubic_to(
            [right, bottom - br + br * KAPPA],
            [right - br + br * KAPPA, bottom],
            [right - br, bottom],
        )
        .line_to([left + bl, bottom])
        .cubic_to(
            [left + bl - bl * KAPPA, bottom],
            [left, bottom - bl + bl * KAPPA],
            [left, bottom - bl],
        )
        .line_to([left, top + tl])
        .cubic_to(
            [left, top + tl - tl * KAPPA],
            [left + tl - tl * KAPPA, top],
            [left + tl, top],
        )
        .close()
}

/// Shape values for the Material semantic slots.
///
/// `none` defaults to a rectangle. Applications can supply custom Rune path
/// builders for it or for any corner treatment.
#[derive(Clone)]
pub enum Shape {
    Rectangle,
    CornerBased(CornerBasedShape),
    /// An arbitrary application-supplied Rune path outline for any semantic slot.
    /// The builder must return finite geometry and resolve layout direction itself.
    Custom(Rc<dyn Fn([f32; 4], LayoutDirection) -> Path>),
}

impl Shape {
    /// Creates a custom Rune path outline from bounds and layout direction.
    pub fn custom(build: impl Fn([f32; 4], LayoutDirection) -> Path + 'static) -> Self {
        Self::Custom(Rc::new(build))
    }
}

impl std::fmt::Debug for Shape {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Rectangle => formatter.write_str("Rectangle"),
            Self::CornerBased(shape) => formatter.debug_tuple("CornerBased").field(shape).finish(),
            Self::Custom(_) => formatter.write_str("Custom(..)"),
        }
    }
}

impl PartialEq for Shape {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Rectangle, Self::Rectangle) => true,
            (Self::CornerBased(a), Self::CornerBased(b)) => a == b,
            (Self::Custom(a), Self::Custom(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl Shape {
    /// Resolves the physical outline independently of paint color or element
    /// integration. Arbitrary paths remain fill geometry, with unsupported
    /// native clipping and shadows reported by [`ShapeOutline::rune_paint_corners`].
    pub fn resolve_outline(
        &self,
        rect: [f32; 4],
        direction: LayoutDirection,
    ) -> Result<ShapeOutline, ShapeConversionError> {
        validate_rect(rect)?;
        match self {
            Self::Rectangle => Ok(ShapeOutline::Rectangle { rect }),
            Self::CornerBased(corners) => corners.resolve_outline(rect, direction),
            Self::Custom(build) => Ok(ShapeOutline::Path(build(rect, direction))),
        }
    }

    /// Logical TS, TE, BE, BS radii for a same-sized Rune element's `corners`
    /// (fill and `box_shadow` caster) and `clip_corners` (children and ripples).
    /// Paths and oversized rounded corners return a typed error. Rune mirrors
    /// these radii itself; do not resolve RTL first or use continuous corners.
    pub fn rune_element_corners(&self, size: [f32; 2]) -> Result<[f32; 4], ShapeConversionError> {
        validate_rect([0.0, 0.0, size[0], size[1]])?;
        match self {
            Self::Rectangle => Ok([0.0; 4]),
            Self::CornerBased(corners) => corners.rune_element_corners(size),
            Self::Custom(_) => Err(ShapeConversionError::UnsupportedCornerTreatment),
        }
    }

    /// Clips the element and its descendants, including bounded ripple paint,
    /// using Rune's native rounded mask. `size` must match the element's final
    /// logical-point size; resolve again after resizing. This sets only the
    /// clip; use [`Self::rune_element_corners`] for fill and shadow corners.
    /// Keep outer shadows and accessible targets outside this clipped element.
    /// See the module contract for clip precision and animation constraints.
    pub fn clip_children(&self, element: El, size: [f32; 2]) -> Result<El, ShapeConversionError> {
        let corners = self.rune_element_corners(size).map_err(|error| {
            if error == ShapeConversionError::UnsupportedCornerTreatment {
                ShapeConversionError::UnsupportedPathClip
            } else {
                error
            }
        })?;
        Ok(element.clip_corners(corners))
    }

    /// Creates Rune paint geometry at `[x, y, width, height]`.
    ///
    /// Corner-based shapes use these fixed logical-point bounds; resizing them
    /// requires resolving the foundation shape again. This fill does not clip
    /// children, change hit testing, or supply a shadow outline.
    /// Rounded fallbacks have the approximation described in the module documentation.
    pub fn try_to_rune(
        &self,
        rect: [f32; 4],
        direction: LayoutDirection,
        color: Color,
    ) -> Result<RuneShape, ShapeConversionError> {
        self.resolve_outline(rect, direction)?.try_to_rune(color)
    }
}

/// The ten semantic shape roles; directional roles derive from their base role.
#[derive(Clone, Debug, PartialEq)]
pub struct Shapes {
    pub none: Shape,
    pub extra_small: CornerBasedShape,
    pub small: CornerBasedShape,
    pub medium: CornerBasedShape,
    pub large: CornerBasedShape,
    pub large_increased: CornerBasedShape,
    pub extra_large: CornerBasedShape,
    pub extra_large_increased: CornerBasedShape,
    pub extra_extra_large: CornerBasedShape,
    pub full: CornerBasedShape,
}

impl Default for Shapes {
    fn default() -> Self {
        Self {
            none: Shape::Rectangle,
            extra_small: CornerBasedShape::rounded(4.0),
            small: CornerBasedShape::rounded(8.0),
            medium: CornerBasedShape::rounded(12.0),
            large: CornerBasedShape::rounded(16.0),
            large_increased: CornerBasedShape::rounded(20.0),
            extra_large: CornerBasedShape::rounded(28.0),
            extra_large_increased: CornerBasedShape::rounded(32.0),
            extra_extra_large: CornerBasedShape::rounded(48.0),
            full: CornerBasedShape::FULL,
        }
    }
}

impl Shapes {
    /// Default logical corners: `[28, 28, 0, 0]` dp.
    pub fn extra_large_top(&self) -> CornerBasedShape {
        self.extra_large.top()
    }

    /// Default logical corners: `[4, 4, 0, 0]` dp.
    pub fn extra_small_top(&self) -> CornerBasedShape {
        self.extra_small.top()
    }

    /// Default logical corners: `[0, 16, 16, 0]` dp.
    pub fn large_end(&self) -> CornerBasedShape {
        self.large.end()
    }

    /// Default logical corners: `[16, 0, 0, 16]` dp.
    pub fn large_start(&self) -> CornerBasedShape {
        self.large.start()
    }

    /// Default logical corners: `[16, 16, 0, 0]` dp.
    pub fn large_top(&self) -> CornerBasedShape {
        self.large.top()
    }
}
