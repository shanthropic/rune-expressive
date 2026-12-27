// Copyright 2025 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Final-size circle/star morph and local arc-length segmentation.

use std::f32::consts::PI;
use std::rc::Rc;

use rune::{Shape, shape::LineCap};

use super::{Frame, ProgressIndicatorError, Resolved};
use crate::material_shapes::{CornerRounding, Cubic, Morph, Point, RoundedPolygon};

const MAX_VERTICES: usize = 256;
const MAX_POINTS: usize = 1_048_576;

struct CircularGeometry {
    count: usize,
    circle: RoundedPolygon,
    star: RoundedPolygon,
    morph: Morph,
}

impl CircularGeometry {
    pub fn new(count: usize) -> Result<Self, ProgressIndicatorError> {
        if !(5..=MAX_VERTICES).contains(&count) {
            return Err(ProgressIndicatorError::InvalidGeometry);
        }
        let radius = 1.0 / (PI / count as f32).cos();
        let vertices: Vec<_> = (0..count)
            .map(|i| {
                let angle = PI / count as f32 * 2.0 * i as f32;
                [angle.cos() * radius, angle.sin() * radius]
            })
            .collect();
        let circle = RoundedPolygon::from_vertices(
            &vertices,
            &vec![CornerRounding::new(1.0, 0.0); count],
            [0.0; 2],
        )
        .normalized();
        let vertices: Vec<_> = (0..count * 2)
            .map(|i| {
                let angle = if i % 2 == 0 {
                    PI / count as f32 * 2.0 * (i / 2) as f32
                } else {
                    PI / count as f32 * i as f32
                };
                let radius = if i % 2 == 0 { 1.0 } else { 0.75 };
                [angle.cos() * radius, angle.sin() * radius]
            })
            .collect();
        let rounding: Vec<_> = (0..count * 2)
            .map(|i| {
                if i % 2 == 0 {
                    CornerRounding::new(0.35, 0.4)
                } else {
                    CornerRounding::new(0.5, 0.0)
                }
            })
            .collect();
        let star = RoundedPolygon::from_vertices(&vertices, &rounding, [0.0; 2]).normalized();
        let morph = Morph::try_new(&circle, &star)
            .map_err(|_| ProgressIndicatorError::UnrepresentableSample)?;
        Ok(Self {
            count,
            circle,
            star,
            morph,
        })
    }
}

pub(super) fn validate(config: Resolved, size: Point) -> Result<usize, ProgressIndicatorError> {
    let valid = size
        .into_iter()
        .all(|v| v.is_finite() && v > 0.0 && v <= 1_000_000.0)
        && config.size.is_finite()
        && config.size > 0.0
        && config.active.width.is_finite()
        && config.active.width > 0.0
        && config.track.width.is_finite()
        && config.track.width > 0.0
        && config.active.width.max(config.track.width) < size[0].min(size[1])
        && config.wavelength.is_finite()
        && config.wavelength > 0.0
        && config.speed.is_finite()
        && config.gap.is_finite()
        && config.gap >= 0.0
        && [config.colors.0, config.colors.1]
            .into_iter()
            .all(|c| [c.r, c.g, c.b, c.a].into_iter().all(f32::is_finite));
    if !valid {
        return Err(ProgressIndicatorError::InvalidGeometry);
    }
    let radius = size[0].min(size[1]) / 2.0 - config.active.width / 2.0;
    let count = (2.0 * std::f64::consts::PI * f64::from(radius) / f64::from(config.wavelength))
        .round()
        .max(5.0);
    if count > MAX_VERTICES as f64 {
        return Err(ProgressIndicatorError::InvalidGeometry);
    }
    Ok(count as usize)
}

/// One pair of measured contours per indicator. Moving a segment changes only
/// its endpoints and rotation; changing amplitude leaves the track intact.
pub(super) struct Contours {
    pub size: Point,
    width: f32,
    amplitude: f32,
    morph: bool,
    geometry: Rc<CircularGeometry>,
    progress: Rc<Measure>,
    track: Rc<Measure>,
}

impl Contours {
    pub fn count(&self) -> usize {
        self.geometry.count
    }

    pub fn prepare(
        previous: Option<&Self>,
        config: Resolved,
        size: Point,
        frame: Frame,
    ) -> Result<Self, ProgressIndicatorError> {
        let count = validate(config, size)?;
        let previous = previous.filter(|c| c.geometry.count == count);
        let geometry = match previous {
            Some(c) => c.geometry.clone(),
            None => Rc::new(CircularGeometry::new(count)?),
        };
        let width = config.active.width;
        let previous = previous.filter(|c| c.size == size && c.width == width);
        let track = match previous {
            Some(c) => c.track.clone(),
            None => Rc::new(Measure::new(geometry.circle.cubics(), size, width)?),
        };
        let progress = if let Some(c) = previous
            && c.amplitude == frame.amplitude
            && c.morph == frame.morph
        {
            c.progress.clone()
        } else if frame.morph {
            let cubics = geometry
                .morph
                .try_as_cubics(frame.amplitude)
                .map_err(|_| ProgressIndicatorError::UnrepresentableSample)?;
            Rc::new(Measure::new(&cubics, size, width)?)
        } else if frame.amplitude == 0.0 {
            track.clone()
        } else {
            Rc::new(Measure::new(geometry.star.cubics(), size, width)?)
        };
        Ok(Self {
            size,
            width,
            amplitude: frame.amplitude,
            morph: frame.morph,
            geometry,
            progress,
            track,
        })
    }
}

pub(super) fn render(
    config: Resolved,
    frame: Frame,
    contours: &Contours,
) -> Result<Shape, ProgressIndicatorError> {
    if ![frame.amplitude, frame.sweep, frame.rotation, frame.offset]
        .into_iter()
        .all(f32::is_finite)
    {
        return Err(ProgressIndicatorError::UnrepresentableSample);
    }
    let size = contours.size;
    let progress = &contours.progress;
    let track = &contours.track;
    let stop = frame.sweep * progress.length;
    let cap = if config.active.cap == LineCap::Butt && config.track.cap == LineCap::Butt
        || size[1] > size[0]
    {
        0.0
    } else {
        config.active.width.max(config.track.width) / 2.0
    };
    let spacing = stop.min(cap) * 2.0 + stop.min(config.gap);
    let offset = if config.speed > 0.0 {
        frame.offset
    } else {
        0.0
    };
    let shift = offset * progress.length;
    let mut active = progress.segment(shift, shift + stop, config.speed > 0.0)?;
    let mut track = track.segment(
        frame.sweep * track.length + spacing,
        track.length - spacing,
        false,
    )?;
    let center = [size[0] / 2.0, size[1] / 2.0];
    rotate(&mut active, frame.rotation - offset * 360.0, center);
    rotate(&mut track, frame.rotation, center);
    if !active
        .iter()
        .chain(&track)
        .flatten()
        .copied()
        .all(f32::is_finite)
    {
        return Err(ProgressIndicatorError::UnrepresentableSample);
    }
    Ok(Shape::new()
        .stroke_with(
            track,
            false,
            config.track.width,
            config.track.cap,
            config.colors.1,
        )
        .stroke_with(
            active,
            false,
            config.active.width,
            config.active.cap,
            config.colors.0,
        ))
}

struct Measure {
    points: Vec<Point>,
    distances: Vec<f32>,
    length: f32,
}

impl Measure {
    fn new(cubics: &[Cubic], size: Point, width: f32) -> Result<Self, ProgressIndicatorError> {
        // Keep the Material circle/star cubics, their start-angle transform and
        // final-size flattening together. Path::arc would change that geometry.
        // Rune's documented Path::sample_at scans all segments per call and
        // exposes no vertex iterator or indexed extractor; resampling it here
        // would lose original vertices or take quadratic work for a full stroke.
        let first = cubics
            .first()
            .ok_or(ProgressIndicatorError::UnrepresentableSample)?
            .anchor0;
        let angle = 270.0_f32.to_radians() - (first[1] - 0.5).atan2(first[0] - 0.5);
        let (sin, cos) = angle.sin_cos();
        // ShapeUtil rotates around the source origin, then processPath recenters
        // control bounds. Rotating around 0.5 instead differs only by translation.
        let transform = |p: Point| {
            let p = [p[0] - 0.5, p[1] - 0.5];
            [
                (p[0] * cos - p[1] * sin) * (size[0] - width),
                (p[0] * sin + p[1] * cos) * (size[1] - width),
            ]
        };
        let mut bounds = [
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ];
        for cubic in cubics {
            for p in [cubic.anchor0, cubic.control0, cubic.control1, cubic.anchor1].map(transform) {
                for axis in 0..2 {
                    bounds[axis] = bounds[axis].min(p[axis]);
                    bounds[axis + 2] = bounds[axis + 2].max(p[axis]);
                }
            }
        }
        let center = [
            size[0] / 2.0 - (bounds[0] + bounds[2]) / 2.0,
            size[1] / 2.0 - (bounds[1] + bounds[3]) / 2.0,
        ];
        let transform = |p| {
            let p = transform(p);
            [p[0] + center[0], p[1] + center[1]]
        };
        let mut points = vec![transform(first)];
        for cubic in cubics {
            let cubic = Cubic::new(
                transform(cubic.anchor0),
                transform(cubic.control0),
                transform(cubic.control1),
                transform(cubic.anchor1),
            );
            let control_length = distance(cubic.anchor0, cubic.control0)
                + distance(cubic.control0, cubic.control1)
                + distance(cubic.control1, cubic.anchor1);
            if !control_length.is_finite() {
                return Err(ProgressIndicatorError::UnrepresentableSample);
            }
            let steps = ((control_length / 0.1).sqrt() * 0.5)
                .ceil()
                .clamp(1.0, 256.0) as usize;
            if points.len() + steps > MAX_POINTS {
                return Err(ProgressIndicatorError::InvalidGeometry);
            }
            for i in 1..=steps {
                points.push(cubic.point_on_curve(i as f32 / steps as f32));
            }
        }
        if !points.iter().flatten().copied().all(f32::is_finite) {
            return Err(ProgressIndicatorError::UnrepresentableSample);
        }
        let mut distances = Vec::with_capacity(points.len());
        distances.push(0.0);
        let mut length = 0.0;
        for pair in points.windows(2) {
            length += distance(pair[0], pair[1]);
            distances.push(length);
        }
        if !length.is_finite() || length <= 0.0 {
            return Err(ProgressIndicatorError::UnrepresentableSample);
        }
        Ok(Self {
            points,
            distances,
            length,
        })
    }

    fn segment(
        &self,
        start: f32,
        end: f32,
        repeat: bool,
    ) -> Result<Vec<Point>, ProgressIndicatorError> {
        if !start.is_finite() || !end.is_finite() {
            return Err(ProgressIndicatorError::UnrepresentableSample);
        }
        let start = start.max(0.0);
        let end = end.min(self.length * if repeat { 2.0 } else { 1.0 });
        if end <= start {
            return Ok(Vec::new());
        }
        let mut result = Vec::new();
        for lap in 0..if repeat { 2 } else { 1 } {
            let shift = lap as f32 * self.length;
            if end <= shift || start >= shift + self.length {
                continue;
            }
            let from = (start - shift).max(0.0);
            let to = (end - shift).min(self.length);
            let first = self.distances.partition_point(|d| *d <= from).max(1);
            for index in first..self.points.len() {
                let a = self.distances[index - 1];
                let b = self.distances[index];
                if b <= a {
                    continue;
                }
                if a >= to {
                    break;
                }
                let interpolate = |d: f32| {
                    let t = ((d - a) / (b - a)).clamp(0.0, 1.0);
                    [
                        super::lerp(self.points[index - 1][0], self.points[index][0], t),
                        super::lerp(self.points[index - 1][1], self.points[index][1], t),
                    ]
                };
                if result.is_empty() {
                    result.push(interpolate(from));
                }
                result.push(interpolate(to.min(b)));
                if b >= to {
                    break;
                }
            }
        }
        Ok(result)
    }
}

fn distance(a: Point, b: Point) -> f32 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

fn rotate(points: &mut [Point], degrees: f32, center: Point) {
    let (sin, cos) = degrees.to_radians().sin_cos();
    for p in points {
        let x = p[0] - center[0];
        let y = p[1] - center[1];
        *p = [center[0] + x * cos - y * sin, center[1] + x * sin + y * cos];
    }
}
