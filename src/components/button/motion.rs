// Copyright 2021 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Sampled rounded-corner motion for the expressive button adapter.

use std::{collections::VecDeque, time::Duration};

use rune::{Curve, Cx, Tx};

use crate::{
    interaction::{
        PressId, PressInteraction, PressInteractionReceiver, PressInteractionSource,
        ResolvedRipple, RippleError, RippleLayout, RippleState,
    },
    motion::{AnimatedValue, MotionError, MotionScheme, MotionSpec},
    shape::ShapeOutline,
};

use super::super::ButtonSize;

#[derive(Clone, Copy, Debug)]
struct CurveTrack {
    start: Duration,
    duration: Duration,
    curve: Curve,
    from: f32,
    target: f32,
    velocity: f32,
}

#[derive(Clone, Debug)]
pub(super) struct RadiusMotion {
    spring: AnimatedValue<f32, 1>,
    curve: Option<CurveTrack>,
}

impl RadiusMotion {
    pub(super) fn new(value: f32) -> Result<Self, MotionError> {
        Ok(Self {
            spring: AnimatedValue::new(value)?,
            curve: None,
        })
    }

    pub(super) fn target(&self) -> f32 {
        self.curve
            .map_or_else(|| self.spring.target(), |curve| curve.target)
    }

    pub(super) fn sample(&self, now: Duration) -> Result<(f32, f32), MotionError> {
        if let Some(curve) = self.curve {
            return curve.sample(now);
        }
        let sample = self.spring.sample(now)?;
        Ok((sample.value, sample.velocity[0]))
    }

    pub(super) fn running(&self, now: Duration) -> bool {
        self.curve
            .map_or_else(|| self.spring.is_running(now), |curve| curve.running(now))
    }

    pub(super) fn completed_curve(&self, now: Duration) -> bool {
        self.curve.is_some_and(|curve| !curve.running(now))
    }

    pub(super) fn set_reduced_motion(&mut self, reduced: bool) -> Result<(), MotionError> {
        self.spring.set_reduced_motion(reduced);
        if reduced && let Some(curve) = self.curve.take() {
            self.spring.snap_to(curve.target)?;
        }
        Ok(())
    }

    pub(super) fn retarget(
        &mut self,
        target: f32,
        spec: MotionSpec,
        now: Duration,
        reduced: bool,
    ) -> Result<(), MotionError> {
        if !target.is_finite() || target < 0.0 {
            return Err(MotionError::InvalidValue);
        }
        if target == self.target() {
            return Ok(());
        }
        let (from, velocity) = self.sample(now)?;
        if !from.is_finite() || !velocity.is_finite() {
            return Err(MotionError::UnrepresentableSample);
        }
        if reduced {
            let spring = self.spring.clone();
            spring.snap_to(target)?;
            self.spring = spring;
            self.curve = None;
            return Ok(());
        }
        match spec {
            MotionSpec::Spring(spring) => {
                let candidate = self.spring.clone();
                candidate.snap_to(from)?;
                candidate.animate_to_with_velocity(target, spring, now, [velocity])?;
                candidate.sample(now)?;
                self.spring = candidate;
                self.curve = None;
            }
            MotionSpec::Curve(Curve::Instant) => {
                let spring = self.spring.clone();
                spring.snap_to(target)?;
                self.spring = spring;
                self.curve = None;
            }
            MotionSpec::Curve(curve) => {
                let seconds = match curve {
                    Curve::Spring(spring) if valid_spring(spring) => {
                        spring.settling_duration_from(from, velocity, target, 0.001)
                    }
                    Curve::Spring(_) => return Err(MotionError::InvalidSpring),
                    Curve::Tween { duration, .. } => duration,
                    Curve::Hermite {
                        duration,
                        end_velocity,
                    } if end_velocity.is_finite() => duration,
                    Curve::Hermite { .. } => return Err(MotionError::InvalidVelocity),
                    Curve::Decay(_) | Curve::Instant => return Err(MotionError::NativeCurve),
                };
                if !seconds.is_finite() || seconds < 0.0 {
                    return Err(MotionError::NativeCurve);
                }
                let duration =
                    Duration::try_from_secs_f32(seconds).map_err(|_| MotionError::NativeCurve)?;
                let track = CurveTrack {
                    start: now,
                    duration,
                    curve,
                    from,
                    target,
                    velocity,
                };
                track.sample(now)?;
                let spring = self.spring.clone();
                spring.snap_to(target)?;
                self.spring = spring;
                self.curve = (!duration.is_zero()).then_some(track);
            }
        }
        Ok(())
    }

    pub(super) fn poll(&mut self, now: Duration) -> Result<f32, MotionError> {
        let (value, _) = self.sample(now)?;
        if self.curve.is_some() && !self.running(now) {
            self.curve = None;
        }
        Ok(value)
    }
}

fn valid_spring(spring: rune::Spring) -> bool {
    spring.duration.is_finite()
        && spring.duration > 0.0
        && spring.duration < 1.0e4
        && spring.bounce.is_finite()
        && spring.bounce > -1.0
        && spring.bounce < 1.0
}

impl CurveTrack {
    fn running(self, now: Duration) -> bool {
        now.saturating_sub(self.start) < self.duration
    }

    fn sample(self, now: Duration) -> Result<(f32, f32), MotionError> {
        let elapsed = now.saturating_sub(self.start);
        let (value, velocity) = if elapsed >= self.duration {
            (self.target, 0.0)
        } else {
            let t = elapsed.as_secs_f32();
            let d = self.duration.as_secs_f32();
            match self.curve {
                Curve::Spring(spring) => spring.sample(self.from, self.velocity, self.target, t),
                Curve::Tween { easing, .. } => {
                    let (progress, slope) = easing.eval_with_slope(t / d);
                    (
                        self.from + (self.target - self.from) * progress,
                        (self.target - self.from) * slope / d,
                    )
                }
                Curve::Hermite { end_velocity, .. } => {
                    let delta = self.from - self.target;
                    let c = (-3.0 * delta - (2.0 * self.velocity + end_velocity) * d) / (d * d);
                    let e = (2.0 * delta + (end_velocity + self.velocity) * d) / (d * d * d);
                    (
                        self.target + delta + t * (self.velocity + t * (c + t * e)),
                        self.velocity + t * (2.0 * c + t * 3.0 * e),
                    )
                }
                Curve::Decay(_) | Curve::Instant => return Err(MotionError::NativeCurve),
            }
        };
        if value.is_finite() && velocity.is_finite() {
            Ok((value, velocity))
        } else {
            Err(MotionError::UnrepresentableSample)
        }
    }
}

#[derive(Clone)]
struct ButtonShapeState {
    radius: RadiusMotion,
    layout: Option<RippleLayout>,
    configuration: Option<ResolvedRipple>,
    motion: MotionScheme,
    scale: f32,
    reduced: bool,
    size: Option<ButtonSize>,
    active: Vec<PressId>,
    radius_value: f32,
    now: Duration,
    initialized: bool,
}

pub(super) struct ButtonShapeMotion {
    source: PressInteractionSource,
    receiver: PressInteractionReceiver,
    pending: VecDeque<PressInteraction>,
    reconcile: Option<Vec<PressId>>,
    state: ButtonShapeState,
}

impl ButtonShapeMotion {
    pub(super) fn new(source: PressInteractionSource) -> Self {
        let radius = RadiusMotion::new(0.0).expect("zero is a valid button corner radius");
        Self {
            receiver: source.subscribe(),
            source,
            pending: VecDeque::new(),
            reconcile: None,
            state: ButtonShapeState {
                radius,
                layout: None,
                configuration: None,
                motion: MotionScheme::default(),
                scale: 1.0,
                reduced: false,
                size: None,
                active: Vec::new(),
                radius_value: 0.0,
                now: Duration::ZERO,
                initialized: false,
            },
        }
    }

    pub(super) fn set_layout(
        &mut self,
        configuration: Option<ResolvedRipple>,
        layout: RippleLayout,
        motion: MotionScheme,
        reduced: bool,
        scale: f32,
    ) {
        self.state.configuration = configuration;
        self.state.layout = Some(layout);
        self.state.motion = motion;
        self.state.reduced = reduced;
        self.state.scale = scale;
    }

    pub(super) fn radius(&self) -> f32 {
        self.state.radius_value
    }

    pub(super) fn sync_button<S: 'static>(
        &mut self,
        cx: &Cx<S>,
        size: ButtonSize,
        enabled: bool,
        ripple: &RippleState,
    ) -> Result<f32, RippleError> {
        let mut next = self.state.clone();
        let layout = next.layout.as_ref().ok_or(RippleError::MissingLayout)?;
        let resting = size.resting_corner_radius_for_size(layout.size);
        let pressed = size.pressed_corner_radius_dp().min(resting);
        let motion = cx
            .provided::<MotionScheme>()
            .map_or_else(MotionScheme::default, |scheme| *scheme);
        let reduced = cx.is_reduced_motion();
        let scale = cx.env().scale;
        next.motion = motion;
        next.reduced = reduced;
        next.scale = scale;
        next.radius.set_reduced_motion(reduced)?;

        if !enabled {
            if !next.initialized {
                next.radius.spring.snap_to(resting)?;
                next.radius_value = resting;
                next.initialized = true;
            }
            next.active.clear();
            next.radius
                .retarget(resting, motion.default_effects, next.now, true)?;
        } else {
            let active: Vec<_> = self
                .source
                .active()
                .into_iter()
                .filter_map(|event| match event {
                    PressInteraction::Pressed { id, .. } => Some(id),
                    _ => None,
                })
                .collect();
            let had_press = !next.active.is_empty();
            let has_press = !active.is_empty();
            next.active = active;
            let target = if has_press { pressed } else { resting };
            if !next.initialized {
                next.radius.spring.snap_to(resting)?;
                next.radius_value = resting;
                next.initialized = true;
            }
            if !had_press && has_press || next.radius.target() != target {
                next.radius
                    .retarget(target, motion.default_effects, next.now, reduced)?;
            }
        }

        next.size = Some(size);
        let (value, _) = next.radius.sample(next.now)?;
        let decorated = decorate_layout(
            next.layout.as_ref().ok_or(RippleError::MissingLayout)?,
            value,
        )?;
        ripple.configure(next.configuration, decorated, motion, reduced, scale)?;
        if !enabled {
            self.source.cancel_all();
            self.receiver.poll();
            self.pending.clear();
            self.reconcile = None;
        }
        next.radius_value = value;
        self.state = next;
        Ok(value)
    }

    pub(super) fn poll(&mut self, tx: &mut Tx, ripple: &RippleState) -> Result<bool, RippleError> {
        let now = Duration::try_from_secs_f64(tx.t()).map_err(|_| MotionError::InvalidTime)?;
        let batch = self.receiver.poll();
        let reconciled = if batch.dropped > 0 {
            self.pending.clear();
            let active = batch
                .active
                .iter()
                .filter_map(|event| match event {
                    PressInteraction::Pressed { id, .. } => Some(*id),
                    _ => None,
                })
                .collect::<Vec<_>>();
            self.reconcile = Some(active);
            self.reconcile.clone()
        } else {
            self.pending.extend(batch.events);
            self.reconcile.clone()
        };

        if self.pending.is_empty() && reconciled.is_none() && !self.state.radius.running(now) {
            let (sampled, _) = self.state.radius.sample(now)?;
            if sampled == self.state.radius_value
                && sampled == self.state.radius.target()
                && !self.state.radius.completed_curve(now)
            {
                self.state.now = now;
                return Ok(false);
            }
        }

        let mut next = self.state.clone();
        let mut active = next.active.clone();
        if let Some(active_now) = reconciled {
            let was_pressed = !active.is_empty();
            let is_pressed = !active_now.is_empty();
            active = active_now;
            if was_pressed != is_pressed {
                next.radius.retarget(
                    self.target_for(&next, is_pressed),
                    next.motion.default_effects,
                    now,
                    next.reduced,
                )?;
            }
        }
        for event in self.pending.iter().copied() {
            let before = active.len();
            match event {
                PressInteraction::Pressed { id, .. } if !active.contains(&id) => active.push(id),
                PressInteraction::Released { id, .. } | PressInteraction::Cancelled { id, .. } => {
                    active.retain(|active_id| *active_id != id);
                }
                _ => {}
            }
            if active.len() != before {
                let was_pressed = !next.active.is_empty();
                let is_pressed = !active.is_empty();
                if was_pressed != is_pressed {
                    next.active = active.clone();
                    next.radius.retarget(
                        self.target_for(&next, is_pressed),
                        next.motion.default_effects,
                        now,
                        next.reduced,
                    )?;
                }
            }
        }
        next.active = active;
        next.now = now;
        let old = next.radius_value;
        let value = next.radius.poll(now)?;
        let changed = value != old;
        if changed {
            let layout = decorate_layout(
                next.layout.as_ref().ok_or(RippleError::MissingLayout)?,
                value,
            )?;
            ripple.configure(
                next.configuration,
                layout,
                next.motion,
                next.reduced,
                next.scale,
            )?;
        }
        next.radius_value = value;
        if next.radius.running(now) {
            tx.wake_after(Duration::ZERO);
        }
        self.state = next;
        self.pending.clear();
        self.reconcile = None;
        Ok(changed)
    }

    pub(super) fn clear(&mut self) {
        self.source.cancel_all();
        self.receiver.poll();
        self.pending.clear();
        self.reconcile = None;
        self.state.active.clear();
        if let Some(layout) = &self.state.layout {
            let resting = self
                .state
                .size
                .map_or(layout.size[0].min(layout.size[1]) * 0.5, |size| {
                    size.resting_corner_radius_for_size(layout.size)
                });
            let _ = self.state.radius.spring.snap_to(resting);
            self.state.radius.curve = None;
            self.state.radius_value = resting;
            self.state.initialized = true;
        }
    }

    fn target_for(&self, state: &ButtonShapeState, pressed: bool) -> f32 {
        let Some(layout) = &state.layout else {
            return state.radius_value;
        };
        let resting = state
            .size
            .map_or(layout.size[0].min(layout.size[1]) * 0.5, |size| {
                size.resting_corner_radius_for_size(layout.size)
            });
        if pressed {
            state
                .size
                .map_or(resting, |size| size.pressed_corner_radius_dp().min(resting))
        } else {
            resting
        }
    }
}

fn decorate_layout(layout: &RippleLayout, radius: f32) -> Result<RippleLayout, RippleError> {
    if !radius.is_finite() || radius < 0.0 {
        return Err(RippleError::InvalidRadius);
    }
    let mut decorated = layout.clone();
    for outline in [&mut decorated.bounded_clip, &mut decorated.focus_ring_shape]
        .into_iter()
        .flatten()
    {
        let rect = match outline {
            ShapeOutline::RoundedRectangle { rect, .. } => *rect,
            ShapeOutline::Rectangle { rect } => *rect,
            ShapeOutline::Path(_) => return Err(RippleError::UnsupportedBoundedClip),
        };
        *outline = ShapeOutline::RoundedRectangle {
            rect,
            radii: [radius; 4],
        };
    }
    Ok(decorated)
}
