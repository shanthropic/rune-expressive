//! Concrete arbitrary-shape mask adapters for Rune.
//!
//! Rune has no native arbitrary-path descendant clip. These APIs either mask an
//! existing image or mask Rune's CPU-captured keyed-subtree snapshot. They do
//! not replace or clip the live subtree in Rune's current frame; the caller
//! displays and refreshes the returned Pixels handle. Rune may degrade or omit
//! GPU-only effects in that CPU snapshot.

use super::{LayoutDirection, Shape, ShapeConversionError, ShapeOutline, validate_rect};
use rune::{Color, Cx, El, Env, Pixels, Runtime, Shape as RuneShape, canvas};

/// A shape-mask operation failed before producing masked pixels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShapeMaskError {
    /// Shape bounds or outline geometry could not be resolved.
    Shape(ShapeConversionError),
    /// Pixel dimensions are zero, invalid, or overflow a checked byte count.
    InvalidPixelSize,
    /// Raster dimensions exceed the supported memory or dimension limit.
    ImageTooLarge,
    /// Current pixel-mask adapters require local outline bounds starting at the origin.
    UnsupportedOrigin,
    /// Pixel dimensions do not match the outline at the inferred scale.
    IncompatiblePixelSize,
    /// Rune could not produce a subtree or mask snapshot.
    CpuRender(String),
    /// The source or captured image is empty or not decoded.
    MissingPixels,
}

impl std::fmt::Display for ShapeMaskError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Shape(e) => e.fmt(f),
            Self::InvalidPixelSize => f.write_str("source pixels must have positive dimensions"),
            Self::ImageTooLarge => {
                f.write_str("mask image exceeds 256 MiB or 16,384 pixels per side")
            }
            Self::UnsupportedOrigin => {
                f.write_str("pixel masks require outline bounds at the origin")
            }
            Self::IncompatiblePixelSize => {
                f.write_str("source pixel dimensions must match the outline")
            }
            Self::CpuRender(e) => write!(f, "Rune could not render the masked content: {e}"),
            Self::MissingPixels => f.write_str("source pixels are empty or not decoded"),
        }
    }
}
impl std::error::Error for ShapeMaskError {}

/// A resolved outline and target bounds for mask rendering.
///
/// This descriptor is not a native Rune clip. Use `apply_to_pixels` or
/// `capture_subtree` to produce a masked raster image.
#[derive(Clone, Debug, PartialEq)]
pub struct CompositorClip {
    bounds: [f32; 4],
    outline: ShapeOutline,
}

impl CompositorClip {
    /// Creates mask geometry. Rectangle bounds must exactly match the descriptor bounds.
    /// Creates mask geometry. Rune paths are opaque; custom path producers must
    /// provide finite coordinates. Empty/unrasterizable fills are rejected.
    pub fn new(bounds: [f32; 4], outline: ShapeOutline) -> Result<Self, ShapeConversionError> {
        validate_rect(bounds)?;
        if matches!(outline, ShapeOutline::Path(_)) && outline.try_to_rune(Color::WHITE)?.is_empty()
        {
            return Err(ShapeConversionError::InvalidPath);
        }
        match &outline {
            ShapeOutline::Rectangle { rect } | ShapeOutline::RoundedRectangle { rect, .. }
                if *rect != bounds =>
            {
                return Err(ShapeConversionError::InvalidBounds);
            }
            _ => {}
        }
        Ok(Self { bounds, outline })
    }

    /// Target subtree bounds in logical points.
    pub fn bounds(&self) -> [f32; 4] {
        self.bounds
    }
    /// Resolved outline used to paint the mask.
    pub fn outline(&self) -> &ShapeOutline {
        &self.outline
    }
    /// Returns a Rune white fill shape for a compositor-owned mask pass.
    pub fn mask_shape(&self) -> Result<RuneShape, ShapeConversionError> {
        let shape = self.outline.try_to_rune(Color::WHITE)?;
        if shape.is_empty() {
            return Err(ShapeConversionError::InvalidPath);
        }
        Ok(shape)
    }

    /// Applies this shape to straight-alpha sRGB RGBA pixels. Bounds must start
    /// at the origin; source dimensions define the mask's device-pixel scale.
    pub fn apply_to_pixels(&self, source: &Pixels) -> Result<Pixels, ShapeMaskError> {
        if self.bounds[0] != 0.0 || self.bounds[1] != 0.0 {
            return Err(ShapeMaskError::UnsupportedOrigin);
        }
        let (source_width, source_height) = source.size();
        checked_len(source_width, source_height)?;
        let Some((width, height, mut rgba)) = source.to_rgba() else {
            return Err(ShapeMaskError::MissingPixels);
        };
        checked_len(width, height)?;
        let scale = width as f32 / self.bounds[2];
        if !scale.is_finite() || scale <= 0.0 || (self.bounds[3] * scale).round() != height as f32 {
            return Err(ShapeMaskError::IncompatiblePixelSize);
        }
        let mask = self.rasterize(width, height)?;
        let Some(mask_result) = mask.with_rgba(|mw, mh, coverage| {
            if (mw, mh) != (width, height) {
                return Err(ShapeMaskError::IncompatiblePixelSize);
            }
            multiply_alpha(&mut rgba, coverage);
            Ok(())
        }) else {
            return Err(ShapeMaskError::MissingPixels);
        };
        mask_result?;
        Ok(Pixels::from_rgba(width, height, rgba))
    }

    /// Applies this mask to Rune's CPU-captured snapshot of a keyed subtree.
    ///
    /// The returned Pixels are a raster snapshot, not a replacement for the live
    /// subtree. Rune may degrade or omit GPU-only effects in CPU captures; this
    /// method guarantees the mask only on the pixels the capture returned. The
    /// caller must display and refresh the image itself.
    pub fn capture_subtree<S: 'static>(
        &self,
        runtime: &mut Runtime<S>,
        key: &str,
    ) -> Result<Pixels, ShapeMaskError> {
        if self.bounds[0] != 0.0 || self.bounds[1] != 0.0 {
            return Err(ShapeMaskError::UnsupportedOrigin);
        }
        let captured = runtime
            .capture_subtree_pixels(key)
            .map_err(ShapeMaskError::CpuRender)?;
        self.apply_to_pixels(&captured)
    }

    fn rasterize(&self, width: u32, height: u32) -> Result<Pixels, ShapeMaskError> {
        let scale = width as f32 / self.bounds[2];
        if !scale.is_finite() || scale <= 0.0 || (self.bounds[3] * scale).round() != height as f32 {
            return Err(ShapeMaskError::IncompatiblePixelSize);
        }
        let mut runtime = Runtime::new(
            MaskState {
                shape: self.mask_shape().map_err(ShapeMaskError::Shape)?,
                size: [self.bounds[2], self.bounds[3]],
            },
            mask_view,
            (self.bounds[2], self.bounds[3]),
            Env::new(true, scale),
        );
        runtime.frame(0.0);
        let pixels = runtime
            .capture_subtree_pixels("material-shape-mask")
            .map_err(ShapeMaskError::CpuRender)?;
        if pixels.size() != expected_size(self.bounds, scale)? {
            return Err(ShapeMaskError::IncompatiblePixelSize);
        }
        Ok(pixels)
    }
}

impl Shape {
    /// Resolves this shape as geometry for a compositor-owned mask pass.
    pub fn resolve_compositor_clip(
        &self,
        rect: [f32; 4],
        direction: LayoutDirection,
    ) -> Result<CompositorClip, ShapeConversionError> {
        CompositorClip::new(rect, self.resolve_outline(rect, direction)?)
    }
    /// Applies this shape to an existing raster image.
    pub fn mask_pixels(
        &self,
        rect: [f32; 4],
        direction: LayoutDirection,
        source: &Pixels,
    ) -> Result<Pixels, ShapeMaskError> {
        self.resolve_compositor_clip(rect, direction)
            .map_err(ShapeMaskError::Shape)?
            .apply_to_pixels(source)
    }
}

struct MaskState {
    shape: RuneShape,
    size: [f32; 2],
}
fn mask_view(state: &MaskState, _: &mut Cx<MaskState>) -> El {
    canvas(state.shape.clone())
        .key("material-shape-mask")
        .size(state.size[0], state.size[1])
}
fn checked_len(w: u32, h: u32) -> Result<usize, ShapeMaskError> {
    if w == 0 || h == 0 {
        return Err(ShapeMaskError::InvalidPixelSize);
    }
    if w > 16_384 || h > 16_384 {
        return Err(ShapeMaskError::ImageTooLarge);
    }
    let bytes = u64::from(w)
        .checked_mul(u64::from(h))
        .and_then(|n| n.checked_mul(4))
        .ok_or(ShapeMaskError::ImageTooLarge)?;
    if bytes > 256 * 1024 * 1024 {
        return Err(ShapeMaskError::ImageTooLarge);
    }
    usize::try_from(bytes).map_err(|_| ShapeMaskError::ImageTooLarge)
}

fn expected_size(bounds: [f32; 4], scale: f32) -> Result<(u32, u32), ShapeMaskError> {
    if !scale.is_finite() || scale <= 0.0 {
        return Err(ShapeMaskError::InvalidPixelSize);
    }
    let (wf, hf) = ((bounds[2] * scale).round(), (bounds[3] * scale).round());
    if !wf.is_finite()
        || !hf.is_finite()
        || wf < 1.0
        || hf < 1.0
        || wf > u32::MAX as f32
        || hf > u32::MAX as f32
    {
        return Err(ShapeMaskError::InvalidPixelSize);
    }
    let size = (wf as u32, hf as u32);
    checked_len(size.0, size.1)?;
    Ok(size)
}
fn multiply_alpha(rgba: &mut [u8], mask: &[u8]) {
    let (pixels, _) = rgba.as_chunks_mut::<4>();
    let (coverage, _) = mask.as_chunks::<4>();
    for (pixel, mask) in pixels.iter_mut().zip(coverage) {
        pixel[3] = ((u16::from(pixel[3]) * u16::from(mask[3]) + 127) / 255) as u8;
        if pixel[3] == 0 {
            pixel[..3].fill(0);
        }
    }
}

#[cfg(test)]
#[path = "mask_tests.rs"]
mod tests;
