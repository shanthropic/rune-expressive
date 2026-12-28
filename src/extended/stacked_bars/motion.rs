use std::time::Duration;

use crate::{AnimatedValue, MotionError, MotionRole, MotionScheme};
use rune::Tx;

use super::layout::Frame;

type Track = AnimatedValue<f32, 1>;

// Keep the presented sample separate from both endpoints. An interrupted
// transition can then start exactly where the previous frame was drawn.
pub(super) struct Transition<T> {
    pub current: T,
    pub target: T,
    source: T,
    track: Track,
    pending: Option<MotionRole>,
    active: bool,
}

impl<T: Clone> Transition<T> {
    pub fn new(value: T) -> Self {
        Self {
            current: value.clone(),
            source: value.clone(),
            target: value,
            track: Track::new(1.).expect("finite constant"),
            pending: None,
            active: false,
        }
    }
    pub fn retarget(&mut self, value: T, role: MotionRole) {
        self.source = self.current.clone();
        self.target = value;
        self.pending = Some(role);
    }
    pub fn finish(&mut self) {
        self.current = self.target.clone();
        self.source = self.target.clone();
        self.pending = None;
        self.active = false;
    }
    pub fn pending(&self) -> bool {
        self.pending.is_some()
    }
    fn sample<U>(
        &self,
        clock: &Clock,
        tx: &mut Tx,
        interpolate: impl FnOnce(&T, &T, &Track, Duration) -> Result<U, MotionError>,
    ) -> Result<Option<Sample<U>>, MotionError> {
        if !self.active && !self.pending() {
            return Ok(None);
        }
        let track = if let Some(role) = self.pending {
            let track = Track::with_visibility_threshold(0., [0.001])?;
            track.animate_to_tx(1., clock.scheme.get(role), tx)?;
            track
        } else {
            self.track.clone()
        };
        let value = interpolate(&self.source, &self.target, &track, clock.now)?;
        Ok(Some(Sample { value, track }))
    }
    pub fn publish(&mut self, sample: Option<Sample<T>>, now: Duration) {
        if let Some(sample) = sample {
            self.pending = None;
            self.active = sample.track.is_running(now);
            self.track = sample.track;
            self.current = sample.value;
            if !self.active {
                self.finish()
            }
        }
    }
}

pub(super) struct Sample<T> {
    pub value: T,
    track: Track,
}

pub(super) struct Clock<'a> {
    pub now: Duration,
    pub scheme: &'a MotionScheme,
}

impl Clock<'_> {
    pub fn tween<T: Clone>(
        &self,
        transition: &Transition<T>,
        tx: &mut Tx,
        blend: impl FnOnce(&T, &T, f32) -> T,
    ) -> Result<Option<Sample<T>>, MotionError> {
        let sample = transition.sample(self, tx, |a, b, track, now| {
            let t = track.sample(now)?.value.clamp(0., 1.);
            Ok(blend(a, b, t))
        })?;
        if sample
            .as_ref()
            .is_some_and(|s| s.track.is_running(self.now))
        {
            crate::motion::wake_frame(tx)
        }
        Ok(sample)
    }
    pub fn bars(
        &self,
        transition: &Transition<Frame>,
        tx: &mut Tx,
        count: usize,
        stagger: Duration,
    ) -> Result<Option<Sample<Frame>>, MotionError> {
        let sample = transition.sample(self, tx, |a, b, track, now| {
            let mut progress = Vec::with_capacity(count);
            for i in 0..count {
                let delay = stagger.mul_f64(i as f64 / count.saturating_sub(1).max(1) as f64);
                progress.push(track.sample(now.saturating_sub(delay))?.value.clamp(0., 1.));
            }
            Ok(a.interpolate(b, &progress))
        })?;
        if sample
            .as_ref()
            .is_some_and(|s| s.track.is_running(self.now.saturating_sub(stagger)))
        {
            crate::motion::wake_frame(tx)
        }
        Ok(sample)
    }
}

pub(super) fn mix(a: &f32, b: &f32, t: f32) -> f32 {
    a + (b - a) * t
}
