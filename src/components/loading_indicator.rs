// Copyright 2024 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Retained loading indicators from AndroidX Material3 1.6.0-alpha03,
//! `LoadingIndicator.kt`, token version 41.1.19.
//!
//! Retain one indicator per visual, call `view` on each build and `poll` from
//! the application's poll hook, then `clear` on removal. Finite progress is
//! determinate; every nonfinite value selects indeterminate loading. Geometry
//! is refreshed through Rune's live shape revision without view rebuilds.
//! Morph springs start on observed poll frames, including after a delayed frame;
//! elapsed time never replays unstarted morphs. The first poll supplies the time
//! origin because `Cx` has no public clock. All timing uses Rune's scaled `Tx::t`;
//! unlike Compose's coroutine delay, time scaling also scales the 650 ms cadence.
//!
//! Rune flattens cubics at their final drawing size, not in normalized space.
//! Its rasterization and native rounded clipping are not Skia pixel parity.
//! Container shapes must support native child clipping: cut/custom paths and
//! oversized rounded corners return a typed error rather than drawing an
//! unclipped approximation. This includes overrides of the theme's Full slot.
//! Set dimensions with the controller's `size` builder, not by resizing the
//! returned element: its inner square and percentage-based clip are resolved
//! together at build time. Wrap the element to reserve additional layout space.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use rune::{Color, Cx, El, LiveRev, Path, Shape as RuneShape, Spring, Tx, el};

use crate::color::ColorScheme;
use crate::material_shapes::{Cubic, MaterialShapes, Morph, RoundedPolygon};
use crate::motion::{MaterialValue, SpringAnimation, SpringSpec};
use crate::shape::{Shape, ShapeConversionError, ShapeRole};
use crate::theme::ThemeValues;

#[cfg(test)]
mod tests;

const MORPH_INTERVAL: Duration = Duration::from_millis(650);
const GLOBAL_ROTATION_NANOS: u128 = 4_666_000_000;

/// Invalid loading-indicator configuration, geometry, or animation clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadingIndicatorError {
    /// The requested square side must be finite and strictly positive.
    InvalidSize,
    /// All linear color lanes must be finite.
    InvalidColor,
    /// A morph sequence requires at least two polygons.
    TooFewPolygons,
    /// Polygon bounds, normalization, or morph matching cannot be represented.
    Shape(ShapeConversionError),
    /// Rune's scaled animation clock is invalid or moved backwards.
    InvalidTime,
    /// The reference spring produced an invalid value or velocity.
    InvalidAnimation,
}

impl std::fmt::Display for LoadingIndicatorError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidSize => f.write_str("loading indicator size must be finite and positive"),
            Self::InvalidColor => f.write_str("loading indicator colors must be finite"),
            Self::TooFewPolygons => f.write_str("loading indicators require at least two polygons"),
            Self::Shape(error) => write!(f, "loading indicator: {error}"),
            Self::InvalidTime => f.write_str("invalid loading indicator animation clock"),
            Self::InvalidAnimation => f.write_str("invalid loading indicator spring sample"),
        }
    }
}

impl std::error::Error for LoadingIndicatorError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Shape(error) => Some(error),
            _ => None,
        }
    }
}

impl From<ShapeConversionError> for LoadingIndicatorError {
    fn from(error: ShapeConversionError) -> Self {
        Self::Shape(error)
    }
}

/// Token defaults and the two official polygon sequences.
pub struct LoadingIndicatorDefaults;

impl LoadingIndicatorDefaults {
    pub const CONTAINER_WIDTH_DP: f32 = 48.0;
    pub const CONTAINER_HEIGHT_DP: f32 = 48.0;
    pub const INDICATOR_SIZE_DP: f32 = 38.0;

    pub fn indicator_color(scheme: &ColorScheme) -> Color {
        scheme.primary
    }

    pub fn contained_indicator_color(scheme: &ColorScheme) -> Color {
        scheme.on_primary_container
    }

    pub fn contained_container_color(scheme: &ColorScheme) -> Color {
        scheme.primary_container
    }

    /// The circle is rotated 18 degrees before normalization and matching.
    pub fn determinate_indicator_polygons() -> Vec<RoundedPolygon> {
        let (sin, cos) = 18.0_f32.to_radians().sin_cos();
        vec![
            MaterialShapes::Circle
                .polygon()
                .transformed(|[x, y]| [x * cos - y * sin, x * sin + y * cos]),
            MaterialShapes::SoftBurst.polygon().clone(),
        ]
    }

    pub fn indeterminate_indicator_polygons() -> Vec<RoundedPolygon> {
        [
            MaterialShapes::SoftBurst,
            MaterialShapes::Cookie9Sided,
            MaterialShapes::Pentagon,
            MaterialShapes::Pill,
            MaterialShapes::Sunny,
            MaterialShapes::Cookie4Sided,
            MaterialShapes::Oval,
        ]
        .map(|shape| shape.polygon().clone())
        .to_vec()
    }
}

#[derive(Clone)]
struct Config {
    size: f32,
    color: Option<Color>,
    container_color: Option<Color>,
    container_shape: Option<Shape>,
    polygons: Option<Rc<Vec<RoundedPolygon>>>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            size: LoadingIndicatorDefaults::CONTAINER_WIDTH_DP,
            color: None,
            container_color: None,
            container_shape: None,
            polygons: None,
        }
    }
}

struct Sequence {
    morphs: Vec<Morph>,
    scale: f32,
    spring: SpringAnimation,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Sample {
    index: usize,
    progress: f32,
    rotation: f32,
}

impl Sample {
    const INITIAL: Self = Self {
        index: 0,
        progress: 0.0,
        rotation: 90.0,
    };

    fn determinate(progress: f32, count: usize) -> Self {
        let p = progress.clamp(0.0, 1.0);
        Self {
            index: ((p * count as f32) as usize).min(count - 1),
            progress: if p == 1.0 {
                1.0
            } else {
                (p * count as f32).fract()
            },
            rotation: -p * 180.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MorphPhase {
    Waiting {
        requested: Duration,
    },
    Running {
        started: Duration,
        next_request: Duration,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MorphAnimation {
    phase: MorphPhase,
    index: usize,
    quarter: u8,
}

impl MorphAnimation {
    const INITIAL: Self = Self {
        phase: MorphPhase::Waiting {
            requested: Duration::ZERO,
        },
        index: 0,
        quarter: 1,
    };

    fn advance(
        mut self,
        sequence: &Sequence,
        elapsed: Duration,
    ) -> Result<(Self, Sample), LoadingIndicatorError> {
        let progress = match self.phase {
            MorphPhase::Waiting { requested } => {
                if elapsed >= requested {
                    self.phase = MorphPhase::Running {
                        started: elapsed,
                        next_request: requested
                            .checked_add(MORPH_INTERVAL)
                            .ok_or(LoadingIndicatorError::InvalidTime)?,
                    };
                }
                0.0
            }
            MorphPhase::Running {
                started,
                next_request,
            } => {
                let play_time = elapsed
                    .checked_sub(started)
                    .ok_or(LoadingIndicatorError::InvalidTime)?;
                if play_time >= sequence.spring.duration() {
                    self.index = (self.index + 1) % sequence.morphs.len();
                    self.quarter = (self.quarter + 1) % 4;
                    // LoadingIndicator's concurrent delay gates the request,
                    // but animateTo starts at its first actual frame. Never
                    // synthesize unobserved morphs after a dropped frame. When
                    // completion itself was late, deferred.await gates launch.
                    self.phase = MorphPhase::Waiting {
                        requested: next_request.max(elapsed),
                    };
                    0.0
                } else {
                    let sample = sequence.spring.raw_sample(play_time);
                    if !sample.value.is_finite() || !sample.velocity.is_finite() {
                        return Err(LoadingIndicatorError::InvalidAnimation);
                    }
                    // The pinned implementation passes raw overshoot to Morph
                    // despite its stale comment about coercing progress.
                    sample.value
                }
            }
        };
        let global = (elapsed.as_nanos() % GLOBAL_ROTATION_NANOS) as f32
            / GLOBAL_ROTATION_NANOS as f32
            * 360.0;
        let sample = Sample {
            index: self.index,
            progress,
            rotation: progress * 90.0 + f32::from(self.quarter) * 90.0 + global,
        };
        Ok((self, sample))
    }
}

struct CachedPath {
    size: [f32; 2],
    path: Path,
}

struct Active {
    source: Option<Rc<Vec<RoundedPolygon>>>,
    sequence: Rc<Sequence>,
    indeterminate: bool,
    reduced: bool,
    elapsed: Duration,
    last_poll: Option<Duration>,
    animation: MorphAnimation,
    sample: Sample,
    cubics: Vec<Cubic>,
    cached: RefCell<CachedPath>,
}

#[derive(Default)]
struct State {
    active: RefCell<Option<Active>>,
    revision: LiveRev,
    paint_error: Cell<Option<LoadingIndicatorError>>,
}

/// Uncontained loading indicator. Clones share retained animation state.
#[derive(Clone, Default)]
pub struct LoadingIndicator {
    config: Config,
    state: Rc<State>,
}

impl LoadingIndicator {
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the square container side in logical dp. Validated by `view`.
    pub fn size(mut self, size: f32) -> Self {
        self.config.size = size;
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.config.color = Some(color);
        self
    }

    /// Overrides both modes' sequence. At least two measurable polygons are
    /// required; invalid or collapsed geometry is reported by `view`.
    pub fn polygons(mut self, polygons: Vec<RoundedPolygon>) -> Self {
        self.config.polygons = Some(Rc::new(polygons));
        self
    }

    /// Finite values clamp to `0..=1`; NaN and infinities animate indefinitely.
    pub fn view<S: 'static>(&self, cx: &Cx<S>, progress: f32) -> Result<El, LoadingIndicatorError> {
        view(&self.config, &self.state, cx, progress, false)
    }

    /// Advances live geometry on `Tx::t`. Returns false because no view rebuild
    /// is needed. Reduced motion freezes the cycle and requests no more wakes.
    pub fn poll(&self, tx: &mut Tx) -> Result<bool, LoadingIndicatorError> {
        poll(&self.state, tx)
    }

    /// Stops the cycle and resets it for the next mount.
    pub fn clear(&self) {
        clear(&self.state);
    }
}

/// Loading indicator in a themed Full-shape, primary-container background.
/// Clones share retained animation state.
#[derive(Clone, Default)]
pub struct ContainedLoadingIndicator {
    config: Config,
    state: Rc<State>,
}

impl ContainedLoadingIndicator {
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the square container side in logical dp. Validated by `view`.
    pub fn size(mut self, size: f32) -> Self {
        self.config.size = size;
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.config.color = Some(color);
        self
    }

    pub fn container_color(mut self, color: Color) -> Self {
        self.config.container_color = Some(color);
        self
    }

    /// Overrides the container's shape. Rune cannot clip arbitrary child paths;
    /// unsupported clipping is reported by `view`, never silently substituted.
    pub fn container_shape(mut self, shape: Shape) -> Self {
        self.config.container_shape = Some(shape);
        self
    }

    /// Overrides both modes' sequence with at least two measurable polygons.
    pub fn polygons(mut self, polygons: Vec<RoundedPolygon>) -> Self {
        self.config.polygons = Some(Rc::new(polygons));
        self
    }

    /// Finite values clamp to `0..=1`; NaN and infinities animate indefinitely.
    pub fn view<S: 'static>(&self, cx: &Cx<S>, progress: f32) -> Result<El, LoadingIndicatorError> {
        view(&self.config, &self.state, cx, progress, true)
    }

    /// Updates live geometry only (always returns false). Call from the app poll
    /// hook; reduced motion stops all ongoing animation wakes.
    pub fn poll(&self, tx: &mut Tx) -> Result<bool, LoadingIndicatorError> {
        poll(&self.state, tx)
    }

    /// Stops the cycle and resets it for the next mount.
    pub fn clear(&self) {
        clear(&self.state);
    }
}

thread_local! {
    // Only the two fixed default sequences are shared. Custom lists are retained
    // per visual, so arbitrary caller geometry cannot grow a global cache.
    static DEFAULT_SEQUENCES: RefCell<[Option<Rc<Sequence>>; 2]> = const { RefCell::new([None, None]) };
}

fn sequence(
    config: &Config,
    indeterminate: bool,
    state: &State,
) -> Result<Rc<Sequence>, LoadingIndicatorError> {
    if let Some(active) = state.active.borrow().as_ref()
        && active.indeterminate == indeterminate
        && match (&active.source, &config.polygons) {
            (None, None) => true,
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    {
        return Ok(active.sequence.clone());
    }
    if let Some(polygons) = &config.polygons {
        return build_sequence(polygons, indeterminate).map(Rc::new);
    }
    DEFAULT_SEQUENCES.with(|cache| {
        let mut cache = cache.borrow_mut();
        let index = usize::from(indeterminate);
        if let Some(sequence) = &cache[index] {
            return Ok(sequence.clone());
        }
        let polygons = if indeterminate {
            LoadingIndicatorDefaults::indeterminate_indicator_polygons()
        } else {
            LoadingIndicatorDefaults::determinate_indicator_polygons()
        };
        let sequence = Rc::new(build_sequence(&polygons, indeterminate)?);
        cache[index] = Some(sequence.clone());
        Ok(sequence)
    })
}

fn build_sequence(
    polygons: &[RoundedPolygon],
    circular: bool,
) -> Result<Sequence, LoadingIndicatorError> {
    if polygons.len() < 2 {
        return Err(LoadingIndicatorError::TooFewPolygons);
    }
    let mut scale = 1.0_f32;
    let mut normalized = Vec::with_capacity(polygons.len());
    for polygon in polygons {
        let bounds = polygon.calculate_bounds(true);
        let max_bounds = polygon.calculate_max_bounds();
        let width = bounds[2] - bounds[0];
        let height = bounds[3] - bounds[1];
        let max_width = max_bounds[2] - max_bounds[0];
        let max_height = max_bounds[3] - max_bounds[1];
        let side = width.max(height);
        if !bounds.into_iter().chain(max_bounds).all(f32::is_finite)
            || ![width, height, max_width, max_height, side]
                .into_iter()
                .all(|v| v.is_finite() && v > 0.0)
        {
            return Err(ShapeConversionError::InvalidPath.into());
        }
        // Inspect exactly the normalization transform before the infallible
        // polygon API, which otherwise panics for unrepresentable coordinates.
        let offset = [
            (side - width) / 2.0 - bounds[0],
            (side - height) / 2.0 - bounds[1],
        ];
        let normalize = |[x, y]: [f32; 2]| [(x + offset[0]) / side, (y + offset[1]) / side];
        if !polygon
            .features()
            .iter()
            .flat_map(|feature| &feature.cubics)
            .flat_map(cubic_points)
            .chain([polygon.center()])
            .flat_map(normalize)
            .all(f32::is_finite)
        {
            return Err(ShapeConversionError::InvalidPath.into());
        }
        scale = scale.min((width / max_width).max(height / max_height));
        normalized.push(polygon.normalized());
    }
    if !scale.is_finite() || scale <= 0.0 {
        return Err(ShapeConversionError::InvalidPath.into());
    }
    let count = polygons.len() - usize::from(!circular);
    let morphs = (0..count)
        .map(|i| Morph::try_new(&normalized[i], &normalized[(i + 1) % normalized.len()]))
        .collect::<Result<Vec<_>, _>>()?;
    let spring = SpringSpec {
        damping_ratio: 0.6,
        stiffness: 200.0,
    }
    .animation(0.0, 1.0, 0.0, 0.1)
    .ok_or(LoadingIndicatorError::InvalidAnimation)?;
    Ok(Sequence {
        morphs,
        scale: scale * LoadingIndicatorDefaults::INDICATOR_SIZE_DP
            / LoadingIndicatorDefaults::CONTAINER_WIDTH_DP,
        spring,
    })
}

fn view<S: 'static>(
    config: &Config,
    state: &Rc<State>,
    cx: &Cx<S>,
    progress: f32,
    contained: bool,
) -> Result<El, LoadingIndicatorError> {
    if !config.size.is_finite() || config.size <= 0.0 {
        return Err(LoadingIndicatorError::InvalidSize);
    }
    let theme = ThemeValues::current(cx);
    let scheme = &theme.color_scheme;
    let tint = config.color.unwrap_or_else(|| {
        if contained {
            LoadingIndicatorDefaults::contained_indicator_color(scheme)
        } else {
            LoadingIndicatorDefaults::indicator_color(scheme)
        }
    });
    let container_color = if contained {
        config
            .container_color
            .unwrap_or_else(|| LoadingIndicatorDefaults::contained_container_color(scheme))
    } else {
        Color::TRANSPARENT
    };
    if !tint
        .to_vector()
        .into_iter()
        .chain(container_color.to_vector())
        .all(f32::is_finite)
    {
        return Err(LoadingIndicatorError::InvalidColor);
    }
    let shape = config
        .container_shape
        .clone()
        .unwrap_or_else(|| theme.shape(ShapeRole::Full));
    let corners = shape
        .rune_element_corners([config.size; 2])
        .map_err(|error| {
            if error == ShapeConversionError::UnsupportedCornerTreatment {
                ShapeConversionError::UnsupportedPathClip
            } else {
                error
            }
        })?;
    let indeterminate = !progress.is_finite();
    let sequence = sequence(config, indeterminate, state)?;
    let reduced = cx.is_reduced_motion();
    let mut active = state.active.borrow_mut();
    let same = active
        .as_ref()
        .is_some_and(|a| Rc::ptr_eq(&a.sequence, &sequence));
    let sample = if indeterminate {
        active
            .as_ref()
            .filter(|_| same)
            .map_or(Sample::INITIAL, |a| a.sample)
    } else {
        Sample::determinate(progress, sequence.morphs.len())
    };
    let cubics = sequence.morphs[sample.index].try_as_cubics(sample.progress)?;
    let path = render_path(&cubics, sample.rotation, sequence.scale, [config.size; 2])?;
    let needs_wake = indeterminate
        && !reduced
        && active
            .as_ref()
            .is_none_or(|a| !same || a.reduced || a.last_poll.is_none());
    let (elapsed, last_poll, animation) = active.as_ref().filter(|_| same).map_or(
        (Duration::ZERO, None, MorphAnimation::INITIAL),
        |a| {
            (
                a.elapsed,
                if a.reduced == reduced {
                    a.last_poll
                } else {
                    None
                },
                a.animation,
            )
        },
    );
    *active = Some(Active {
        source: config.polygons.clone(),
        sequence,
        indeterminate,
        reduced,
        elapsed,
        last_poll,
        animation,
        sample,
        cubics,
        cached: RefCell::new(CachedPath {
            size: [config.size; 2],
            path,
        }),
    });
    drop(active);
    state.paint_error.set(None);
    state.revision.bump();
    let paint_state = state.clone();
    let visual = el()
        .size(config.size, config.size)
        .motion(Spring::NONE)
        .shape_with_live(&state.revision, move |size, _scale, buffer| {
            let active = paint_state.active.borrow();
            let Some(active) = active.as_ref() else {
                return buffer;
            };
            active.paint(size, tint, &paint_state.paint_error, buffer)
        })
        .inert()
        .a11y_hidden();
    let mut root = el()
        .size(config.size, config.size)
        .motion(Spring::NONE)
        .role("progressbar")
        .range_value(
            if indeterminate {
                f64::NAN
            } else {
                f64::from(progress.clamp(0.0, 1.0))
            },
            0.0,
            1.0,
        )
        .corners(corners)
        .clip_corners(corners)
        .fill(container_color)
        .child(visual);
    if needs_wake {
        root = root.child(wake_after_build());
    }
    Ok(root)
}

fn poll(state: &State, tx: &mut Tx) -> Result<bool, LoadingIndicatorError> {
    if let Some(error) = state.paint_error.get() {
        return Err(error);
    }
    let mut guard = state.active.borrow_mut();
    let Some(active) = guard.as_mut().filter(|a| a.indeterminate && !a.reduced) else {
        return Ok(false);
    };
    let now =
        Duration::try_from_secs_f64(tx.t()).map_err(|_| LoadingIndicatorError::InvalidTime)?;
    let changed = active.advance(now)?;
    drop(guard);
    if changed {
        state.revision.bump();
    }
    // A paused scaled clock needs wakes to notice resumption. Reduced motion,
    // determinate progress and detached visuals never enter this branch.
    tx.wake_after(Duration::ZERO);
    Ok(false)
}

impl Active {
    fn paint(
        &self,
        size: [f32; 2],
        tint: Color,
        error: &Cell<Option<LoadingIndicatorError>>,
        buffer: RuneShape,
    ) -> RuneShape {
        let mut cached = self.cached.borrow_mut();
        let resized = if cached.size == size {
            Ok(())
        } else {
            render_path(
                &self.cubics,
                self.sample.rotation,
                self.sequence.scale,
                size,
            )
            .map(|path| *cached = CachedPath { size, path })
        };
        // A valid cache hit also recovers from a previous invalid resize.
        error.set(resized.err());
        // Poll already built and validated this path at the last measured
        // size. Only a layout resize needs another flattening pass. Repaint
        // the last valid path on error, without cloning Rune's entire shape.
        buffer.fill_path(&cached.path, tint)
    }

    fn advance(&mut self, now: Duration) -> Result<bool, LoadingIndicatorError> {
        // A paused scaled clock still needs a wake to detect resumption, but
        // needs neither another spring sample nor any geometry allocations.
        if self.last_poll == Some(now) {
            return Ok(false);
        }
        let delta = self.last_poll.map_or(Ok(Duration::ZERO), |last| {
            now.checked_sub(last)
                .ok_or(LoadingIndicatorError::InvalidTime)
        })?;
        let elapsed = self
            .elapsed
            .checked_add(delta)
            .ok_or(LoadingIndicatorError::InvalidTime)?;
        let (animation, sample) = self.animation.advance(&self.sequence, elapsed)?;
        let changed = self.sample != sample;
        if changed {
            // Global rotation continues during the post-spring hold. The
            // morphed cubics do not change, so keep their allocation and values.
            let cubics =
                if self.sample.index == sample.index && self.sample.progress == sample.progress {
                    None
                } else {
                    Some(self.sequence.morphs[sample.index].try_as_cubics(sample.progress)?)
                };
            let cached = self.cached.get_mut();
            let path = render_path(
                cubics.as_deref().unwrap_or(&self.cubics),
                sample.rotation,
                self.sequence.scale,
                cached.size,
            )?;
            // Publish only after all sampling, interpolation and final-size
            // conversion succeeded. Failed frames preserve the trajectory.
            cached.path = path;
            if let Some(cubics) = cubics {
                self.cubics = cubics;
            }
        }
        self.elapsed = elapsed;
        self.last_poll = Some(now);
        self.animation = animation;
        self.sample = sample;
        Ok(changed)
    }
}

fn clear(state: &State) {
    *state.active.borrow_mut() = None;
    state.paint_error.set(None);
    state.revision.bump();
}

fn cubic_points(cubic: &Cubic) -> [[f32; 2]; 4] {
    [cubic.anchor0, cubic.control0, cubic.control1, cubic.anchor1]
}

fn render_path(
    cubics: &[Cubic],
    rotation: f32,
    scale: f32,
    size: [f32; 2],
) -> Result<Path, LoadingIndicatorError> {
    if !size.into_iter().all(|v| v.is_finite() && v > 0.0) {
        return Err(LoadingIndicatorError::InvalidSize);
    }
    let side = size[0].min(size[1]);
    let mut bounds = [
        f32::INFINITY,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NEG_INFINITY,
    ];
    for [x, y] in cubics.iter().flat_map(cubic_points) {
        bounds[0] = bounds[0].min(x);
        bounds[1] = bounds[1].min(y);
        bounds[2] = bounds[2].max(x);
        bounds[3] = bounds[3].max(y);
    }
    let center = [
        (f64::from(bounds[0]) + f64::from(bounds[2])) * 0.5,
        (f64::from(bounds[1]) + f64::from(bounds[3])) * 0.5,
    ];
    let (sin, cos) = f64::from(rotation).to_radians().sin_cos();
    let factor = f64::from(side) * f64::from(scale);
    let convert = |[x, y]: [f32; 2]| -> Result<[f32; 2], LoadingIndicatorError> {
        let x = (f64::from(x) - center[0]) * factor;
        let y = (f64::from(y) - center[1]) * factor;
        let p = [
            (x * cos - y * sin + f64::from(size[0]) * 0.5) as f32,
            (x * sin + y * cos + f64::from(size[1]) * 0.5) as f32,
        ];
        if p.into_iter().all(f32::is_finite) {
            Ok(p)
        } else {
            Err(ShapeConversionError::InvalidPath.into())
        }
    };
    let first = cubics.first().ok_or(ShapeConversionError::InvalidPath)?;
    let mut path = Path::new().move_to(convert(first.anchor0)?);
    for cubic in cubics {
        path = path.cubic_to(
            convert(cubic.control0)?,
            convert(cubic.control1)?,
            convert(cubic.anchor1)?,
        );
    }
    Ok(path.close())
}

fn wake_after_build() -> El {
    let generation = rune::commit_generation();
    el().key(format!("material-loading-indicator-wake-{generation}"))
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
