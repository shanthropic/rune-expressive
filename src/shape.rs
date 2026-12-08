// Copyright 2021 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Material 3 semantic shapes from AndroidX 1.6.0-alpha03, tokens 41.1.19.
//!
//! Logical corner order is top-start, top-end, bottom-end, bottom-start.
//! Dp values map to Rune logical points; full rounding retains its 50% size
//! semantics until bounds are known.

use rune_core::{Color, Shape as RuneShape};

/// A corner in density-independent units or percent of the smaller dimension.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CornerSize {
    Dp(f32),
    Percent(f32),
}

impl CornerSize {
    fn resolve(self, min_dimension: f32) -> Result<f32, ShapeConversionError> {
        match self {
            Self::Dp(value) if value.is_finite() && value >= 0.0 => Ok(value),
            Self::Percent(value) if value.is_finite() && (0.0..=100.0).contains(&value) => {
                Ok(min_dimension * (value / 100.0))
            }
            _ => Err(ShapeConversionError::InvalidCorner),
        }
    }
}

/// Direction used to map start/end corners to Rune's physical corner order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutDirection {
    Ltr,
    Rtl,
}

/// Why a foundation shape cannot be converted faithfully at the supplied bounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeConversionError {
    InvalidBounds,
    InvalidCorner,
    /// Rune's renderer clamps each radius to half the smaller dimension.
    UnsupportedRadius,
}

impl std::fmt::Display for ShapeConversionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::InvalidBounds => "shape bounds must be finite with positive width and height",
            Self::InvalidCorner => {
                "corners must be finite and nonnegative; percentages at most 100"
            }
            Self::UnsupportedRadius => {
                "Rune cannot render this asymmetric corner radius faithfully"
            }
        })
    }
}

impl std::error::Error for ShapeConversionError {}

/// A rounded shape with four logical corners.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CornerBasedShape {
    /// Corner sizes in top-start, top-end, bottom-end, bottom-start order.
    pub corners: [CornerSize; 4],
}

impl CornerBasedShape {
    pub const fn rounded(radius_dp: f32) -> Self {
        Self {
            corners: [CornerSize::Dp(radius_dp); 4],
        }
    }

    /// Equivalent to AndroidX's `CircleShape`, including capsule-shaped bounds.
    pub const FULL: Self = Self {
        corners: [CornerSize::Percent(50.0); 4],
    };

    /// Resolves AndroidX corner sizing into physical TL, TR, BR, BL order.
    ///
    /// Start and end side pairs shrink independently before the round rectangle's
    /// edge fitting. Values are retained even when Rune cannot render them.
    pub fn resolved_corners(
        self,
        size: [f32; 2],
        direction: LayoutDirection,
    ) -> Result<[f32; 4], ShapeConversionError> {
        if size.iter().any(|value| !value.is_finite() || *value <= 0.0) {
            return Err(ShapeConversionError::InvalidBounds);
        }
        let min_dimension = size[0].min(size[1]);
        let mut radii = [0.0; 4];
        for (radius, corner) in radii.iter_mut().zip(self.corners) {
            *radius = corner.resolve(min_dimension)?;
        }
        for [top, bottom] in [[0, 3], [1, 2]] {
            let sum = radii[top] + radii[bottom];
            if sum > min_dimension {
                let scale = min_dimension / sum;
                radii[top] *= scale;
                radii[bottom] *= scale;
            }
        }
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
        Ok(match direction {
            LayoutDirection::Ltr => radii,
            LayoutDirection::Rtl => [radii[1], radii[0], radii[3], radii[2]],
        })
    }

    /// Produces radii for Rune's `El::corners` or `Shape::rounded_rect_corners`.
    ///
    /// Returns an error when Rune's per-corner clamp would change AndroidX's
    /// outline. The foundation shape and `resolved_corners` remain available.
    pub fn rune_corners(
        self,
        size: [f32; 2],
        direction: LayoutDirection,
    ) -> Result<[f32; 4], ShapeConversionError> {
        let radii = self.resolved_corners(size, direction)?;
        let half = size[0].min(size[1]) * 0.5;
        if radii.iter().any(|radius| *radius > half) {
            return Err(ShapeConversionError::UnsupportedRadius);
        }
        Ok(radii)
    }

    /// Creates Rune paint geometry at `[x, y, width, height]` without changing the outline.
    ///
    /// The shape uses these fixed logical-point bounds; resizing it requires
    /// resolving the foundation shape again. This fill does not clip children
    /// or change hit testing.
    pub fn try_to_rune(
        self,
        rect: [f32; 4],
        direction: LayoutDirection,
        color: Color,
    ) -> Result<RuneShape, ShapeConversionError> {
        if rect.iter().any(|value| !value.is_finite()) {
            return Err(ShapeConversionError::InvalidBounds);
        }
        let radii = self.rune_corners([rect[2], rect[3]], direction)?;
        Ok(RuneShape::new().rounded_rect_corners(rect, radii, color))
    }

    pub const fn top(self) -> Self {
        let [top_start, top_end, _, _] = self.corners;
        Self {
            corners: [top_start, top_end, CornerSize::Dp(0.0), CornerSize::Dp(0.0)],
        }
    }

    pub const fn start(self) -> Self {
        let [top_start, _, _, bottom_start] = self.corners;
        Self {
            corners: [
                top_start,
                CornerSize::Dp(0.0),
                CornerSize::Dp(0.0),
                bottom_start,
            ],
        }
    }

    pub const fn end(self) -> Self {
        let [_, top_end, bottom_end, _] = self.corners;
        Self {
            corners: [
                CornerSize::Dp(0.0),
                top_end,
                bottom_end,
                CornerSize::Dp(0.0),
            ],
        }
    }

    pub const fn as_shape(self) -> Shape {
        Shape::Rounded(self)
    }
}

/// General foundation shape. The `none` token preserves rectangle identity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Rectangle,
    Rounded(CornerBasedShape),
}

impl Shape {
    /// Creates Rune paint geometry at `[x, y, width, height]` without changing the outline.
    ///
    /// Rounded shapes use these fixed logical-point bounds; resizing them
    /// requires resolving the foundation shape again. This fill does not clip
    /// children or change hit testing.
    pub fn try_to_rune(
        self,
        rect: [f32; 4],
        direction: LayoutDirection,
        color: Color,
    ) -> Result<RuneShape, ShapeConversionError> {
        if rect.iter().any(|value| !value.is_finite()) {
            return Err(ShapeConversionError::InvalidBounds);
        }
        match self {
            Self::Rectangle if rect[2] > 0.0 && rect[3] > 0.0 => {
                Ok(RuneShape::new().rect(rect, color))
            }
            Self::Rectangle => Err(ShapeConversionError::InvalidBounds),
            Self::Rounded(corners) => corners.try_to_rune(rect, direction, color),
        }
    }
}

/// The ten semantic shape roles; directional roles derive from their base role.
#[derive(Clone, Copy, Debug, PartialEq)]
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
    pub const fn extra_large_top(&self) -> CornerBasedShape {
        self.extra_large.top()
    }

    /// Default logical corners: `[4, 4, 0, 0]` dp.
    pub const fn extra_small_top(&self) -> CornerBasedShape {
        self.extra_small.top()
    }

    /// Default logical corners: `[0, 16, 16, 0]` dp.
    pub const fn large_end(&self) -> CornerBasedShape {
        self.large.end()
    }

    /// Default logical corners: `[16, 0, 0, 16]` dp.
    pub const fn large_start(&self) -> CornerBasedShape {
        self.large.start()
    }

    /// Default logical corners: `[16, 16, 0, 0]` dp.
    pub const fn large_top(&self) -> CornerBasedShape {
        self.large.top()
    }
}
