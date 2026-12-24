// Copyright 2025 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

use rune::{Color, Shape, shape::LineCap};

use super::{Animation, Config, MAX_DIMENSION, ProgressIndicatorError};

const MAX_POINTS: usize = 32768;

fn subdivisions(height: f32, stroke: f32) -> usize {
    // Quadratic midpoint deviation <= 0.02 dp per flattened chord.
    (((height - stroke).abs() / 0.04).sqrt().ceil() as usize).clamp(4, MAX_POINTS - 1)
}

pub(super) fn validate_budget(
    size: [f32; 2],
    wavelength: f32,
    stroke: f32,
) -> Result<(), ProgressIndicatorError> {
    if !size
        .into_iter()
        .all(|v| v.is_finite() && v > 0.0 && v <= MAX_DIMENSION)
        || (wavelength > 0.0
            && (f64::from(size[0]) / f64::from(wavelength) * 2.0 + 4.0).floor()
                * subdivisions(size[1], stroke) as f64
                > (MAX_POINTS - 1) as f64)
    {
        return Err(ProgressIndicatorError::InvalidGeometry);
    }
    Ok(())
}

#[derive(Default)]
pub(super) struct DrawingCache {
    key: Option<[f32; 5]>,
    points: Vec<[f32; 2]>,
    lengths: Vec<f64>,
    scale: f64,
    previous: Shape,
}

impl DrawingCache {
    fn update(
        &mut self,
        size: [f32; 2],
        wavelength: f32,
        stroke: f32,
        flat: bool,
    ) -> Result<(), ProgressIndicatorError> {
        let key = [
            size[0],
            size[1],
            wavelength,
            stroke,
            if flat { 0.0 } else { 1.0 },
        ];
        if self.key == Some(key) {
            return Ok(());
        }
        validate_budget(size, wavelength, stroke)?;
        self.points.clear();
        self.lengths.clear();
        self.points.push([0.0, 0.0]);
        self.lengths.push(0.0);
        if flat || wavelength == 0.0 {
            self.points.push([size[0], 0.0]);
            self.lengths.push(f64::from(size[0]));
            self.scale = 1.0;
        } else {
            let half = f64::from(wavelength) / 2.0;
            let count =
                ((f64::from(size[0]) + f64::from(wavelength) * 2.0) / half).floor() as usize;
            let steps = subdivisions(size[1], stroke);
            for wave in 0..count {
                let control = f64::from(size[1] - stroke) * if wave % 2 == 0 { 1.0 } else { -1.0 };
                for step in 1..=steps {
                    let t = step as f64 / steps as f64;
                    let point = [
                        ((wave as f64 + t) * half) as f32,
                        (2.0 * (1.0 - t) * t * control) as f32,
                    ];
                    let previous = self.points[self.points.len() - 1];
                    let distance = (f64::from(point[0]) - f64::from(previous[0]))
                        .hypot(f64::from(point[1]) - f64::from(previous[1]));
                    let length = self.lengths[self.lengths.len() - 1] + distance;
                    self.points.push(point);
                    self.lengths.push(length);
                }
            }
            self.scale = self.lengths[self.lengths.len() - 1]
                / f64::from(self.points[self.points.len() - 1][0]);
        }
        self.key = Some(key);
        Ok(())
    }

    fn segment(
        &self,
        start: f32,
        end: f32,
        shift: f32,
        amplitude: f32,
        size: [f32; 2],
        rtl: bool,
    ) -> Vec<[f32; 2]> {
        let start = f64::from(start + shift) * self.scale;
        let end = f64::from(end + shift) * self.scale;
        let mut points = Vec::new();
        if end <= start {
            return points;
        }
        let first = self
            .lengths
            .partition_point(|&length| length <= start)
            .max(1);
        let last = self
            .lengths
            .partition_point(|&length| length < end)
            .min(self.points.len() - 1);
        for index in first..=last {
            let low = self.lengths[index - 1];
            let high = self.lengths[index];
            if high <= low {
                continue;
            }
            for length in [start.max(low), end.min(high)] {
                if length < low || length > high {
                    continue;
                }
                let a = self.points[index - 1];
                let b = self.points[index];
                let fraction = ((length - low) / (high - low)) as f32;
                let sampled = if length == low {
                    a
                } else if length == high {
                    b
                } else {
                    [
                        a[0] + (b[0] - a[0]) * fraction,
                        a[1] + (b[1] - a[1]) * fraction,
                    ]
                };
                let point = transform(
                    [sampled[0] - shift, size[1] * 0.5 + sampled[1] * amplitude],
                    size,
                    rtl,
                );
                if points.last() != Some(&point) {
                    points.push(point);
                }
            }
        }
        points
    }

    pub fn draw(
        &mut self,
        size: [f32; 2],
        config: Config,
        animation: Animation,
        rtl: bool,
        mut shape: Shape,
    ) -> Shape {
        let (wavelength, _) = config.wave(animation.indeterminate());
        if self
            .update(
                size,
                wavelength,
                config.active.width,
                animation.amplitude == 0.0,
            )
            .is_err()
        {
            return self.previous.clone();
        }
        shape.clear();
        let [width, height] = size;
        let half = height * 0.5;
        let cap = if (config.active.cap == LineCap::Butt && config.track.cap == LineCap::Butt)
            || height > width
        {
            0.0
        } else {
            (config.active.width.max(config.track.width) * 0.5).min(width * 0.5)
        };
        let (fractions, count) = animation.fractions();
        let (active_color, track_color) = config.colors.unwrap_or((Color::BLACK, Color::BLACK));
        let mut end_track = width - cap;
        let mut track_cursor = end_track;
        let mut gap = config.gap;
        let mut visible = false;
        // Tracks are emitted first, matching upstream's layer ordering.
        for index in 0..count {
            let tail = fractions[index * 2] * width;
            let head = fractions[index * 2 + 1] * width;
            if index == 0 {
                gap = if head < cap {
                    0.0
                } else {
                    (head - cap).min(config.gap)
                };
                visible = head >= cap;
            }
            let adjusted_head = head.clamp(cap, width - cap);
            let adjusted_tail = tail.clamp(cap, width - cap);
            let spacing = gap + if visible { cap * 2.0 } else { 0.0 };
            if end_track > adjusted_head + spacing {
                let target = cap.max(adjusted_head + spacing);
                if track_cursor != target {
                    shape = shape.segment(
                        transform([track_cursor, half], size, rtl),
                        transform([target, half], size, rtl),
                        config.track.width,
                        config.track.cap,
                        track_color,
                    );
                }
                track_cursor = target;
            }
            if head > tail {
                end_track = cap.max(adjusted_tail - spacing);
                track_cursor = end_track;
            }
        }
        if end_track > cap && track_cursor != cap {
            shape = shape.segment(
                transform([track_cursor, half], size, rtl),
                transform([cap, half], size, rtl),
                config.track.width,
                config.track.cap,
                track_color,
            );
        }
        let shift = if animation.amplitude > 0.0 {
            animation.phase as f32 * wavelength
        } else {
            0.0
        };
        for index in 0..count {
            let tail = fractions[index * 2];
            let head = fractions[index * 2 + 1];
            if head > tail {
                let points = self.segment(
                    (tail * width).clamp(cap, width - cap),
                    (head * width).clamp(cap, width - cap),
                    shift,
                    animation.amplitude,
                    size,
                    rtl,
                );
                shape = shape.stroke_with(
                    points,
                    false,
                    config.active.width,
                    config.active.cap,
                    active_color,
                );
            }
        }
        if !animation.indeterminate() {
            let mut stop = config.track.width.min(config.stop * animation.handoff);
            let offset = if stop == config.track.width {
                0.0
            } else {
                config.track.width * 0.25
            };
            let mut x = width - stop - offset;
            let progress_x = width * fractions[1] + cap;
            if x <= progress_x {
                stop = (stop - (progress_x - x)).max(0.0);
                x = progress_x;
            }
            if stop > 0.0 {
                let origin = transform(
                    if rtl {
                        [x + stop, half + stop * 0.5]
                    } else {
                        [x, half - stop * 0.5]
                    },
                    size,
                    rtl,
                );
                shape = shape.rounded_rect(
                    [origin[0], origin[1], stop, stop],
                    if config.track.cap == LineCap::Round {
                        stop * 0.5
                    } else {
                        0.0
                    },
                    active_color,
                );
            }
        }
        self.previous.clone_from(&shape);
        shape
    }
}

fn transform(point: [f32; 2], size: [f32; 2], rtl: bool) -> [f32; 2] {
    if rtl {
        [size[0] - point[0], size[1] - point[1]]
    } else {
        point
    }
}
