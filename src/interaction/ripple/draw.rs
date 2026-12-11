// Copyright 2026 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Focus-ring animation, geometry validation, and Rune drawing primitives for ripple.

use super::{
    PressId, ResolvedRipple, ResolvedRippleFocus, RippleCircle, RippleError, RippleLayout,
    RippleTokens,
};
use crate::color::material_copy_alpha;
use crate::motion::{
    MaterialEasing, MotionError, MotionScheme, MotionSpec, SpringAnimation, TweenAnimation,
};
use crate::shape::{ShapeConversionError, ShapeOutline};
use rune::{Color, Curve, Easing, FillRule, Path, Shape, Tx};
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

#[derive(Clone, Copy, Debug)]
pub(super) enum FocusMotion {
    Rest(f32),
    Spring {
        start: Duration,
        animation: SpringAnimation,
        target: f32,
    },
    Native {
        start: Duration,
        duration: Duration,
        curve: Curve,
        from: f32,
        target: f32,
        velocity: f32,
    },
}

impl FocusMotion {
    pub(super) fn target(self) -> f32 {
        match self {
            Self::Rest(target) | Self::Spring { target, .. } | Self::Native { target, .. } => {
                target
            }
        }
    }
    pub(super) fn running(self, now: Duration) -> bool {
        match self {
            Self::Rest(_) => false,
            Self::Spring {
                start, animation, ..
            } => now.saturating_sub(start) < animation.duration(),
            Self::Native {
                start, duration, ..
            } => now.saturating_sub(start) < duration,
        }
    }
    pub(super) fn sample(self, now: Duration) -> Result<(f32, f32), RippleError> {
        let value = match self {
            Self::Rest(value) => (value, 0.0),
            Self::Spring {
                start, animation, ..
            } => {
                let sample = animation.sample(now.saturating_sub(start));
                (sample.value, sample.velocity)
            }
            Self::Native {
                start,
                duration,
                curve,
                from,
                target,
                velocity,
            } => {
                let elapsed = now.saturating_sub(start);
                if elapsed >= duration {
                    (target, 0.0)
                } else {
                    let t = elapsed.as_secs_f32();
                    let d = duration.as_secs_f32();
                    match curve {
                        Curve::Spring(spring) => spring.sample(from, velocity, target, t),
                        Curve::Tween { easing, .. } => {
                            let (progress, slope) = easing.eval_with_slope(t / d);
                            (lerp(from, target, progress), (target - from) * slope / d)
                        }
                        Curve::Hermite { end_velocity, .. } => {
                            let delta = from - target;
                            let c = (-3.0 * delta - (2.0 * velocity + end_velocity) * d) / (d * d);
                            let e = (2.0 * delta + (end_velocity + velocity) * d) / (d * d * d);
                            (
                                target + delta + t * (velocity + t * (c + t * e)),
                                velocity + t * (2.0 * c + t * 3.0 * e),
                            )
                        }
                        _ => return Err(RippleError::UnsupportedFocusMotion),
                    }
                }
            }
        };
        if value.0.is_finite() && value.1.is_finite() {
            Ok(value)
        } else {
            Err(RippleError::UnrepresentableSample)
        }
    }
    pub(super) fn retarget(
        self,
        target: f32,
        spec: MotionSpec,
        now: Duration,
        reduced: bool,
    ) -> Result<Self, RippleError> {
        validate_focus_motion(spec)?;
        let (from, velocity) = self.sample(now)?;
        if reduced {
            return Ok(Self::Rest(target));
        }
        if self.target() == target {
            return Ok(self);
        }
        let next = match spec {
            MotionSpec::Spring(spring) => Self::Spring {
                start: now,
                target,
                animation: spring
                    .animation(from, target, velocity, 0.01)
                    .ok_or(MotionError::InvalidSpring)?,
            },
            MotionSpec::Curve(Curve::Instant) => Self::Rest(target),
            MotionSpec::Curve(curve) => {
                let seconds = match curve {
                    Curve::Spring(spring) => {
                        spring.settling_duration_from(from, velocity, target, 0.001)
                    }
                    Curve::Tween { duration, .. } | Curve::Hermite { duration, .. } => duration,
                    _ => return Err(RippleError::UnsupportedFocusMotion),
                };
                let duration = Duration::try_from_secs_f32(seconds)
                    .map_err(|_| RippleError::UnsupportedFocusMotion)?;
                if duration.is_zero() {
                    Self::Rest(target)
                } else {
                    Self::Native {
                        start: now,
                        duration,
                        curve,
                        from,
                        target,
                        velocity,
                    }
                }
            }
        };
        next.sample(now)?;
        Ok(next)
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
    match spec {
        MotionSpec::Spring(spring) => {
            spring
                .animation(0.0, 1.0, 0.0, 0.01)
                .ok_or(MotionError::InvalidSpring)?;
        }
        MotionSpec::Curve(curve) => {
            spec.to_rune_approx()
                .ok_or(RippleError::UnsupportedFocusMotion)?;
            if let Curve::Tween { easing, .. } = curve {
                let valid = match easing {
                    Easing::Linear => true,
                    Easing::CubicBezier(c) => {
                        [c.x1, c.y1, c.x2, c.y2].into_iter().all(f32::is_finite)
                            && (0.0..=1.0).contains(&c.x1)
                            && (0.0..=1.0).contains(&c.x2)
                    }
                    Easing::Steps(count, _) => count > 0,
                    Easing::Piecewise(stops) => {
                        !stops.is_empty()
                            && stops.iter().flatten().all(|value| value.is_finite())
                            && stops.windows(2).all(|pair| pair[0][0] <= pair[1][0])
                    }
                };
                if !valid {
                    return Err(RippleError::UnsupportedFocusMotion);
                }
            }
        }
    }
    Ok(())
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
fn outline_corners(
    outline: &ShapeOutline,
    size: [f32; 2],
    unsupported: RippleError,
) -> Result<[f32; 4], RippleError> {
    let rect = match outline {
        ShapeOutline::Rectangle { rect } | ShapeOutline::RoundedRectangle { rect, .. } => *rect,
        ShapeOutline::Path(_) => return Err(unsupported),
    };
    if rect != [0.0, 0.0, size[0], size[1]] {
        return Err(RippleError::InvalidSize);
    }
    outline.rune_paint_corners().map_err(|error| match error {
        ShapeConversionError::UnsupportedRadius
        | ShapeConversionError::UnsupportedCornerTreatment => unsupported,
        error => RippleError::Shape(error),
    })
}
pub(super) fn clip_corners(layout: &RippleLayout) -> Result<[f32; 4], RippleError> {
    match &layout.bounded_clip {
        Some(outline) => outline_corners(outline, layout.size, RippleError::UnsupportedBoundedClip),
        None => Ok([0.0; 4]),
    }
}
pub(super) fn focus_corners(
    layout: &RippleLayout,
    config: ResolvedRipple,
) -> Result<[f32; 4], RippleError> {
    match &layout.focus_ring_shape {
        Some(outline) => {
            outline_corners(outline, layout.size, RippleError::UnsupportedFocusRingShape)
        }
        None => Ok([config
            .radius_dp
            .unwrap_or(0.0)
            .min(layout.size[0].min(layout.size[1]) * 0.5); 4]),
    }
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
    (elapsed.as_secs_f64() / duration.as_secs_f64()).clamp(0.0, 1.0) as f32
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
    radii: [f32; 4],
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
    let path = inset_round_rect(Path::new(), size, radii, outer);
    let path = if inner * 2.0 < size[0].min(size[1]) {
        inset_round_rect(path, size, radii, inner)
    } else {
        path
    };
    Ok(shape.fill_path_with(
        &path,
        FillRule::EvenOdd,
        material_copy_alpha(color, color.a),
    ))
}

fn inset_round_rect(path: Path, size: [f32; 2], radii: [f32; 4], inset: f32) -> Path {
    let [tl, tr, br, bl] = radii.map(|r| (r - inset).max(0.0));
    let (left, top, right, bottom) = (inset, inset, size[0] - inset, size[1] - inset);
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
