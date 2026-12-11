// Copyright 2021 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Shared interaction elevation transitions from Material3's internal/Elevation.kt.

use std::{cell::Cell, time::Duration};

use rune::{Cx, Live, Tx};

use crate::interaction::StateLayer;
use crate::motion::{MaterialEasing, MotionError, TweenAnimation, ValueSample};

#[derive(Clone, Copy, Debug)]
enum Phase {
    Rest,
    Running {
        start: Duration,
        animation: TweenAnimation,
    },
}

/// Retained Material elevation motion, independent of tonal overlays and shadow rendering.
///
/// Components choose their own elevation values and latest eligible interaction. Entering any
/// interaction uses 120 ms FastOutSlowIn; leaving hover uses 120 ms and leaving press, focus or
/// drag uses 150 ms with the reference outgoing cubic. With neither interaction the value snaps.
/// Disabled components call `snap_to` with their disabled elevation. No shadow recipe is implied.
///
/// Call `sync` on each view build, `animate_to_tx` in handlers and `poll` in the app poll hook.
/// The clock and live-publication contract matches `AnimatedValue`.
#[derive(Clone, Debug)]
pub struct AnimatedElevation {
    target: Cell<f32>,
    phase: Cell<Phase>,
    reduced_motion: Cell<bool>,
}

impl AnimatedElevation {
    pub fn new(elevation_dp: f32) -> Result<Self, MotionError> {
        validate(elevation_dp)?;
        Ok(Self {
            target: Cell::new(elevation_dp),
            phase: Cell::new(Phase::Rest),
            reduced_motion: Cell::new(false),
        })
    }

    pub fn target(&self) -> f32 {
        self.target.get()
    }

    pub fn is_running(&self, now: Duration) -> bool {
        match self.phase.get() {
            Phase::Rest => false,
            Phase::Running { start, animation } => now.saturating_sub(start) < animation.duration(),
        }
    }

    pub fn sample(&self, now: Duration) -> Result<ValueSample<f32, 1>, MotionError> {
        match self.phase.get() {
            Phase::Rest => Ok(ValueSample {
                value: self.target.get(),
                velocity: [0.0],
            }),
            Phase::Running { start, animation } => animation.sample(now.saturating_sub(start)),
        }
    }

    /// Retargets from the presented value. An unchanged target keeps the current trajectory.
    /// Invalid inputs or samples leave the trajectory unchanged.
    pub fn animate_to(
        &self,
        target_dp: f32,
        from: Option<StateLayer>,
        to: Option<StateLayer>,
        now: Duration,
    ) -> Result<bool, MotionError> {
        validate(target_dp)?;
        if target_dp == self.target.get() {
            return Ok(false);
        }
        let sample = self.sample(now)?;
        let spec = if to.is_some() {
            Some((120, MaterialEasing::FastOutSlowIn))
        } else {
            from.map(|interaction| {
                (
                    if interaction == StateLayer::Hovered {
                        120
                    } else {
                        150
                    },
                    MaterialEasing::ElevationExit,
                )
            })
        };
        let phase = match spec {
            Some((millis, easing)) if !self.reduced_motion.get() => Phase::Running {
                start: now,
                animation: TweenAnimation::new(
                    sample.value,
                    target_dp,
                    sample.velocity[0],
                    Duration::from_millis(millis),
                    easing,
                )?,
            },
            _ => Phase::Rest,
        };
        self.target.set(target_dp);
        self.phase.set(phase);
        Ok(true)
    }

    /// Sets the elevation immediately, including when a component becomes disabled.
    pub fn snap_to(&self, elevation_dp: f32) -> Result<(), MotionError> {
        validate(elevation_dp)?;
        self.target.set(elevation_dp);
        self.phase.set(Phase::Rest);
        Ok(())
    }

    pub fn sync<S>(&self, cx: &Cx<S>) {
        self.reduced_motion.set(cx.is_reduced_motion());
        if self.reduced_motion.get() {
            self.phase.set(Phase::Rest);
        }
    }

    pub fn animate_to_tx(
        &self,
        target_dp: f32,
        from: Option<StateLayer>,
        to: Option<StateLayer>,
        tx: &mut Tx,
    ) -> Result<bool, MotionError> {
        let now = timestamp(tx)?;
        let changed = self.animate_to(target_dp, from, to, now)?;
        if changed || self.is_running(now) {
            tx.wake_after(Duration::ZERO);
        }
        Ok(changed)
    }

    /// Requests frames only while motion is unfinished; a paused trajectory retains its wake
    /// because pinned Rune has no clock-resume subscription.
    pub fn poll(&self, tx: &mut Tx) -> Result<ValueSample<f32, 1>, MotionError> {
        let now = timestamp(tx)?;
        let sample = self.sample(now)?;
        if self.is_running(now) {
            tx.wake_after(Duration::ZERO);
        } else {
            self.phase.set(Phase::Rest);
        }
        Ok(sample)
    }

    /// Call on each view build. Bind the live value directly, without another smoothing curve.
    pub fn sync_live<S>(&self, cx: &Cx<S>, live: &Live<f32>) {
        self.sync(cx);
        if matches!(self.phase.get(), Phase::Rest) {
            live.snap(self.target.get());
        }
    }

    /// Publishes without requiring a view rebuild. An otherwise unchanged poll returns false.
    pub fn poll_live(&self, tx: &mut Tx, live: &Live<f32>) -> Result<bool, MotionError> {
        Ok(live.snap(self.poll(tx)?.value))
    }
}

fn validate(value: f32) -> Result<(), MotionError> {
    if value.is_finite() && value >= 0.0 {
        Ok(())
    } else {
        Err(MotionError::InvalidValue)
    }
}

fn timestamp(tx: &Tx) -> Result<Duration, MotionError> {
    Duration::try_from_secs_f64(tx.t()).map_err(|_| MotionError::InvalidTime)
}
