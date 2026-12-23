// Copyright 2024-2025 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Retained linear wavy progress, Material3 1.6.0-alpha03, tokens 41.1.19.
//! Quadratic waves are flattened locally before arc-length extraction; this is
//! not Skia pixel parity. Paint-time invalid layout retains the last valid paint.
//! Stroke widths must be finite and positive: Rune omits zero-width strokes
//! instead of painting device-pixel hairlines. Zero wavelengths remain supported.

mod geometry;
mod motion;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use rune::{Color, Cx, El, LiveRev, Spring, Tx, el};

use super::{ProgressIndicatorError, WavyProgressStroke, default_wavy_amplitude};
use crate::components::button::button_direction;
use crate::motion::MaterialValue;
use crate::shape::LayoutDirection;
use crate::theme::ThemeValues;
use geometry::DrawingCache;
use motion::Animation;

const MAX_DIMENSION: f32 = 1_000_000.0;

#[derive(Clone, Copy)]
struct Config {
    size: [f32; 2],
    colors: Option<(Color, Color)>,
    active: WavyProgressStroke,
    track: WavyProgressStroke,
    gap: f32,
    stop: f32,
    wavelength: f32,
    speed: Option<f32>,
    indeterminate_wavelength: f32,
    indeterminate_speed: Option<f32>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            size: [240.0, 10.0],
            colors: None,
            active: WavyProgressStroke::default(),
            track: WavyProgressStroke::default(),
            gap: 4.0,
            stop: 4.0,
            wavelength: 40.0,
            speed: None,
            indeterminate_wavelength: 20.0,
            indeterminate_speed: None,
        }
    }
}

impl Config {
    fn validate(self) -> Result<(), ProgressIndicatorError> {
        let nonnegative = [
            self.gap,
            self.stop,
            self.wavelength,
            self.indeterminate_wavelength,
        ];
        if !self
            .size
            .into_iter()
            .all(|v| v.is_finite() && v > 0.0 && v <= MAX_DIMENSION)
            || ![self.active.width, self.track.width]
                .into_iter()
                .all(|v| v.is_finite() && v > 0.0 && v <= MAX_DIMENSION)
            || !nonnegative
                .into_iter()
                .all(|v| v.is_finite() && (0.0..=MAX_DIMENSION).contains(&v))
            || ![
                self.speed.unwrap_or(self.wavelength),
                self.indeterminate_speed
                    .unwrap_or(self.indeterminate_wavelength),
            ]
            .into_iter()
            .all(|v| v.is_finite() && v.abs() <= MAX_DIMENSION)
            || self.colors.is_some_and(|(a, b)| {
                !a.to_vector()
                    .into_iter()
                    .chain(b.to_vector())
                    .all(f32::is_finite)
            })
        {
            return Err(ProgressIndicatorError::InvalidGeometry);
        }
        geometry::validate_budget(self.size, self.wavelength, self.active.width)?;
        geometry::validate_budget(self.size, self.indeterminate_wavelength, self.active.width)
    }

    fn wave(self, indeterminate: bool) -> (f32, f32) {
        if indeterminate {
            (
                self.indeterminate_wavelength,
                self.indeterminate_speed
                    .unwrap_or(self.indeterminate_wavelength),
            )
        } else {
            (self.wavelength, self.speed.unwrap_or(self.wavelength))
        }
    }
}

struct State {
    animation: Cell<Option<Animation>>,
    config: Cell<Config>,
    reduced: Cell<bool>,
    clocks: Cell<Clocks>,
    rev: LiveRev,
    drawing: RefCell<DrawingCache>,
}

#[derive(Clone, Copy, Default)]
struct Clocks {
    // A fresh channel skips its first poll without discarding elapsed time for
    // the other channels. Repeated retargets keep an already-running clock.
    amplitude: Option<f64>,
    mode: Option<f64>,
    phase: Option<f64>,
}

impl Clocks {
    fn elapsed(previous: Option<f64>, now: f64) -> f64 {
        previous.map_or(0.0, |previous| (now - previous).max(0.0))
    }
}

/// A retained linear wavy indicator. Clones share animation and paint state.
/// Retain one per visual, call [`Self::poll`] from the application poll hook,
/// and [`Self::clear`] on removal. Progress changes themselves are immediate;
/// amplitude and indeterminate-to-determinate handoff follow Material motion.
#[derive(Clone)]
pub struct LinearWavyProgressIndicator {
    config: Config,
    amplitude: Option<f32>,
    amplitude_function: Option<Rc<dyn Fn(f32) -> f32>>,
    state: Rc<State>,
}

impl Default for LinearWavyProgressIndicator {
    fn default() -> Self {
        Self::new()
    }
}

impl LinearWavyProgressIndicator {
    /// Creates a 240 by 10 dp indicator with 4 dp round strokes.
    pub fn new() -> Self {
        Self {
            config: Config::default(),
            amplitude: None,
            amplitude_function: None,
            state: Rc::new(State {
                animation: Cell::new(None),
                config: Cell::new(Config::default()),
                reduced: Cell::new(false),
                clocks: Cell::new(Clocks::default()),
                rev: LiveRev::new(),
                drawing: RefCell::new(DrawingCache::default()),
            }),
        }
    }

    /// Container size in logical dp. Invalid configurations fail at `view`.
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.config.size = [width, height];
        self
    }

    /// Overrides the theme's primary and secondary-container colors.
    pub fn colors(mut self, active: Color, track: Color) -> Self {
        self.config.colors = Some((active, track));
        self
    }

    /// Constant amplitude, clamped to 0..=1. NaN means full amplitude.
    pub fn amplitude(mut self, amplitude: f32) -> Self {
        self.amplitude = Some(amplitude);
        self.amplitude_function = None;
        self
    }

    /// Supplies the modern API's progress-dependent amplitude. It receives NaN
    /// while indeterminate; a NaN result means full amplitude.
    pub fn amplitude_function(mut self, amplitude: impl Fn(f32) -> f32 + 'static) -> Self {
        self.amplitude_function = Some(Rc::new(amplitude));
        self.amplitude = None;
        self
    }

    /// Alias for [`Self::amplitude_function`].
    pub fn amplitude_fn(self, amplitude: impl Fn(f32) -> f32 + 'static) -> Self {
        self.amplitude_function(amplitude)
    }

    /// Determinate wavelength in dp (40 by default); zero draws a flat path.
    pub fn wavelength(mut self, wavelength: f32) -> Self {
        self.config.wavelength = wavelength;
        self
    }

    /// Determinate wave speed in dp/second; nonpositive values freeze phase at zero.
    pub fn wave_speed(mut self, speed: f32) -> Self {
        self.config.speed = Some(speed);
        self
    }

    /// Indeterminate wavelength in dp (20 by default).
    pub fn indeterminate_wavelength(mut self, wavelength: f32) -> Self {
        self.config.indeterminate_wavelength = wavelength;
        self
    }

    /// Indeterminate wave speed in dp/second; defaults to one wavelength/second.
    pub fn indeterminate_wave_speed(mut self, speed: f32) -> Self {
        self.config.indeterminate_speed = Some(speed);
        self
    }

    /// Independent active and track widths and caps. Both widths must be finite
    /// and positive; zero-width hairlines are not supported by Rune.
    pub fn strokes(mut self, active: WavyProgressStroke, track: WavyProgressStroke) -> Self {
        self.config.active = active;
        self.config.track = track;
        self
    }

    /// Gap between the active indicator and track, in dp.
    pub fn gap_size(mut self, gap: f32) -> Self {
        self.config.gap = gap;
        self
    }

    /// Maximum trailing stop size, in dp. Zero omits the stop.
    pub fn stop_size(mut self, stop: f32) -> Self {
        self.config.stop = stop;
        self
    }

    fn target_amplitude(&self, progress: f32) -> f32 {
        let value = self.amplitude_function.as_ref().map_or_else(
            || {
                self.amplitude
                    .unwrap_or_else(|| default_wavy_amplitude(progress))
            },
            |function| function(progress),
        );
        if value.is_nan() {
            1.0
        } else {
            value.clamp(0.0, 1.0)
        }
    }

    /// Builds the visual and its progress semantics. Non-finite progress selects
    /// indeterminate operation; finite values are clamped to 0..=1.
    pub fn view<S: 'static>(
        &self,
        cx: &Cx<S>,
        progress: f32,
    ) -> Result<El, ProgressIndicatorError> {
        let theme = ThemeValues::current(cx);
        let mut config = self.config;
        config.colors = Some(config.colors.unwrap_or((
            theme.color_scheme.primary,
            theme.color_scheme.secondary_container,
        )));
        config.validate()?;
        let progress = if progress.is_finite() {
            progress.clamp(0.0, 1.0)
        } else {
            f32::NAN
        };
        let reduced = cx.is_reduced_motion();
        let amplitude = self.target_amplitude(progress);
        let previous = self.state.animation.get();
        let mut animation = previous.unwrap_or_else(|| Animation::new(progress, amplitude));
        // Exit still paints indeterminate progress even after receiving a finite
        // request. Resolve its callback separately from the future entry target.
        let indeterminate_amplitude =
            if progress.is_finite() && !reduced && animation.indeterminate() {
                self.target_amplitude(f32::NAN)
            } else {
                amplitude
            };
        animation.request(progress, amplitude, indeterminate_amplitude, reduced);
        let (wavelength, speed) = config.wave(animation.indeterminate());
        if wavelength == 0.0 || speed <= 0.0 {
            animation.phase = 0.0;
        }
        animation.validate()?;
        let mut clocks = self.state.clocks.get();
        if let Some(previous) = previous.filter(|_| reduced == self.state.reduced.get()) {
            if !previous.amplitude_running() && animation.amplitude_running() {
                clocks.amplitude = None;
            }
            if std::mem::discriminant(&previous.mode) != std::mem::discriminant(&animation.mode) {
                clocks.mode = None;
            }
            let previous_config = self.state.config.get();
            if (!previous.phase_running(previous_config)
                && (animation.phase_running(config) || animation.amplitude_running()))
                || previous.indeterminate() != animation.indeterminate()
                || previous_config.wave(previous.indeterminate())
                    != config.wave(animation.indeterminate())
            {
                clocks.phase = None;
            }
        } else {
            clocks = Clocks::default();
        }
        self.state.clocks.set(clocks);
        self.state.animation.set(Some(animation));
        self.state.config.set(config);
        self.state.reduced.set(reduced);
        self.state.rev.bump();

        let state = self.state.clone();
        let rtl = button_direction(cx) == LayoutDirection::Rtl;
        let mut visual = el()
            .size(config.size[0], config.size[1])
            .motion(Spring::NONE)
            .clip_rounded(0.0)
            .role("progressbar")
            .range_value(f64::from(progress), 0.0, 1.0)
            .shape_with_live(&self.state.rev, move |size, _scale, shape| {
                let Some(animation) = state.animation.get() else {
                    let mut shape = shape;
                    shape.clear();
                    return shape;
                };
                state
                    .drawing
                    .borrow_mut()
                    .draw(size, config, animation, rtl, shape)
            });
        if animation.running(config, reduced) {
            visual = visual.child(wake_after_build());
        }
        Ok(visual)
    }

    /// Advances the scaled animation clock and invalidates only live painting.
    /// Always returns false: no layout or view rebuild is needed.
    pub fn poll(&self, tx: &mut Tx) -> Result<bool, ProgressIndicatorError> {
        let now = tx.t();
        Duration::try_from_secs_f64(now).map_err(|_| ProgressIndicatorError::InvalidTime)?;
        let Some(mut animation) = self.state.animation.get() else {
            return Ok(false);
        };
        let previous = animation;
        let clocks = self.state.clocks.get();
        let config = self.state.config.get();
        let reduced = self.state.reduced.get();
        animation.advance(
            Clocks::elapsed(clocks.mode, now),
            Clocks::elapsed(clocks.amplitude, now),
            Clocks::elapsed(clocks.phase, now),
            config,
            reduced,
        );
        animation.validate()?;
        self.state.animation.set(Some(animation));
        self.state.clocks.set(Clocks {
            amplitude: Some(now),
            mode: Some(now),
            phase: Some(now),
        });
        if previous.phase != animation.phase
            || previous.amplitude != animation.amplitude
            || previous.handoff != animation.handoff
            || previous.fractions() != animation.fractions()
        {
            self.state.rev.bump();
        }
        if animation.running(config, reduced) {
            tx.wake_after(Duration::ZERO);
        }
        Ok(false)
    }

    /// Stops animation and resets the retained controller for a new visual.
    pub fn clear(&self) {
        self.state.animation.set(None);
        self.state.clocks.set(Clocks::default());
        *self.state.drawing.borrow_mut() = DrawingCache::default();
        self.state.rev.bump();
    }
}

fn wake_after_build() -> El {
    let generation = rune::commit_generation();
    el().key(format!("material-linear-wavy-wake-{generation}"))
        .absolute(0.0, 0.0)
        .size(0.0, 0.0)
        .transition(rune::Transition::none())
        .inert()
        .a11y_hidden()
        .on_mount_handler(rune::TxHandler::any(|tx| {
            tx.live_only();
            tx.request_poll();
        }))
}
