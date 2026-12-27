//! Retargetable Material values and Rune's public poll/live integration.
//!
//! Store an `AnimatedValue` in application state. In the view call `sync` (or
//! `sync_live`) after declaring reduced-motion policy. Start motion from a handler
//! with `animate_to_tx`, and call `poll` (or `poll_live`) from the app's poll hook.
//! Rune's `Tx::t` supplies scaled animation time; zero-delay wakes request successive
//! display frames only while running. `Cx` has no public animation clock.
//!
//! `poll_live` publishes already-sampled values: bind the `Live` directly, without
//! `.smooth()`, and return `false` from an otherwise unchanged app poll. For values
//! used to build a view, store the returned sample and rebuild when it changes.
//! Call `sync_live` on every view build so a runtime reduced-motion change also
//! publishes the final value immediately. The Material path snaps under reduced
//! motion; native bindings use Rune's property-specific accessibility policy.

use std::{cell::Cell, fmt, time::Duration};

use rune::{
    Cx, El, Live, Transition, Tx,
    live::{Binding, LiveValue},
};

use super::value::MaterialValue;
use super::{DEFAULT_VISIBILITY_THRESHOLD, MotionSpec, SpringAnimation};

// Rune polls on visibility changes. A paused clock in a visible window has
// no corresponding resume notification, so keep its unfinished motion awake.
pub(crate) fn wake_frame(tx: &mut Tx) {
    if tx.window_visible() {
        tx.wake_after(Duration::ZERO);
    }
}

/// Start a poll for motion requested while building a view, before a `Tx` is
/// available. Remount only the observer so consecutive reversals get a fresh
/// wake without changing the paths of measured or interactive content.
pub(crate) fn poll_after_build() -> El {
    poll_after_build_at(rune::commit_generation())
}

pub(crate) fn poll_after_build_at(generation: u64) -> El {
    rune::el()
        .key(format!("material-motion-wake-{generation}"))
        .absolute(0.0, 0.0)
        .size(0.0, 0.0)
        .transition(Transition::none())
        .inert()
        .a11y_hidden()
        .on_mount_any(|tx| {
            tx.live_only();
            if tx.window_visible() {
                tx.request_poll();
            }
        })
}

/// Invalid requests and unrepresentable samples leave the trajectory unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotionError {
    InvalidValue,
    InvalidVelocity,
    InvalidThreshold,
    InvalidSpring,
    InvalidTime,
    /// A sampled lane, velocity, or converted value cannot be represented finitely.
    UnrepresentableSample,
    /// The native Rune curve is invalid or unsupported by this animation path.
    NativeCurve,
}

impl fmt::Display for MotionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidValue => "animation values require at least one finite lane",
            Self::InvalidVelocity => "animation velocity must have finite lanes",
            Self::InvalidThreshold => "visibility thresholds must be finite and positive",
            Self::InvalidSpring => "spring parameters or trajectory are not representable",
            Self::InvalidTime => "animation time must be finite, nonnegative and representable",
            Self::UnrepresentableSample => "sampled value or velocity is not finite",
            Self::NativeCurve => "native Rune curve is invalid or unsupported by this animation",
        })
    }
}

impl std::error::Error for MotionError {}

/// A presented value and its independent lane velocities, in units per second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ValueSample<T, const N: usize> {
    pub value: T,
    pub velocity: [f32; N],
}

#[derive(Clone, Copy, Debug)]
enum Phase<const N: usize> {
    Rest,
    Running {
        start: Duration,
        duration: Duration,
        lanes: [SpringAnimation; N],
    },
}

/// A scalar, vector or color spring, following Compose's sampling/completion rules.
///
/// Keep one instance per independently animated value and Rune window. Cloning
/// copies its trajectory; it does not share state. The default visibility threshold
/// is `0.01` on every lane, including spatial values and color. Rune's `Animatable`
/// trait is not publicly re-exported by the pinned Rune crate; `MaterialValue` also
/// supplies the different color conversion required by Compose.
#[derive(Clone, Debug)]
pub struct AnimatedValue<T: MaterialValue<N>, const N: usize> {
    target: Cell<T>,
    phase: Cell<Phase<N>>,
    threshold: [f32; N],
    reduced_motion: Cell<bool>,
}

impl<T: MaterialValue<N>, const N: usize> AnimatedValue<T, N> {
    pub fn new(value: T) -> Result<Self, MotionError> {
        Self::with_visibility_threshold(value, [DEFAULT_VISIBILITY_THRESHOLD; N])
    }

    pub fn with_visibility_threshold(value: T, threshold: [f32; N]) -> Result<Self, MotionError> {
        validate_value(value)?;
        if !threshold.into_iter().all(|v| v.is_finite() && v > 0.0) {
            return Err(MotionError::InvalidThreshold);
        }
        Ok(Self {
            target: Cell::new(value),
            phase: Cell::new(Phase::Rest),
            threshold,
            reduced_motion: Cell::new(false),
        })
    }

    pub fn target(&self) -> T {
        self.target.get()
    }

    /// Duration of the current vector animation: the longest lane duration.
    pub fn duration(&self) -> Duration {
        match self.phase.get() {
            Phase::Rest => Duration::ZERO,
            Phase::Running { duration, .. } => duration,
        }
    }

    pub fn is_running(&self, now: Duration) -> bool {
        match self.phase.get() {
            Phase::Rest => false,
            Phase::Running {
                start, duration, ..
            } => now.saturating_sub(start) < duration,
        }
    }

    /// Samples at an absolute animation timestamp. Before its start, samples time zero.
    /// All lanes keep their raw trajectories until the longest finishes; then all
    /// values snap to the original target and all velocities become zero.
    /// Returns `UnrepresentableSample` if finite starting conditions produce a
    /// non-finite value or velocity, without changing the trajectory. Non-finite
    /// lanes never reach `MaterialValue::from_vector`.
    pub fn sample(&self, now: Duration) -> Result<ValueSample<T, N>, MotionError> {
        Self::sample_phase(self.phase.get(), self.target.get(), now)
    }

    fn sample_phase(
        phase: Phase<N>,
        target: T,
        now: Duration,
    ) -> Result<ValueSample<T, N>, MotionError> {
        if let Phase::Running {
            start,
            duration,
            lanes,
        } = phase
        {
            let elapsed = now.saturating_sub(start);
            if elapsed < duration {
                let samples = lanes.map(|lane| lane.raw_sample(elapsed));
                if !samples
                    .iter()
                    .all(|s| s.value.is_finite() && s.velocity.is_finite())
                {
                    return Err(MotionError::UnrepresentableSample);
                }
                let value = T::from_vector(samples.map(|s| s.value));
                validate_value(value).map_err(|_| MotionError::UnrepresentableSample)?;
                return Ok(ValueSample {
                    value,
                    velocity: samples.map(|s| s.velocity),
                });
            }
        }
        Ok(ValueSample {
            value: target,
            velocity: [0.0; N],
        })
    }

    /// Starts from the current presented value and velocity. An equal target is a
    /// no-op, even if the spring changes. Native curve slots return `NativeCurve`;
    /// apply them with `MotionSpec::native_binding`.
    pub fn animate_to(
        &self,
        target: T,
        spec: impl Into<MotionSpec>,
        now: Duration,
    ) -> Result<bool, MotionError> {
        self.animate(target, spec.into(), now, None)
    }

    /// Gesture handoff with explicit lane velocities. Deliberately restarts even
    /// at the same target, so an impulse at rest is possible. For color, velocity
    /// lanes are `[alpha, L, a, b]`, never RGBA or premultiplied components.
    pub fn animate_to_with_velocity(
        &self,
        target: T,
        spec: impl Into<MotionSpec>,
        now: Duration,
        velocity: [f32; N],
    ) -> Result<bool, MotionError> {
        self.animate(target, spec.into(), now, Some(velocity))
    }

    fn animate(
        &self,
        target: T,
        spec: MotionSpec,
        now: Duration,
        velocity: Option<[f32; N]>,
    ) -> Result<bool, MotionError> {
        let to = validate_value(target)?;
        let MotionSpec::Spring(spec) = spec else {
            return Err(MotionError::NativeCurve);
        };
        if !spec.is_valid() {
            return Err(MotionError::InvalidSpring);
        }
        if velocity.is_some_and(|v| !v.into_iter().all(f32::is_finite)) {
            return Err(MotionError::InvalidVelocity);
        }
        if velocity.is_none() && target == self.target.get() {
            return Ok(false);
        }
        let sample = self.sample(now)?;
        let from = validate_value(sample.value)?;
        let velocity = velocity.unwrap_or(sample.velocity);
        if !velocity.into_iter().all(f32::is_finite) {
            return Err(MotionError::InvalidVelocity);
        }
        let first = spec
            .animation(from[0], to[0], velocity[0], self.threshold[0])
            .ok_or(MotionError::InvalidSpring)?;
        let mut lanes = [first; N];
        let mut duration = first.duration();
        for i in 1..N {
            lanes[i] = spec
                .animation(from[i], to[i], velocity[i], self.threshold[i])
                .ok_or(MotionError::InvalidSpring)?;
            duration = duration.max(lanes[i].duration());
        }
        let phase = if self.reduced_motion.get() || duration.is_zero() {
            Phase::Rest
        } else {
            Phase::Running {
                start: now,
                duration,
                lanes,
            }
        };
        Self::sample_phase(phase, target, now)?;
        self.target.set(target);
        self.phase.set(phase);
        Ok(true)
    }

    /// Direct manipulation: set a value and clear its velocity.
    pub fn snap_to(&self, value: T) -> Result<(), MotionError> {
        validate_value(value)?;
        self.target.set(value);
        self.phase.set(Phase::Rest);
        Ok(())
    }

    /// Enabling reduced motion lands the current animation immediately. Disabling
    /// it permits future motion; it never resumes the interrupted trajectory.
    pub fn set_reduced_motion(&self, reduced: bool) {
        self.reduced_motion.set(reduced);
        if reduced {
            self.phase.set(Phase::Rest);
        }
    }

    /// Call on each view build, after any `Cx::reduced_motion` override.
    pub fn sync<S>(&self, cx: &Cx<S>) {
        self.set_reduced_motion(cx.is_reduced_motion());
    }

    /// Handler entry point on Rune's scaled animation clock. Visible windows
    /// schedule a poll even for an immediate landing to update live bindings.
    pub fn animate_to_tx(
        &self,
        target: T,
        spec: impl Into<MotionSpec>,
        tx: &mut Tx,
    ) -> Result<bool, MotionError> {
        let now = timestamp(tx)?;
        let changed = self.animate_to(target, spec, now)?;
        if changed || self.is_running(now) {
            wake_frame(tx);
        }
        Ok(changed)
    }

    /// Explicit-velocity handoff from a Rune handler, with the same scheduling as
    /// `animate_to_tx`.
    pub fn animate_to_tx_with_velocity(
        &self,
        target: T,
        spec: impl Into<MotionSpec>,
        velocity: [f32; N],
        tx: &mut Tx,
    ) -> Result<bool, MotionError> {
        let changed = self.animate_to_with_velocity(target, spec, timestamp(tx)?, velocity)?;
        if changed {
            wake_frame(tx);
        }
        Ok(changed)
    }

    /// Call from the app poll hook. Requests another display frame only while
    /// running. Animation time follows Rune's window time scale, including pause;
    /// element-local `El::time_scale` does not change the public `Tx` clock.
    /// Visible windows retain a wake for paused, unfinished animation. Hidden
    /// windows resume polling on visibility change.
    /// A sample error leaves the trajectory unchanged and requests no further wake;
    /// the caller can handle it explicitly, for example with `snap_to`.
    pub fn poll(&self, tx: &mut Tx) -> Result<ValueSample<T, N>, MotionError> {
        let now = timestamp(tx)?;
        let sample = self.sample(now)?;
        if self.is_running(now) {
            wake_frame(tx);
        } else {
            self.phase.set(Phase::Rest);
        }
        Ok(sample)
    }
}

impl<T: MaterialValue<N> + LiveValue, const N: usize> AnimatedValue<T, N> {
    /// Synchronizes accessibility policy in the view and publishes any immediate
    /// landing. Bind this live value directly to `El::live_*`.
    pub fn sync_live<S>(&self, cx: &Cx<S>, live: &Live<T>) {
        self.sync(cx);
        if matches!(self.phase.get(), Phase::Rest) {
            live.snap(self.target.get());
        }
    }

    /// Publishes a sampled value without asking Rune to animate it again. The bool
    /// reports publication, not a need to rebuild: a poll that only calls this can
    /// return `false`. Rune's live subscription redraws the bound elements.
    /// A sampling error leaves the live value unchanged and propagates to the caller.
    pub fn poll_live(&self, tx: &mut Tx, live: &Live<T>) -> Result<bool, MotionError> {
        Ok(live.snap(self.poll(tx)?.value))
    }
}

impl MotionSpec {
    /// Native finite-curve path for an overridden scheme slot. Bind the result to
    /// Rune's `El::live_*`, and change the source with `Live::set`. Rune owns frame
    /// scheduling, interruption and its property-specific reduced-motion behavior.
    /// Returns `None` for invalid/non-finite curves and Material springs; use
    /// `AnimatedValue` for Material springs. Native color uses Rune's converter.
    pub fn native_binding<T: LiveValue>(self, value: &Live<T>) -> Option<Binding<T>> {
        match self {
            Self::Curve(_) => Some(value.smooth_with(self.to_rune_approx()?)),
            Self::Spring(_) => None,
        }
    }
}

fn validate_value<T: MaterialValue<N>, const N: usize>(value: T) -> Result<[f32; N], MotionError> {
    let vector = value.to_vector();
    if N == 0 || !vector.into_iter().all(f32::is_finite) {
        Err(MotionError::InvalidValue)
    } else {
        Ok(vector)
    }
}

fn timestamp(tx: &Tx) -> Result<Duration, MotionError> {
    Duration::try_from_secs_f64(tx.t()).map_err(|_| MotionError::InvalidTime)
}
