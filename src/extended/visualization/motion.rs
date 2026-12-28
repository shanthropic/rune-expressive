// SPDX-License-Identifier: Apache-2.0

use crate::motion::ScalarMotion;
use crate::{AnimatedValue, MotionError, MotionRole, MotionScheme, MotionSpec};
use rune::Tx;
use std::time::Duration;

// AnimatedValue accepts Material springs only. For native overrides use the
// foundation's scalar sampler so every mark can share the same progress value.
#[derive(Clone)]
enum Track {
    Spring(AnimatedValue<f32, 1>),
    Native(ScalarMotion),
}

impl Track {
    fn start(clock: &Clock, role: MotionRole, tx: &mut Tx) -> Result<Self, MotionError> {
        match clock.scheme.get(role) {
            MotionSpec::Spring(spec) => {
                let track = AnimatedValue::with_visibility_threshold(0., [0.001])?;
                track.animate_to_tx(1., spec, tx)?;
                Ok(Self::Spring(track))
            }
            spec @ MotionSpec::Curve(_) => Ok(Self::Native(ScalarMotion::start(
                0., 1., 0., spec, clock.now, false,
            )?)),
        }
    }

    fn sample(&self, now: Duration) -> Result<f32, MotionError> {
        let progress = match self {
            Self::Spring(spring) => spring.sample(now)?.value,
            Self::Native(curve) => curve.sample(now)?.0,
        };
        Ok(progress.clamp(0., 1.))
    }

    fn is_running(&self, now: Duration) -> bool {
        match self {
            Self::Spring(spring) => spring.is_running(now),
            Self::Native(curve) => curve.running(now),
        }
    }
}

// The view supplies targets before a Tx exists. Keep the last drawn sample
// separate so an interrupted transition can start exactly where it was drawn.
pub struct Transition<T> {
    pub current: T,
    pub target: T,
    source: T,
    track: Option<Track>,
    pending: Option<MotionRole>,
}

impl<T: Clone> Transition<T> {
    pub fn new(value: T) -> Self {
        Self {
            current: value.clone(),
            source: value.clone(),
            target: value,
            track: None,
            pending: None,
        }
    }

    pub fn retarget(&mut self, value: T, role: MotionRole) {
        self.source.clone_from(&self.current);
        self.target = value;
        self.pending = Some(role);
    }

    pub fn finish(&mut self) {
        self.current.clone_from(&self.target);
        self.source.clone_from(&self.target);
        self.pending = None;
        self.track = None;
    }

    pub fn pending(&self) -> bool {
        self.pending.is_some()
    }

    fn sample(
        &self,
        clock: &Clock,
        tx: &mut Tx,
        stagger: Duration,
        interpolate: impl FnOnce(&T, &T, &Track) -> Result<T, MotionError>,
    ) -> Result<Option<Sample<T>>, MotionError> {
        let track = if let Some(role) = self.pending {
            Track::start(clock, role, tx)?
        } else if let Some(track) = &self.track {
            track.clone()
        } else {
            return Ok(None);
        };
        let value = interpolate(&self.source, &self.target, &track)?;
        if track.is_running(clock.now.saturating_sub(stagger)) {
            crate::motion::wake_frame(tx);
        }
        Ok(Some(Sample { value, track }))
    }

    /// Commit after all the tracks in the scene have sampled successfully.
    pub fn publish(&mut self, sample: Option<Sample<T>>, now: Duration) {
        if let Some(sample) = sample {
            if sample.track.is_running(now) {
                self.pending = None;
                self.track = Some(sample.track);
                self.current = sample.value;
            } else {
                self.finish();
            }
        }
    }
}

pub struct Sample<T> {
    pub value: T,
    track: Track,
}

pub struct Clock<'a> {
    pub now: Duration,
    pub scheme: &'a MotionScheme,
}

impl<'a> Clock<'a> {
    pub fn new(tx: &Tx, scheme: &'a MotionScheme) -> Result<Self, MotionError> {
        let now = Duration::try_from_secs_f64(tx.t()).map_err(|_| MotionError::InvalidTime)?;
        Ok(Self { now, scheme })
    }

    pub fn tween<T: Clone>(
        &self,
        transition: &Transition<T>,
        tx: &mut Tx,
        blend: impl FnOnce(&T, &T, f32) -> T,
    ) -> Result<Option<Sample<T>>, MotionError> {
        transition.sample(self, tx, Duration::ZERO, |a, b, track| {
            let t = track.sample(self.now)?;
            Ok(blend(a, b, t))
        })
    }

    pub fn staggered<T: Clone>(
        &self,
        transition: &Transition<T>,
        tx: &mut Tx,
        count: usize,
        stagger: Duration,
        interpolate: impl FnOnce(&T, &T, &[f32]) -> T,
    ) -> Result<Option<Sample<T>>, MotionError> {
        transition.sample(self, tx, stagger, |a, b, track| {
            let mut progress = Vec::with_capacity(count);
            for i in 0..count {
                let delay = stagger.mul_f64(i as f64 / count.saturating_sub(1).max(1) as f64);
                progress.push(track.sample(self.now.saturating_sub(delay))?);
            }
            Ok(interpolate(a, b, &progress))
        })
    }
}

pub fn mix(a: &f32, b: &f32, t: f32) -> f32 {
    a + (b - a) * t
}
