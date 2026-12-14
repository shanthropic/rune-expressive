// Copyright 2026 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Focus-ring animation, geometry validation, and Rune drawing primitives for ripple.
//!
//! Focus paint supports rectangular, rounded and convex Material cut outlines.
//! Rune flattens the cubic corners at drawing size. This does not extend the
//! native clip available to the separate ripple and state layer.

use super::{
    PressId, ResolvedRipple, ResolvedRippleFocus, RippleCircle, RippleError, RippleLayout,
    RippleTokens,
};
use crate::color::material_copy_alpha;
pub(super) use crate::motion::ScalarMotion as FocusMotion;
use crate::motion::{MaterialEasing, MotionError, MotionScheme, MotionSpec, TweenAnimation};
use crate::shape::{ShapeConversionError, ShapeOutline};
use rune::{Area, Color, FillRule, Path, Shape, Tx};
use std::time::Duration;

#[derive(Clone, Debug)]
pub(super) struct ScalarTween {
    start: Duration,
    pub(super) target: f32,
    animation: Option<TweenAnimation>,
}
impl ScalarTween {
    pub(super) fn rest(target: f32) -> Self {
        Self {
            start: Duration::ZERO,
            target,
            animation: None,
        }
    }
    pub(super) fn new(
        from: f32,
        target: f32,
        start: Duration,
        duration: Duration,
        reduced: bool,
    ) -> Result<Self, RippleError> {
        Ok(if reduced || from == target {
            Self::rest(target)
        } else {
            Self {
                start,
                target,
                animation: Some(TweenAnimation::new(
                    from,
                    target,
                    0.0,
                    duration,
                    MaterialEasing::Linear,
                )?),
            }
        })
    }
    pub(super) fn value(&self, now: Duration) -> Result<f32, RippleError> {
        match &self.animation {
            Some(animation) => Ok(animation.sample(now.saturating_sub(self.start))?.value),
            None => Ok(self.target),
        }
    }
    pub(super) fn running(&self, now: Duration) -> bool {
        self.animation
            .as_ref()
            .is_some_and(|animation| now.saturating_sub(self.start) < animation.duration())
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct PressRipple {
    pub(super) id: PressId,
    pub(super) start: Duration,
    pub(super) finish: Option<Duration>,
    pub(super) landed: bool,
    pub(super) origin: [f32; 2],
    pub(super) center: [f32; 2],
    pub(super) start_radius: f32,
    pub(super) end_radius: f32,
}

impl PressRipple {
    fn fade_start(self) -> Option<Duration> {
        self.finish.map(|finish| {
            finish
                .saturating_sub(self.start)
                .max(RippleTokens::RADIUS_DURATION)
        })
    }
    pub(super) fn done(&self, now: Duration) -> bool {
        self.finish.is_some()
            && (self.landed
                || self.fade_start().is_some_and(|start| {
                    now.saturating_sub(self.start)
                        >= start.saturating_add(RippleTokens::FADE_OUT_DURATION)
                }))
    }
    pub(super) fn running(&self, now: Duration) -> bool {
        !self.landed
            && !self.done(now)
            && (now.saturating_sub(self.start) < RippleTokens::RADIUS_DURATION
                || self.finish.is_some())
    }
    pub(super) fn sample(self, now: Duration, color: Color) -> Result<RippleCircle, RippleError> {
        let elapsed = now.saturating_sub(self.start);
        let progress = if self.landed {
            1.0
        } else {
            fraction(elapsed, RippleTokens::RADIUS_DURATION)
        };
        let alpha =
            if self.landed || (self.finish.is_some() && elapsed < RippleTokens::RADIUS_DURATION) {
                1.0
            } else if let Some(start) = self.fade_start() {
                1.0 - fraction(
                    elapsed.saturating_sub(start),
                    RippleTokens::FADE_OUT_DURATION,
                )
            } else {
                fraction(elapsed, RippleTokens::FADE_IN_DURATION)
            };
        let center = std::array::from_fn(|i| lerp(self.origin[i], self.center[i], progress));
        let radius = lerp(
            self.start_radius,
            self.end_radius,
            MaterialEasing::FastOutSlowIn.transform(progress),
        );
        checked_circle(center, radius, material_copy_alpha(color, color.a * alpha))
    }
}

pub(super) fn validate(
    configuration: Option<ResolvedRipple>,
    layout: &RippleLayout,
    motion: MotionScheme,
    scale: f32,
) -> Result<(), RippleError> {
    if !layout
        .size
        .into_iter()
        .all(|value| value.is_finite() && value >= 0.0)
    {
        return Err(RippleError::InvalidSize);
    }
    if !scale.is_finite() || scale <= 0.0 {
        return Err(RippleError::InvalidScale);
    }
    let Some(config) = configuration else {
        return Ok(());
    };
    validate_color(config.color)?;
    if config
        .radius_dp
        .is_some_and(|radius| !radius.is_finite() || radius < 0.0)
    {
        return Err(RippleError::InvalidRadius);
    }
    for alpha in [
        config.pressed_alpha,
        config.hovered_alpha,
        config.dragged_alpha,
    ]
    .into_iter()
    .flatten()
    {
        validate_alpha(alpha)?;
    }
    checked_circle(
        layout.size.map(|v| v * 0.5),
        target_radius(config, layout.size)?,
        config.color,
    )?;
    if config.bounded {
        clip_corners(layout)?;
    }
    match config.focus {
        Some(ResolvedRippleFocus::Opacity(alpha)) => validate_alpha(alpha)?,
        Some(ResolvedRippleFocus::InsetRing {
            geometry,
            outer_stroke_color,
            inner_stroke_color,
        }) => {
            for value in [
                geometry.outer_stroke_inset_dp,
                geometry.outer_stroke_width_dp,
                geometry.inner_stroke_inset_dp,
                geometry.inner_stroke_width_dp,
            ] {
                if !value.is_finite() || value < 0.0 {
                    return Err(RippleError::InvalidFocusRing);
                }
            }
            validate_color(outer_stroke_color)?;
            validate_color(inner_stroke_color)?;
            focus_corners(layout, config)?;
            validate_focus_motion(motion.fast_spatial)?;
            validate_focus_motion(motion.fast_effects)?;
        }
        None => {}
    }
    Ok(())
}

fn validate_focus_motion(spec: MotionSpec) -> Result<(), RippleError> {
    spec.validate().map_err(|error| match error {
        MotionError::NativeCurve => RippleError::UnsupportedFocusMotion,
        _ => RippleError::Motion(error),
    })
}

fn validate_color(color: Color) -> Result<(), RippleError> {
    if [color.r, color.g, color.b, color.a]
        .into_iter()
        .all(f32::is_finite)
    {
        Ok(())
    } else {
        Err(RippleError::InvalidColor)
    }
}
fn validate_alpha(alpha: f32) -> Result<(), RippleError> {
    if alpha.is_finite() && (0.0..=1.0).contains(&alpha) {
        Ok(())
    } else {
        Err(RippleError::InvalidAlpha)
    }
}
pub(super) fn target_radius(config: ResolvedRipple, size: [f32; 2]) -> Result<f32, RippleError> {
    let radius = config
        .radius_dp
        .unwrap_or_else(|| RippleTokens::end_radius_dp(size[0], size[1], config.bounded));
    if radius.is_finite() && radius >= 0.0 {
        Ok(radius)
    } else {
        Err(RippleError::InvalidRadius)
    }
}
fn check_bounds(outline: &ShapeOutline, [width, height]: [f32; 2]) -> Result<(), RippleError> {
    if let ShapeOutline::Rectangle { rect } | ShapeOutline::RoundedRectangle { rect, .. } = outline
        && *rect != [0.0, 0.0, width, height]
    {
        return Err(RippleError::InvalidSize);
    }
    Ok(())
}

pub(super) fn clip_corners(layout: &RippleLayout) -> Result<[f32; 4], RippleError> {
    let Some(outline) = &layout.bounded_clip else {
        return Ok([0.0; 4]);
    };
    check_bounds(outline, layout.size)?;
    outline.rune_paint_corners().map_err(|error| match error {
        ShapeConversionError::UnsupportedRadius
        | ShapeConversionError::UnsupportedCornerTreatment => RippleError::UnsupportedBoundedClip,
        error => RippleError::Shape(error),
    })
}

/// Physical TL, TR, BR, BL lengths for the two painted borders, independent of clipping.
#[derive(Clone, Copy)]
pub(super) struct FocusCorners {
    sizes: [f32; 4],
    cut: bool,
}

pub(super) fn focus_corners(
    layout: &RippleLayout,
    config: ResolvedRipple,
) -> Result<FocusCorners, RippleError> {
    let sizes = match &layout.focus_ring_shape {
        Some(ShapeOutline::Path(path)) => {
            return Ok(FocusCorners {
                sizes: cut_corners(path, layout.size)?,
                cut: true,
            });
        }
        Some(outline) => {
            check_bounds(outline, layout.size)?;
            // The cubic path can paint validated radii beyond Rune's native clamp.
            match (outline, outline.rune_paint_corners()) {
                (
                    ShapeOutline::RoundedRectangle { radii, .. },
                    Err(ShapeConversionError::UnsupportedRadius),
                ) => *radii,
                (_, result) => result.map_err(RippleError::Shape)?,
            }
        }
        None => {
            [config
                .radius_dp
                .unwrap_or(0.0)
                .min(layout.size[0].min(layout.size[1]) * 0.5); 4]
        }
    };
    Ok(FocusCorners { sizes, cut: false })
}

// Only the closed, eight-vertex cut outline from CornerBasedShape is supported.
// Rune retains duplicate vertices at square corners and where adjacent cuts meet.
fn cut_corners(path: &Path, [width, height]: [f32; 2]) -> Result<[f32; 4], RippleError> {
    let area = Area::new(path, FillRule::NonZero);
    let [points] = area.contours() else {
        return Err(RippleError::UnsupportedFocusRingShape);
    };
    if points.len() != 8
        || area.is_empty()
        || area.bounds() != Some([0.0, 0.0, width, height])
        || points.iter().flatten().any(|v| !v.is_finite())
    {
        return Err(RippleError::UnsupportedFocusRingShape);
    }
    let (tl, tr, bl) = (points[0][1], points[3][1], points[6][0]);
    let (x, y) = (points[5][0], points[4][1]);
    // Only the bottom-right cut has both legs stored as differences. Recover
    // it from the shorter dimension and allow for subtraction rounding.
    let br = if width < height {
        width - x
    } else {
        height - y
    };
    let expected = Path::new().polygon([
        [0.0, tl],
        [tl, 0.0],
        [width - tr, 0.0],
        [width, tr],
        [width, y],
        [x, height],
        [bl, height],
        [0.0, height - bl],
    ]);
    // Reject crossed edges. Allow for rounding in the original corner fit.
    let fit = 1.0 + 2.0 * f32::EPSILON;
    if path != &expected
        || ((width - x) - (height - y)).abs() > f32::EPSILON * width.max(height)
        || (tl + bl).max(tr + br) > width.min(height) * fit
        || (tl + tr).max(bl + br) > width * fit
    {
        return Err(RippleError::UnsupportedFocusRingShape);
    }
    Ok([tl, tr, br, bl])
}

pub(super) fn checked_circle(
    center: [f32; 2],
    radius: f32,
    color: Color,
) -> Result<RippleCircle, RippleError> {
    if radius >= 0.0
        && [
            radius * 2.0,
            center[0],
            center[1],
            center[0] - radius,
            center[0] + radius,
            center[1] - radius,
            center[1] + radius,
        ]
        .into_iter()
        .all(f32::is_finite)
    {
        Ok(RippleCircle {
            center,
            radius,
            color,
        })
    } else {
        Err(RippleError::UnrepresentableSample)
    }
}
pub(super) fn fraction(elapsed: Duration, duration: Duration) -> f32 {
    if elapsed >= duration {
        1.0
    } else {
        elapsed.as_nanos() as f32 / duration.as_nanos() as f32
    }
}
pub(super) fn lerp(from: f32, to: f32, progress: f32) -> f32 {
    (1.0 - progress) * from + progress * to
}
pub(super) fn timestamp(tx: &Tx) -> Result<Duration, RippleError> {
    Duration::try_from_secs_f64(tx.t()).map_err(|_| RippleError::InvalidTime)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn focus_border(
    shape: Shape,
    size: [f32; 2],
    corners: FocusCorners,
    width: f32,
    inset: f32,
    scale: f32,
    color: Color,
) -> Result<Shape, RippleError> {
    if ![
        width,
        inset,
        width * scale,
        inset * scale,
        size[0] * scale,
        size[1] * scale,
    ]
    .into_iter()
    .all(f32::is_finite)
    {
        return Err(RippleError::UnrepresentableSample);
    }
    if width < 0.0 || size[0] <= 0.0 || size[1] <= 0.0 {
        return Ok(shape);
    }
    let width_px = if width == 0.0 {
        1.0
    } else {
        (width * scale).ceil()
    };
    let inset_px = (inset * scale).ceil().max(0.0);
    let total_px = (width_px + inset_px).min((size[0].min(size[1]) * scale * 0.5).ceil());
    let outer = inset_px / scale;
    let inner = total_px / scale;
    if ![outer, inner].into_iter().all(f32::is_finite) {
        return Err(RippleError::UnrepresentableSample);
    }
    if inner <= outer || outer * 2.0 >= size[0].min(size[1]) {
        return Ok(shape);
    }
    let contour = if corners.cut {
        inset_cut_rect
    } else {
        inset_round_rect
    };
    let path = contour(Path::new(), size, corners.sizes, outer);
    let path = if inner * 2.0 < size[0].min(size[1]) {
        contour(path, size, corners.sizes, inner)
    } else {
        path
    };
    Ok(shape.fill_path_with(
        &path,
        FillRule::EvenOdd,
        material_copy_alpha(color, color.a),
    ))
}

fn inset_cut_rect(path: Path, [width, height]: [f32; 2], cuts: [f32; 4], inset: f32) -> Path {
    let (right, bottom) = (width - inset, height - inset);
    let corners = [
        [inset, inset],
        [right, inset],
        [right, bottom],
        [inset, bottom],
    ];
    let mut points = Vec::with_capacity(8);
    points.extend(corners);
    let mut clipped = Vec::with_capacity(8);
    // The diagonal x + y = cut moves by sqrt(2) * inset, while the new
    // corner origin moves by 2 * inset. Clip each half-plane so touching
    // cuts meet cleanly even when the edge between them disappears.
    for ([x, y], cut) in corners.into_iter().zip(cuts) {
        let leg = cut - (2.0 - std::f32::consts::SQRT_2) * inset;
        if leg <= 0.0 {
            continue;
        }
        let distance = |[px, py]: [f32; 2]| {
            (f64::from(px) - f64::from(x)).abs() + (f64::from(py) - f64::from(y)).abs()
                - f64::from(leg)
        };
        let Some(mut previous) = points.last().copied() else {
            return path;
        };
        let mut a = distance(previous);
        for &point in &points {
            let b = distance(point);
            if a * b < 0.0 {
                let t = a / (a - b);
                clipped.push(std::array::from_fn(|i| {
                    let start = f64::from(previous[i]);
                    (start + t * (f64::from(point[i]) - start)) as f32
                }));
            }
            if b >= 0.0 {
                clipped.push(point);
            }
            previous = point;
            a = b;
        }
        std::mem::swap(&mut points, &mut clipped);
        clipped.clear();
    }
    path.polygon(points)
}

fn inset_round_rect(path: Path, size: [f32; 2], radii: [f32; 4], inset: f32) -> Path {
    let (left, top, right, bottom) = (inset, inset, size[0] - inset, size[1] - inset);
    // RoundRect fits all four radii together if a shrinking edge becomes
    // shorter than its corner pair after one radius has reached zero.
    let radii = radii.map(|r| (r - inset).max(0.0));
    let [tl, tr, br, bl] = radii;
    let mut fit = 1.0_f32;
    for (length, pair) in [
        (right - left, (tl + tr).max(bl + br)),
        (bottom - top, (tl + bl).max(tr + br)),
    ] {
        if pair > length {
            fit = fit.min(length / pair);
        }
    }
    let [tl, tr, br, bl] = radii.map(|r| r * fit);
    const K: f32 = 0.552_284_8;
    path.move_to([left + tl, top])
        .line_to([right - tr, top])
        .cubic_to(
            [right - tr + tr * K, top],
            [right, top + tr - tr * K],
            [right, top + tr],
        )
        .line_to([right, bottom - br])
        .cubic_to(
            [right, bottom - br + br * K],
            [right - br + br * K, bottom],
            [right - br, bottom],
        )
        .line_to([left + bl, bottom])
        .cubic_to(
            [left + bl - bl * K, bottom],
            [left, bottom - bl + bl * K],
            [left, bottom - bl],
        )
        .line_to([left, top + tl])
        .cubic_to(
            [left, top + tl - tl * K],
            [left + tl - tl * K, top],
            [left + tl, top],
        )
        .close()
}
