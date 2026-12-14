// Copyright 2024 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! AndroidX Material3 1.6.0-alpha03 `internal/AnimatedShape.kt` and Compose
//! Foundation's rounded and cut corner interpolation at `eb1a68925b0b9759246783c594a7533e600dbc8c`.

use std::{cell::RefCell, rc::Rc, time::Duration};

use rune::{Cx, Tx};

use super::{CornerBasedShape, CornerSize, CornerTreatment, Shape, ShapeConversionError};
use crate::motion::{MotionError, MotionSpec, ScalarMotion};

impl Shape {
    fn validate_corners(&self) -> Result<(), ShapeConversionError> {
        if let Self::CornerBased(shape) = self {
            shape
                .corners
                .iter()
                .try_for_each(CornerSize::validate_static)?;
        }
        Ok(())
    }

    /// Interpolates logical corners before fitting or mirroring the outline.
    /// Percentages and custom corner sizes resolve against each use's bounds.
    /// Finite overshoot is allowed and negative extrapolated sizes become zero.
    ///
    /// A rectangle supplies zero corners for rounded and cut shapes in either
    /// direction. Different treatments and arbitrary paths switch at `0.5`.
    /// Matching custom treatments retain their shared path builder. Both
    /// endpoints must have valid dp and percentage corners. Custom sizes are
    /// checked when the actual bounds are known.
    pub fn lerp(&self, other: &Self, progress: f32) -> Result<Self, ShapeConversionError> {
        if !progress.is_finite() {
            return Err(ShapeConversionError::InvalidProgress);
        }
        self.validate_corners()?;
        other.validate_corners()?;
        Ok(Endpoint::new(self.clone())
            .blend(&Endpoint::new(other.clone()), progress, false)?
            .shape)
    }
}

fn mix(from: f32, to: f32, progress: f32) -> Result<f32, ShapeConversionError> {
    let value = (1.0 - progress) * from + progress * to;
    if !value.is_finite() || from < 0.0 || to < 0.0 {
        return Err(ShapeConversionError::InvalidCorner);
    }
    Ok(value.max(0.0))
}

// Ordinary interruptions stay affine in the smaller dimension. `prior` is
// the weight of the last custom or clamped result, if there was one.
#[derive(Clone, Copy, Debug, Default)]
struct LinearCorner {
    dp: f32,
    fraction: f32,
    prior: f32,
}

impl LinearCorner {
    fn blend(self, to: &CornerSize, t: f32) -> Option<Self> {
        // An initial shape can come directly from the infallible constructor.
        // Never fold an invalid input into a valid-looking clamped coefficient.
        to.validate_static().ok()?;
        let (dp, fraction) = match to {
            CornerSize::Dp(dp) => (*dp, 0.0),
            CornerSize::Percent(percent) => (0.0, *percent / 100.0),
            CornerSize::Custom(_) => return None,
        };
        let dp = (1.0 - t) * self.dp + t * dp;
        let fraction = (1.0 - t) * self.fraction + t * fraction;
        let prior = (1.0 - t) * self.prior;
        // Opposite signs can put the zero crossing inside the layout range.
        // In that case we must clamp at this step, before the next blend.
        let terms = [dp, fraction, prior];
        if terms.iter().all(|x| x.is_finite() && *x >= 0.0) {
            Some(Self {
                dp,
                fraction,
                prior,
            })
        } else if terms.iter().all(|x| x.is_finite() && *x <= 0.0) {
            Some(Self::default())
        } else {
            None
        }
    }

    fn resolve(self, prior: f32, size: [f32; 2]) -> f32 {
        self.dp + self.fraction * size[0].min(size[1]) + self.prior * prior
    }
}

// Only a new callback or a size-dependent clamp needs another step. Share
// its immutable prefix with saved shapes and cloned trajectories.
#[derive(Clone, Default)]
struct CornerHistory {
    step: Option<(Rc<Self>, CornerSize, f32)>,
    tail: LinearCorner,
}

impl CornerHistory {
    fn blend(mut self: Rc<Self>, to: &CornerSize, t: f32) -> Rc<Self> {
        if let Some(linear) = self.tail.blend(to, t) {
            Rc::make_mut(&mut self).tail = linear;
            self
        } else {
            Rc::new(Self {
                step: Some((self, to.clone(), t)),
                tail: LinearCorner {
                    prior: 1.0,
                    ..LinearCorner::default()
                },
            })
        }
    }

    fn resolve(&self, size: [f32; 2]) -> Result<f32, ShapeConversionError> {
        // Replay in capture order without recursive callbacks. Ordinary dp
        // and percentage blends have no steps and allocate nothing here.
        let mut pending = Vec::new();
        let mut current = self;
        while let Some((previous, corner, t)) = &current.step {
            pending.push((&current.tail, corner, *t));
            current = previous;
        }
        let mut value = current.tail.resolve(0.0, size);
        for (linear, corner, t) in pending.into_iter().rev() {
            value = linear.resolve(mix(value, corner.resolve(size)?, t)?, size);
        }
        Ok(value)
    }
}

impl Drop for CornerHistory {
    fn drop(&mut self) {
        // Long custom transitions must also release their prefixes iteratively.
        while let Some((previous, _, _)) = self.step.take() {
            self.step = Rc::into_inner(previous).and_then(|mut prior| prior.step.take());
        }
    }
}

#[derive(Clone)]
struct Endpoint {
    shape: Shape,
    history: [Option<Rc<CornerHistory>>; 4],
}

impl std::fmt::Debug for Endpoint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.shape.fmt(f)
    }
}

impl Endpoint {
    fn new(shape: Shape) -> Self {
        Self {
            shape,
            history: [const { None }; 4],
        }
    }

    fn blend(
        &self,
        target: &Self,
        progress: f32,
        capture: bool,
    ) -> Result<Self, ShapeConversionError> {
        if progress == 0.0 || self.shape == target.shape {
            return Ok(self.clone());
        }
        if progress == 1.0 {
            return Ok(target.clone());
        }
        let zero = [CornerSize::NONE; 4];
        let (a, b, treatment, t) = match (&self.shape, &target.shape) {
            (Shape::CornerBased(a), Shape::CornerBased(b)) if a.treatment == b.treatment => {
                // After a reversal the previously captured shape is the destination.
                if capture && target.history.iter().any(Option::is_some) {
                    (&b.corners, &a.corners, &b.treatment, 1.0 - progress)
                } else {
                    (&a.corners, &b.corners, &a.treatment, progress)
                }
            }
            (Shape::CornerBased(a), Shape::Rectangle)
                if !matches!(a.treatment, CornerTreatment::Custom(_)) =>
            {
                (&a.corners, &zero, &a.treatment, progress)
            }
            (Shape::Rectangle, Shape::CornerBased(b))
                if !matches!(b.treatment, CornerTreatment::Custom(_)) =>
            {
                (&b.corners, &zero, &b.treatment, 1.0 - progress)
            }
            _ => return Ok(if progress < 0.5 { self } else { target }.clone()),
        };
        let mut history = [const { None }; 4];
        let mut corners = [CornerSize::NONE; 4];
        for (i, corner) in corners.iter_mut().enumerate() {
            let previous = self.history[i].as_ref().or(target.history[i].as_ref());
            *corner = if a[i] == b[i] {
                history[i] = previous.cloned();
                a[i].clone()
            } else if let (CornerSize::Dp(x), CornerSize::Dp(y)) = (&a[i], &b[i]) {
                CornerSize::Dp(mix(*x, *y, t)?)
            } else if capture {
                let layers = previous
                    .cloned()
                    .unwrap_or_else(|| Rc::<CornerHistory>::default().blend(&a[i], 1.0))
                    .blend(&b[i], t);
                history[i] = Some(Rc::clone(&layers));
                CornerSize::custom(move |size| layers.resolve(size).unwrap_or(f32::NAN))
            } else {
                let (x, y) = (a[i].clone(), b[i].clone());
                // Custom sizes report invalid values through CornerSize::resolve.
                let resolve = move |size| mix(x.resolve(size)?, y.resolve(size)?, t);
                CornerSize::custom(move |size| resolve(size).unwrap_or(f32::NAN))
            };
        }
        Ok(Self {
            shape: Shape::CornerBased(CornerBasedShape {
                corners,
                treatment: treatment.clone(),
            }),
            history,
        })
    }
}

#[derive(Clone, Debug)]
struct State {
    start: Endpoint,
    target: Endpoint,
    motion: ScalarMotion,
    reduced: bool,
    cache: Option<(f32, Shape)>,
    displayed: Shape,
}

impl State {
    fn settle(&mut self) {
        // Release interrupted blends once their bounds-dependent inputs are no longer needed.
        self.start = self.target.clone();
        self.motion = ScalarMotion::Rest(1.0);
        self.cache = None;
    }
}

/// Retained four-corner motion on Rune's scaled animation clock.
///
/// Call [`Self::sync`] in the view, [`Self::animate_to_tx`] in handlers and
/// [`Self::poll`] in the app poll hook. Reuse [`Self::shape`] for layout,
/// optical centering, clipping and drawing. Cloning copies the trajectory.
///
/// Interruptions combine dp and percentage terms per corner. This can change
/// the last bits of float rounding. Custom sizes and extrapolations that cross
/// zero as bounds change retain a step to evaluate at the final size.
#[derive(Clone, Debug)]
pub struct AnimatedShape(RefCell<State>);

impl AnimatedShape {
    /// Starts settled at progress one.
    pub fn new(initial: Shape) -> Self {
        Self(RefCell::new(State {
            start: Endpoint::new(initial.clone()),
            target: Endpoint::new(initial.clone()),
            motion: ScalarMotion::Rest(1.0),
            reduced: false,
            cache: None,
            displayed: initial,
        }))
    }

    pub fn target(&self) -> Shape {
        self.0.borrow().target.shape.clone()
    }

    /// The last shape published by polling or reduced-motion synchronization.
    pub fn shape(&self) -> Shape {
        self.0.borrow().displayed.clone()
    }

    pub fn is_running(&self, now: Duration) -> bool {
        self.0.borrow().motion.running(now)
    }

    /// Samples an absolute animation timestamp without advancing the displayed frame.
    pub fn sample(&self, now: Duration) -> Result<Shape, MotionError> {
        let mut state = self.0.borrow_mut();
        if matches!(state.motion, ScalarMotion::Rest(_)) {
            return Ok(state.target.shape.clone());
        }
        let (progress, _) = state.motion.sample(now)?;
        if let Some((p, shape)) = &state.cache
            && *p == progress
        {
            return Ok(shape.clone());
        }
        let shape = state
            .start
            .blend(&state.target, progress, false)
            .map_err(|_| MotionError::UnrepresentableSample)?
            .shape;
        state.cache = Some((progress, shape.clone()));
        Ok(shape)
    }

    /// Reversing carries the current momentum. A third target starts from the
    /// current size-dependent shape with zero progress and velocity.
    /// Invalid dp or percentage targets leave the current trajectory intact.
    /// Custom corner sizes are checked when the shape is resolved.
    pub fn animate_to(
        &self,
        target: Shape,
        spec: impl Into<MotionSpec>,
        now: Duration,
    ) -> Result<bool, MotionError> {
        target
            .validate_corners()
            .map_err(|_| MotionError::InvalidValue)?;
        let mut state = self.0.borrow_mut();
        if target == state.target.shape {
            return Ok(false);
        }
        let (p, v) = state.motion.sample(now)?;
        let reverse = target == state.start.shape;
        let (from, velocity) = if reverse { (1.0 - p, -v) } else { (0.0, 0.0) };
        let motion = ScalarMotion::start(from, 1.0, velocity, spec.into(), now, state.reduced)?;
        if reverse {
            let State { start, target, .. } = &mut *state;
            std::mem::swap(start, target);
        } else {
            state.start = state
                .start
                .blend(&state.target, p, true)
                .map_err(|_| MotionError::UnrepresentableSample)?;
            state.target = Endpoint::new(target);
        }
        state.motion = motion;
        state.cache = None;
        if !motion.running(now) {
            state.settle();
        }
        Ok(true)
    }

    /// Enabling reduced motion lands immediately, including during a transition.
    pub fn set_reduced_motion(&self, reduced: bool) {
        let mut state = self.0.borrow_mut();
        state.reduced = reduced;
        if reduced {
            state.settle();
            state.displayed = state.target.shape.clone();
        }
    }

    /// Call on every view build after any Rune reduced-motion override.
    pub fn sync<S>(&self, cx: &Cx<S>) {
        self.set_reduced_motion(cx.is_reduced_motion());
    }

    pub fn animate_to_tx(
        &self,
        target: Shape,
        spec: impl Into<MotionSpec>,
        tx: &mut Tx,
    ) -> Result<bool, MotionError> {
        let now = timestamp(tx)?;
        let changed = self.animate_to(target, spec, now)?;
        if changed || self.is_running(now) {
            tx.wake_after(Duration::ZERO);
        }
        Ok(changed)
    }

    /// Returns whether the view needs rebuilding. Paused, unfinished motion
    /// keeps its wake because Rune exposes no clock-resume notification.
    pub fn poll(&self, tx: &mut Tx) -> Result<bool, MotionError> {
        let now = timestamp(tx)?;
        let shape = self.sample(now)?;
        let mut state = self.0.borrow_mut();
        let changed = shape != state.displayed;
        state.displayed = shape;
        if state.motion.running(now) {
            tx.wake_after(Duration::ZERO);
        } else if !matches!(state.motion, ScalarMotion::Rest(_)) {
            state.settle();
        }
        Ok(changed)
    }
}

fn timestamp(tx: &Tx) -> Result<Duration, MotionError> {
    Duration::try_from_secs_f64(tx.t()).map_err(|_| MotionError::InvalidTime)
}
