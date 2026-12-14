//! CPU image masking adapters for Material catalog polygons and morphs.

use super::{Morph, Point, RoundedPolygon};
use crate::shape::{CompositorClip, ShapeConversionError, ShapeMaskError, ShapeOutline};
use rune::Pixels;

impl RoundedPolygon {
    /// Resolves this polygon as mask geometry at the requested size.
    pub fn to_compositor_clip(&self, size: Point) -> Result<CompositorClip, ShapeConversionError> {
        let rect = [0.0, 0.0, size[0], size[1]];
        CompositorClip::new(rect, ShapeOutline::Path(self.sized_path(size, 0)?))
    }

    /// Applies this polygon's alpha coverage to an existing image.
    pub fn mask_pixels(&self, size: Point, source: &Pixels) -> Result<Pixels, ShapeMaskError> {
        self.to_compositor_clip(size)
            .map_err(ShapeMaskError::Shape)?
            .apply_to_pixels(source)
    }
}

impl Morph {
    /// Resolves an interpolated polygon at the requested size. Finite overshoot
    /// is supported when the resulting path has a rasterizable fill.
    pub fn to_compositor_clip(
        &self,
        progress: f32,
        size: Point,
    ) -> Result<CompositorClip, ShapeConversionError> {
        let rect = [0.0, 0.0, size[0], size[1]];
        let path = self.sized_path(progress, size, 0)?;
        CompositorClip::new(rect, ShapeOutline::Path(path))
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
