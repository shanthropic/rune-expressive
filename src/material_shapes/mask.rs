//! CPU image masking adapters for Material catalog polygons and morphs.

use super::{Morph, Point, RoundedPolygon};
use crate::shape::{CompositorClip, ShapeConversionError, ShapeMaskError, ShapeOutline};
use rune::Pixels;

impl RoundedPolygon {
    /// Resolves this polygon as mask geometry at the requested size.
    pub fn to_compositor_clip(&self, size: Point) -> Result<CompositorClip, ShapeConversionError> {
        validate_mask_size(size)?;
        let rect = [0.0, 0.0, size[0], size[1]];
        CompositorClip::new(rect, ShapeOutline::Path(self.to_path_at_size(size)))
    }

    /// Applies this polygon's alpha coverage to an existing image.
    pub fn mask_pixels(&self, size: Point, source: &Pixels) -> Result<Pixels, ShapeMaskError> {
        self.to_compositor_clip(size)
            .map_err(ShapeMaskError::Shape)?
            .apply_to_pixels(source)
    }
}

impl Morph {
    /// Resolves an interpolated polygon as mask geometry at the requested size.
    pub fn to_compositor_clip(
        &self,
        progress: f32,
        size: Point,
    ) -> Result<CompositorClip, ShapeConversionError> {
        validate_mask_size(size)?;
        if !progress.is_finite() {
            return Err(ShapeConversionError::InvalidProgress);
        }
        let rect = [0.0, 0.0, size[0], size[1]];
        CompositorClip::new(
            rect,
            ShapeOutline::Path(self.to_path_at_size(progress, size)),
        )
    }

    /// Applies interpolated polygon coverage to an existing image.
    pub fn mask_pixels(
        &self,
        progress: f32,
        size: Point,
        source: &Pixels,
    ) -> Result<Pixels, ShapeMaskError> {
        self.to_compositor_clip(progress, size)
            .map_err(ShapeMaskError::Shape)?
            .apply_to_pixels(source)
    }
}

fn validate_mask_size(size: Point) -> Result<(), ShapeConversionError> {
    if size.iter().any(|value| !value.is_finite() || *value <= 0.0) {
        Err(ShapeConversionError::InvalidBounds)
    } else {
        Ok(())
    }
}
