// Copyright 2020-2026 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Specialization of PagerSnapLayoutInfoProvider, SnapFlingBehavior,
//! SplineBasedDecay and FlingCalculator for an evenly spaced vertical wheel.

use std::time::Duration;

use rune::Decay;

use super::LAST_PAGE;
use super::state::{Config, Pager};
use crate::motion::{MotionError, MotionSpec, ScalarMotion, SpringSpec};

/// Fling distance cap, initial deceleration and final snap. One item by default.
/// `None` for decay uses the platform spline with Android's standard friction;
/// `Some` substitutes Rune's exponential decay in the approach phase.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollFieldFlingBehavior {
    max_fling_items: usize,
    pub decay_animation_spec: Option<Decay>,
    pub snap_animation_spec: MotionSpec,
}

impl Default for ScrollFieldFlingBehavior {
    fn default() -> Self {
        Self::new(1)
    }
}

impl ScrollFieldFlingBehavior {
    /// Panics if `max_fling_items` is zero.
    pub fn new(max_fling_items: usize) -> Self {
        assert!(max_fling_items > 0, "max_fling_items must be at least one");
        Self {
            max_fling_items,
            decay_animation_spec: None,
            snap_animation_spec: SpringSpec {
                stiffness: 400.0,
                damping_ratio: 1.0,
            }
            .into(),
        }
    }

    pub fn max_fling_items(&self) -> usize {
        self.max_fling_items
    }

    pub fn decay_animation_spec(mut self, decay: Decay) -> Self {
        self.decay_animation_spec = Some(decay);
        self
    }

    pub fn snap_animation_spec(mut self, spec: impl Into<MotionSpec>) -> Self {
        self.snap_animation_spec = spec.into();
        self
    }

    pub(super) fn validate(self) -> Result<(), MotionError> {
        if self
            .decay_animation_spec
            .is_some_and(|d| !d.rate.is_finite() || d.rate <= 0.0)
        {
            return Err(MotionError::InvalidValue);
        }
        self.snap_animation_spec.validate()
    }
}

#[derive(Clone, Copy)]
pub(super) enum Motion {
    Idle,
    Wheel(f64),
    Programmatic,
    SnapPending(f32),
    Approach(Approach),
    Snap(ScalarMotion),
}

impl Pager {
    // Resolve the destination once, at release. Reduced motion, accessibility
    // and the eventual snap all use the same velocity at the end of the approach.
    pub(super) fn release(
        &mut self,
        config: Config,
        velocity: f32,
        drag: f32,
    ) -> Result<(), MotionError> {
        let approach = Approach::new(self.position, velocity * config.scale, config)?;
        self.target = approach.snap_bound(drag, config);
        if config.reduced {
            self.settle(self.target);
        } else if approach.end == self.position {
            self.motion = Motion::SnapPending(approach.remaining_velocity);
        } else {
            self.motion = Motion::Approach(approach);
        }
        Ok(())
    }

    pub(super) fn advance(
        &mut self,
        config: Config,
        now: Duration,
        clock: f64,
    ) -> Result<(), MotionError> {
        let pitch = config.pitch_px;
        match &mut self.motion {
            Motion::Idle => return Ok(()),
            Motion::Wheel(deadline) if clock < *deadline => return Ok(()),
            Motion::Wheel(_) => self.snap(config, now, 0.0, false)?,
            Motion::Programmatic => {
                // PagerState pre-jumps long requests to one viewport from the
                // destination. Never tween the absolute ~50,000-page coordinate.
                let visible = self.visible(config).count().max(1) as f64;
                let distance = self.target as f64 - self.position;
                if distance.abs() >= 3.0 && distance.abs() > visible {
                    self.position = self.target as f64 - visible.copysign(distance);
                }
                self.snap(config, now, 0.0, true)?;
            }
            Motion::SnapPending(velocity) => {
                let velocity = *velocity;
                self.snap(config, now, velocity, false)?;
            }
            Motion::Approach(approach) => {
                let elapsed = now.saturating_sub(*approach.start.get_or_insert(now));
                let travel = f64::from(approach.sample(elapsed)?) / f64::from(pitch);
                if travel.abs() < (approach.end - approach.origin).abs() {
                    self.position = approach.origin + travel;
                    return Ok(());
                }
                self.position = approach.end;
                let velocity = approach.remaining_velocity;
                self.snap(config, now, velocity, false)?;
            }
            Motion::Snap(_) => {}
        }
        if let Motion::Snap(motion) = self.motion {
            let (offset_px, _) = motion.sample(now)?;
            let remaining = self.position - self.target as f64;
            // SnapFlingBehavior consumes up to the destination, even for an
            // underdamped override. Selection emphasis can overshoot separately.
            if !motion.running(now) || remaining * f64::from(offset_px) <= 0.0 {
                self.settle(self.target);
            } else {
                let position = self.target as f64 + f64::from(offset_px) / f64::from(pitch);
                if !position.is_finite() {
                    return Err(MotionError::UnrepresentableSample);
                }
                self.position = position.clamp(0.0, LAST_PAGE as f64);
            }
        }
        Ok(())
    }

    fn snap(
        &mut self,
        config: Config,
        now: Duration,
        velocity: f32,
        programmatic: bool,
    ) -> Result<(), MotionError> {
        // Use the same rounded pixel offset as snap_bound, including half-pixel ties.
        let pitch = f64::from(config.pitch_px);
        let from = ((self.position * pitch).round() - f64::from(self.target) * pitch) as f32;
        if !from.is_finite() || !velocity.is_finite() {
            return Err(MotionError::UnrepresentableSample);
        }
        if config.reduced || from == 0.0 {
            self.settle(self.target);
            return Ok(());
        }
        let spec = if programmatic {
            MotionSpec::Spring(SpringSpec {
                stiffness: 1500.0,
                damping_ratio: 1.0,
            })
        } else {
            config.fling.snap_animation_spec
        };
        let motion = match spec {
            MotionSpec::Spring(spring) if !programmatic => ScalarMotion::Spring {
                start: now,
                target: 0.0,
                // Int.VisibilityThreshold is one device pixel.
                animation: spring
                    .animation(from, 0.0, velocity, 1.0)
                    .ok_or(MotionError::InvalidSpring)?,
            },
            _ => ScalarMotion::start(from, 0.0, velocity, spec, now, false)?,
        };
        self.motion = Motion::Snap(motion);
        Ok(())
    }
}

#[derive(Clone, Copy)]
pub(super) struct Approach {
    start: Option<Duration>,
    origin: f64,
    end: f64,
    velocity: f32,
    remaining_velocity: f32,
    distance: f32,
    millis: u64,
    decay: Option<Decay>,
}

impl Approach {
    fn new(origin: f64, velocity: f32, config: Config) -> Result<Self, MotionError> {
        let decay = config.fling.decay_animation_spec;
        let (distance, millis) = if let Some(d) = decay {
            ((f64::from(velocity) / d.sanitized_rate()) as f32, 0)
        } else if velocity == 0.0 {
            (0.0, 0)
        } else {
            let friction = f64::from(0.015 * (9.80665 * 39.37 * config.scale * 160.0 * 0.84));
            let rate = f64::from((0.78_f64.ln() / 0.9_f64.ln()) as f32);
            let decel = (f64::from(INFLECTION * velocity.abs()) / friction).ln();
            let seconds = (decel / (rate - 1.0)).exp();
            if !seconds.is_finite() || seconds * 1e9 >= i64::MAX as f64 {
                return Err(MotionError::InvalidTime);
            }
            let px = (friction * (rate / (rate - 1.0) * decel).exp()) as f32;
            (px.copysign(velocity), (seconds * 1e9) as u64 / 1_000_000)
        };
        if !velocity.is_finite() || !distance.is_finite() {
            return Err(MotionError::UnrepresentableSample);
        }
        let cap = config.fling.max_fling_items.min(LAST_PAGE as usize);
        let pages = ((distance.abs() / config.pitch_px) as usize).clamp(1, cap);
        // Leave the last page to the snap. Evaluate velocity at that distance
        // so a late frame crossing it cannot change the chosen bound.
        let travel = ((pages - 1) as f64).copysign(f64::from(velocity));
        let end = (origin + travel).clamp(0.0, LAST_PAGE as f64);
        let limit = (end - origin) * f64::from(config.pitch_px);
        let remaining_velocity = if limit == 0.0 {
            velocity
        } else if let Some(d) = decay {
            // Eliminate time from x(t) = (v0 - v(t)) / k.
            (f64::from(velocity) - d.sanitized_rate() * limit) as f32
        } else if millis == 0 {
            0.0
        } else {
            let fraction = (limit / f64::from(distance)) as f32;
            let i = POSITIONS
                .partition_point(|&p| p <= fraction)
                .saturating_sub(1)
                .min(99);
            distance * spline_slope(i) * 1000.0 / millis as f32
        };
        if !remaining_velocity.is_finite() {
            return Err(MotionError::UnrepresentableSample);
        }
        Ok(Self {
            start: None,
            origin,
            end,
            velocity,
            remaining_velocity,
            distance,
            millis,
            decay,
        })
    }

    fn snap_bound(self, drag: f32, config: Config) -> i32 {
        // Pager offsets are whole device pixels. An aligned page belongs to
        // both bounds, even when the release velocity exceeds the threshold.
        let pitch = f64::from(config.pitch_px);
        let position = (self.end * pitch).round() / pitch;
        let upper = if self.remaining_velocity.abs() >= 400.0 * config.scale {
            self.remaining_velocity > 0.0
        } else {
            // The positional threshold uses the whole drag, including slop.
            let pages = f64::from(drag) / f64::from(config.pitch());
            let minimum = (56.0 / f64::from(config.pitch())).min(0.5);
            if pages.abs() < minimum {
                return position.round() as i32;
            }
            (pages.fract().abs() > 0.5) == (drag > 0.0)
        };
        if upper {
            position.ceil() as i32
        } else {
            position.floor() as i32
        }
    }

    fn sample(self, elapsed: Duration) -> Result<f32, MotionError> {
        let distance = if let Some(d) = self.decay {
            let (x, _) = d.sample_from(0.0, self.velocity.into(), elapsed.as_secs_f64());
            x as f32
        } else if elapsed.as_millis() >= self.millis.into() {
            self.distance
        } else {
            let t = (elapsed.as_millis() as f64 / self.millis as f64) as f32;
            let i = ((t * 100.0) as usize).min(99);
            let lo = i as f32 / 100.0;
            self.distance * (POSITIONS[i] + (t - lo) * spline_slope(i))
        };
        if !distance.is_finite() {
            return Err(MotionError::UnrepresentableSample);
        }
        Ok(distance)
    }
}

fn spline_slope(i: usize) -> f32 {
    let lo = i as f32 / 100.0;
    let hi = (i + 1) as f32 / 100.0;
    (POSITIONS[i + 1] - POSITIONS[i]) / (hi - lo)
}

// AndroidFlingSpline uses a 100-segment table. Its local slope supplies the
// handoff velocity, which the app bar's position-only decay does not expose.
const INFLECTION: f32 = 0.35;
const POSITIONS: [f32; 101] = {
    let mut result = [1.0; 101];
    let mut low = 0.0;
    let mut i = 0;
    while i < 100 {
        let t = i as f32 / 100.0;
        let mut high = 1.0;
        loop {
            let x = low + (high - low) * 0.5;
            let c = 3.0 * x * (1.0 - x);
            let time =
                c * ((1.0 - x) * (0.5 * INFLECTION) + x * (1.0 - (1.0 - INFLECTION))) + x * x * x;
            if (time - t).abs() < 1e-5 {
                result[i] = c * ((1.0 - x) * 0.5 + x) + x * x * x;
                break;
            }
            if time > t {
                high = x;
            } else {
                low = x;
            }
        }
        i += 1;
    }
    result
};
