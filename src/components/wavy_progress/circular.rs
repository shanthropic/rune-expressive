// Copyright 2025 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Retained circular wavy indicator, from Material3 1.6.0-alpha03.
//!
//! Circular motion is clockwise in both layout directions. Geometry uses the
//! matching-vertex normalized circle/star morph, not a sinusoidal radial wave.
//! The adapter measures final-size polylines with Rune's cubic subdivision rule.
//! Rune provides `Path::length` and `Path::sample_at`, but each query walks the
//! flattened contour and neither extracts a segment or exposes its vertices.
//! Local indexed segmentation preserves every final-size cubic sample, validates
//! nonfinite geometry rather than skipping it, and avoids quadratic rescanning
//! when extracting a moving stroke. Rasterization is not Skia-identical.
//! Shapes are bounded to 256 waves and 1,048,576 flattened points; unsupported
//! configurations return an error rather than attempting unbounded allocation.
//! Stroke widths must be positive (Rune does not implement hairline strokes).
//! A layout-time geometry failure retains the previous drawing and is reported
//! by the next poll. Error retries back off from 16 ms to one second, so even
//! sub-half-point live resizes recover without a perpetual frame-rate poll loop.
//! Layout events also request a prompt retry. A collapsed layout paints nothing.

mod geometry;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use rune::{Color, Cx, El, LiveRev, Shape, Tx, el};

use super::{ProgressIndicatorError, WavyProgressStroke, default_wavy_amplitude};
use crate::motion::MaterialEasing;
use crate::theme::ThemeValues;
use geometry::{Contours, render, validate};

#[derive(Clone)]
struct Config {
    size: f32,
    colors: Option<(Color, Color)>,
    amplitude: Option<Rc<dyn Fn(f32) -> f32>>,
    wavelength: f32,
    wave_speed: Option<f32>,
    active: WavyProgressStroke,
    track: WavyProgressStroke,
    gap: f32,
}

#[derive(Clone, Copy)]
struct Resolved {
    size: f32,
    colors: (Color, Color),
    wavelength: f32,
    speed: f32,
    active: WavyProgressStroke,
    track: WavyProgressStroke,
    gap: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Frame {
    amplitude: f32,
    sweep: f32,
    rotation: f32,
    offset: f32,
    morph: bool,
}

impl Default for Frame {
    fn default() -> Self {
        Self {
            amplitude: 0.0,
            sweep: 0.0,
            rotation: 0.0,
            offset: 0.0,
            morph: false,
        }
    }
}

#[derive(Clone, Copy)]
enum Mode {
    Determinate,
    Indeterminate {
        elapsed: f64,
    },
    Handoff {
        sweep: f32,
        rotation: f32,
        elapsed: f64,
        duration: f64,
    },
}

#[derive(Clone, Copy)]
struct Amplitude {
    from: f32,
    target: f32,
    elapsed: f64,
}

#[derive(Clone, Copy)]
struct PaintRetry {
    due: Option<f64>,
    delay: Duration,
}

impl Default for PaintRetry {
    fn default() -> Self {
        Self {
            due: None,
            delay: Duration::from_millis(16),
        }
    }
}

impl Default for Amplitude {
    fn default() -> Self {
        Self {
            from: 0.0,
            target: 0.0,
            elapsed: 0.5,
        }
    }
}

#[derive(Default)]
struct State {
    animation: Animation,
    contours: Option<Contours>,
    pending: Option<Shape>,
}

impl State {
    fn draw_size(&self) -> [f32; 2] {
        self.contours.as_ref().map_or([0.0; 2], |c| c.size)
    }

    fn repaint(
        &mut self,
        animation: Animation,
        size: [f32; 2],
    ) -> Result<(), ProgressIndicatorError> {
        let Some(config) = animation.config else {
            return Ok(());
        };
        let contours = Contours::prepare(self.contours.as_ref(), config, size, animation.frame)?;
        let paint = render(config, animation.frame, &contours)?;
        // Commit the clocks, measurements and pending paint together only after
        // both final-size contours and the moving segments have been validated.
        self.animation = animation;
        self.contours = Some(contours);
        self.pending = Some(paint);
        Ok(())
    }

    fn paint(&mut self, size: [f32; 2], error: &Cell<Option<ProgressIndicatorError>>) -> Shape {
        if size.iter().all(|v| v.is_finite() && *v >= 0.0) && size.contains(&0.0) {
            error.set(None);
            return Shape::new();
        }
        let resize = if self.draw_size() != size {
            self.repaint(self.animation, size)
        } else {
            Ok(())
        };
        error.set(resize.err());
        if let Some(shape) = self.pending.take() {
            return shape;
        }
        // Rune owns the previous shape. A scale-only redraw or failed resize
        // can replay the last valid frame from the retained measurements.
        let (Some(config), Some(contours)) = (self.animation.config, &self.contours) else {
            return Shape::new();
        };
        render(config, self.animation.frame, contours).unwrap_or_else(|failure| {
            error.set(Some(failure));
            Shape::new()
        })
    }
}

#[derive(Clone, Copy)]
struct Animation {
    config: Option<Resolved>,
    reduced: bool,
    progress: f32,
    mode: Mode,
    amplitude: Amplitude,
    offset: f64,
    last_time: Option<f64>,
    amplitude_time: Option<f64>,
    mode_time: Option<f64>,
    wave_time: Option<f64>,
    frame: Frame,
}

impl Default for Animation {
    fn default() -> Self {
        Self {
            config: None,
            reduced: false,
            progress: 0.0,
            mode: Mode::Determinate,
            amplitude: Amplitude::default(),
            offset: 0.0,
            last_time: None,
            amplitude_time: None,
            mode_time: None,
            wave_time: None,
            frame: Frame::default(),
        }
    }
}

impl Animation {
    fn amplitude_running(&self) -> bool {
        !self.reduced && self.amplitude.elapsed < 0.5
    }

    fn mode_running(&self) -> bool {
        !self.reduced && !matches!(self.mode, Mode::Determinate)
    }

    fn wave_running(&self) -> bool {
        !self.reduced
            && self.config.is_some_and(|config| config.speed > 0.0)
            && (self.frame.amplitude > 0.0 || self.amplitude.target > 0.0)
    }

    fn running(&self) -> bool {
        self.amplitude_running() || self.mode_running() || self.wave_running()
    }

    fn pause(&mut self) {
        self.amplitude_time = None;
        self.mode_time = None;
        self.wave_time = None;
    }

    fn sync(&mut self, config: Resolved, progress: f32, amplitude: f32, reduced: bool) {
        let initial = self.config.is_none();
        let amplitude_running = self.amplitude_running();
        let mode_running = self.mode_running();
        let wave_running = self.wave_running();
        let indeterminate = !progress.is_finite();
        let mode_changed = indeterminate != matches!(self.mode, Mode::Indeterminate { .. });
        let wave_timing_changed = self.config.is_some_and(|previous| {
            previous.speed != config.speed
                || previous.wavelength != config.wavelength
                || previous.size != config.size
                || previous.active.width != config.active.width
        });
        if indeterminate && !matches!(self.mode, Mode::Indeterminate { .. }) {
            self.mode = Mode::Indeterminate { elapsed: 0.0 };
        } else if !indeterminate && matches!(self.mode, Mode::Indeterminate { .. }) {
            let rotation = self.frame.rotation.rem_euclid(360.0);
            let rotation = if rotation == 0.0 { 360.0 } else { rotation };
            let duration_ms = (300.0 + 300.0 * (360.0 - rotation) / 360.0).round();
            self.mode = Mode::Handoff {
                sweep: self.frame.sweep,
                rotation,
                elapsed: 0.0,
                duration: f64::from(duration_ms) / 1000.0,
            };
        }
        if (amplitude > 0.0 && amplitude < 1.0) || (!initial && self.amplitude.target != amplitude)
        {
            // Once needed, keep using the morph at its endpoints too: its
            // measured contour alignment must not jump back to polygon order.
            self.frame.morph = true;
        }
        if initial || reduced {
            self.amplitude = Amplitude {
                from: amplitude,
                target: amplitude,
                elapsed: 0.5,
            };
            self.frame.amplitude = amplitude;
        } else if self.amplitude.target != amplitude {
            self.amplitude = Amplitude {
                from: self.frame.amplitude,
                target: amplitude,
                elapsed: 0.0,
            };
        }
        self.config = Some(config);
        self.progress = if indeterminate {
            0.0
        } else {
            progress.clamp(0.0, 1.0)
        };
        self.reduced = reduced;
        if reduced && matches!(self.mode, Mode::Handoff { .. }) {
            self.mode = Mode::Determinate;
        }
        if config.speed <= 0.0 {
            self.offset = 0.0;
        }
        self.sample_frame();
        // Cx has no public animation clock. A newly started/restarted channel
        // rebases at its first Tx sample, excluding time when it was idle. An
        // active amplitude retarget keeps its clock: resetting it on every
        // caller progress update would freeze progress-dependent amplitudes.
        // Independent clocks also keep wave motion and handoffs advancing.
        if !amplitude_running || !self.amplitude_running() {
            self.amplitude_time = None;
        }
        if !mode_running || mode_changed || !self.mode_running() {
            self.mode_time = None;
        }
        if !wave_running || wave_timing_changed || !self.wave_running() {
            self.wave_time = None;
        }
    }

    fn sample_frame(&mut self) {
        let fraction = (self.amplitude.elapsed / 0.5).min(1.0) as f32;
        let easing = if self.amplitude.from < self.amplitude.target {
            MaterialEasing::Standard
        } else {
            MaterialEasing::EmphasizedAccelerate
        };
        self.frame.amplitude = lerp(
            self.amplitude.from,
            self.amplitude.target,
            easing.transform(fraction),
        );
        let (sweep, rotation) = match self.mode {
            Mode::Determinate => (self.progress, 0.0),
            Mode::Indeterminate { elapsed } => indeterminate_frame(elapsed),
            Mode::Handoff {
                sweep,
                rotation,
                elapsed,
                duration,
            } => {
                let fraction = MaterialEasing::EmphasizedDecelerate
                    .transform((elapsed / duration).min(1.0) as f32);
                (
                    lerp(sweep, self.progress, fraction),
                    lerp(rotation, 360.0, fraction).rem_euclid(360.0),
                )
            }
        };
        self.frame.sweep = sweep;
        self.frame.rotation = rotation;
        self.frame.offset = if self.frame.amplitude > 0.0 {
            self.offset as f32
        } else {
            0.0
        };
    }

    fn advance(&mut self, now: f64, count: usize) -> Result<(), ProgressIndicatorError> {
        let Some(config) = self.config else {
            return Ok(());
        };
        let elapsed = self.last_time.map_or(0.0, |last| now - last);
        if elapsed < 0.0 || !elapsed.is_finite() {
            return Err(ProgressIndicatorError::InvalidTime);
        }
        self.last_time = Some(now);
        if self.reduced {
            return Ok(());
        }
        let amplitude_running = self.amplitude_running();
        let mode_running = self.mode_running();
        let wave_running = self.wave_running();
        let amplitude_elapsed = channel_elapsed(&mut self.amplitude_time, now, amplitude_running);
        let mode_elapsed = channel_elapsed(&mut self.mode_time, now, mode_running);
        let wave_elapsed = channel_elapsed(&mut self.wave_time, now, wave_running);
        self.amplitude.elapsed = (self.amplitude.elapsed + amplitude_elapsed).min(0.5);
        self.mode = match self.mode {
            Mode::Indeterminate { elapsed: cycle } => Mode::Indeterminate {
                elapsed: (cycle + mode_elapsed % 6.0) % 6.0,
            },
            Mode::Handoff {
                sweep,
                rotation,
                elapsed: handoff,
                duration,
            } => {
                let handoff = handoff + mode_elapsed;
                if handoff >= duration {
                    Mode::Determinate
                } else {
                    Mode::Handoff {
                        sweep,
                        rotation,
                        elapsed: handoff,
                        duration,
                    }
                }
            }
            Mode::Determinate => Mode::Determinate,
        };
        if config.speed > 0.0 && (self.frame.amplitude > 0.0 || self.amplitude.target > 0.0) {
            // fastRoundToInt is applied after multiplication by the vertex count.
            let millis = (config.wavelength / config.speed * 1000.0 * count as f32)
                .round()
                .clamp(50.0, i32::MAX as f32);
            let period = f64::from(millis) / 1000.0;
            self.offset = (self.offset + (wave_elapsed % period) / period) % 1.0;
        }
        self.sample_frame();
        Ok(())
    }
}

/// Retained determinate/indeterminate circular wavy progress indicator.
///
/// Keep one controller per mounted visual and call [`Self::poll`] from the app
/// poll hook. Clones share animation state. Finite progress is clamped to `0..=1`;
/// any non-finite progress selects indeterminate operation. No progress tween is
/// imposed on caller updates; the indeterminate handoff and amplitude animate.
#[derive(Clone)]
pub struct CircularWavyProgressIndicator {
    config: Config,
    state: Rc<RefCell<State>>,
    revision: LiveRev,
    paint_error: Rc<Cell<Option<ProgressIndicatorError>>>,
    paint_retry: Rc<Cell<PaintRetry>>,
}

impl Default for CircularWavyProgressIndicator {
    fn default() -> Self {
        Self::new()
    }
}

impl CircularWavyProgressIndicator {
    /// Creates a 48 dp indicator with 4 dp round strokes, 4 dp gaps and a 15 dp
    /// preferred wavelength. Wave speed defaults to one wavelength per second.
    pub fn new() -> Self {
        Self {
            config: Config {
                size: 48.0,
                colors: None,
                amplitude: None,
                wavelength: 15.0,
                wave_speed: None,
                active: WavyProgressStroke::default(),
                track: WavyProgressStroke::default(),
                gap: 4.0,
            },
            state: Rc::new(RefCell::new(State::default())),
            revision: LiveRev::new(),
            paint_error: Rc::new(Cell::new(None)),
            paint_retry: Rc::new(Cell::new(PaintRetry::default())),
        }
    }

    /// Container diameter in logical dp. Invalid geometry is reported by `view`.
    pub fn size(mut self, size: f32) -> Self {
        self.config.size = size;
        self
    }

    /// Active and track colors (otherwise primary and secondary-container).
    pub fn colors(mut self, active: Color, track: Color) -> Self {
        self.config.colors = Some((active, track));
        self
    }

    /// Overrides the amplitude target. NaN resolves to one; other values clamp
    /// to `0..=1`. The target changes with the standard 500 ms amplitude motion.
    pub fn amplitude(self, amplitude: f32) -> Self {
        self.amplitude_fn(move |_| amplitude)
    }

    /// Progress-dependent amplitude target. Receives clamped progress, or NaN
    /// in indeterminate mode; omitted uses [`default_wavy_amplitude`].
    pub fn amplitude_fn(mut self, amplitude: impl Fn(f32) -> f32 + 'static) -> Self {
        self.config.amplitude = Some(Rc::new(amplitude));
        self
    }

    /// Supplies a progress-dependent target, as in the linear indicator.
    pub fn amplitude_function(self, amplitude: impl Fn(f32) -> f32 + 'static) -> Self {
        self.amplitude_fn(amplitude)
    }

    /// Preferred wavelength in logical dp; must be finite and positive.
    /// The circle fits an integer number of waves, with at least five waves.
    pub fn wavelength(mut self, wavelength: f32) -> Self {
        self.config.wavelength = wavelength;
        self
    }

    /// Wave motion in dp/second. Nonpositive finite values disable wave motion.
    /// This does not disable indeterminate sweep and rotation.
    pub fn wave_speed(mut self, speed: f32) -> Self {
        self.config.wave_speed = Some(speed);
        self
    }

    /// Active and track stroke widths and caps. Widths must be finite and positive.
    pub fn strokes(mut self, active: WavyProgressStroke, track: WavyProgressStroke) -> Self {
        self.config.active = active;
        self.config.track = track;
        self
    }

    /// Nonnegative gap, taken from the track rather than the active indicator.
    pub fn gap_size(mut self, gap: f32) -> Self {
        self.config.gap = gap;
        self
    }

    /// Builds a noninteractive progressbar with a live paint-only animation.
    /// Reduced motion freezes infinite cycles, completes handoffs and snaps amplitude.
    pub fn view<S: 'static>(
        &self,
        cx: &Cx<S>,
        progress: f32,
    ) -> Result<El, ProgressIndicatorError> {
        let theme = ThemeValues::current(cx);
        let config = Resolved {
            size: self.config.size,
            colors: self.config.colors.unwrap_or((
                theme.color_scheme.primary,
                theme.color_scheme.secondary_container,
            )),
            wavelength: self.config.wavelength,
            speed: self.config.wave_speed.unwrap_or(self.config.wavelength),
            active: self.config.active,
            track: self.config.track,
            gap: self.config.gap,
        };
        validate(config, [config.size; 2])?;
        let value = if progress.is_finite() {
            progress.clamp(0.0, 1.0)
        } else {
            f32::NAN
        };
        let amplitude = self
            .config
            .amplitude
            .as_ref()
            .map_or_else(|| default_wavy_amplitude(value), |f| f(value));
        let amplitude = if amplitude.is_nan() {
            1.0
        } else {
            amplitude.clamp(0.0, 1.0)
        };
        let mut retained = self.state.borrow_mut();
        let mut candidate = retained.animation;
        let resized = candidate
            .config
            .is_none_or(|previous| previous.size != config.size);
        candidate.sync(config, value, amplitude, cx.is_reduced_motion());
        let size = if resized {
            [config.size; 2]
        } else {
            retained.draw_size()
        };
        retained.repaint(candidate, size)?;
        let running = candidate.running();
        drop(retained);
        self.paint_error.set(None);
        self.paint_retry.set(PaintRetry::default());
        self.revision.bump();

        let state = self.state.clone();
        let error = self.paint_error.clone();
        let layout_state = self.state.clone();
        let layout_error = self.paint_error.clone();
        let visual = el().shape_with_live(&self.revision, move |size, _, _| {
            state.borrow_mut().paint(size, &error)
        });
        let root = super::progress_bar([config.size; 2], value, visual, running);
        Ok(root.on_layout_any(move |_, tx| {
            tx.live_only();
            if tx.window_visible()
                && layout_error.get().is_some()
                && layout_state.borrow().animation.running()
            {
                // Poll on the following frame, after this frame's paint
                // has had a chance to clear the layout-time error.
                tx.wake_after(Duration::ZERO);
            }
        }))
    }

    /// Advances on Rune's scaled clock. Always returns false: LiveRev repaints
    /// the visual without rebuilding the view. Failed samples preserve all state.
    pub fn poll(&self, tx: &mut Tx) -> Result<bool, ProgressIndicatorError> {
        if !tx.window_visible() {
            self.state.borrow_mut().animation.pause();
            return Ok(false);
        }
        let now = tx.t();
        Duration::try_from_secs_f64(now).map_err(|_| ProgressIndicatorError::InvalidTime)?;
        if let Some(error) = self.paint_error.get() {
            if self.state.borrow().animation.running() {
                let mut retry = self.paint_retry.get();
                let clock = tx.clock();
                // Keep just one pending retry. Unrelated animation polls must
                // not accumulate staggered timers that perpetuate fast polls
                // after that other animation has stopped.
                if retry.due.is_none_or(|due| clock >= due) {
                    tx.wake_after(retry.delay);
                    retry.due = Some(clock + retry.delay.as_secs_f64());
                    retry.delay = (retry.delay * 2).min(Duration::from_secs(1));
                    self.paint_retry.set(retry);
                }
            }
            return Err(error);
        }
        let mut retained = self.state.borrow_mut();
        let Some(contours) = &retained.contours else {
            return Ok(false);
        };
        let mut candidate = retained.animation;
        let size = contours.size;
        candidate.advance(now, contours.count())?;
        let changed = candidate.frame != retained.animation.frame;
        if changed {
            retained.repaint(candidate, size)?;
        } else {
            retained.animation = candidate;
        }
        let running = candidate.running();
        drop(retained);
        // Failed animation samples leave the retry schedule untouched too.
        self.paint_retry.set(PaintRetry::default());
        if changed {
            self.revision.bump();
        }
        if running {
            tx.wake_after(Duration::ZERO);
        }
        Ok(false)
    }

    /// Stops polling work and forgets retained geometry and transitions. Reuse
    /// snaps the first amplitude target and starts a fresh indeterminate cycle.
    pub fn clear(&self) {
        *self.state.borrow_mut() = State::default();
        self.paint_error.set(None);
        self.paint_retry.set(PaintRetry::default());
        self.revision.bump();
    }
}

fn indeterminate_frame(elapsed: f64) -> (f32, f32) {
    // AndroidX rounds before its integer-millisecond keyframe lookup.
    let millis = (elapsed * 1000.0).round() as f32;
    let sweep = if millis <= 3000.0 {
        lerp(0.10, 0.87, millis / 3000.0)
    } else {
        lerp(
            0.87,
            0.10,
            MaterialEasing::Standard.transform((millis - 3000.0) / 3000.0),
        )
    };
    // A keyframe's easing applies to the interval AFTER that keyframe. The
    // emphasized-decelerate annotation at 300 ms therefore eases the 90->90
    // hold, not the preceding 0->90 ramp. All moving intervals here are linear.
    let additional = if millis < 300.0 {
        90.0 * millis / 300.0
    } else if millis < 1500.0 {
        90.0
    } else if millis < 1800.0 {
        90.0 + 90.0 * (millis - 1500.0) / 300.0
    } else if millis < 3000.0 {
        180.0
    } else if millis < 3300.0 {
        180.0 + 90.0 * (millis - 3000.0) / 300.0
    } else if millis < 4500.0 {
        270.0
    } else if millis < 4800.0 {
        270.0 + 90.0 * (millis - 4500.0) / 300.0
    } else {
        360.0
    };
    (sweep, 90.0 + 1080.0 * (elapsed as f32 / 6.0) + additional)
}

fn lerp(from: f32, to: f32, fraction: f32) -> f32 {
    (1.0 - fraction) * from + fraction * to
}

fn channel_elapsed(clock: &mut Option<f64>, now: f64, running: bool) -> f64 {
    if running {
        clock.replace(now).map_or(0.0, |last| now - last)
    } else {
        *clock = None;
        0.0
    }
}
