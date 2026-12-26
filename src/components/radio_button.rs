// Copyright 2021 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Controlled radio buttons from AndroidX Material3 1.6.0-alpha03, `RadioButton.kt`
//! and `RadioButtonTokens.kt` (41.1.19) at `eb1a68925b0b9759246783c594a7533e600dbc8c`.
//!
//! Place interactive choices inside a Rune `role("radiogroup").focus_group()`
//! parent for one Tab stop and arrow-key selection. When a selectable row owns
//! the action and accessible name, use [`RadioButton::view`] inside the row.
//! Retain and poll a distinct [`RadioButtonState`] for each choice in either case.
//!
//! Rune has no automatic touch-target expansion outside layout bounds. The
//! interactive control reserves at least 48 dp even in a smaller minimum-size
//! scope. The centered 24 dp visual owns the unbounded indication; an ancestor
//! clip can still crop it. Dimensions are logical points, so fractional device
//! scales can round differently from Compose's separate padding and size steps.
//! At this Rune revision poll wakes alone can slow the scaled clock below 120 Hz.
//! A finite, nonpainting Rune track keeps the clock advancing during selection.
//! Custom springs outside Rune's representable range still use Material sampling,
//! but their timing can stretch when the application has no other active tracks.

use std::cell::{OnceCell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use rune::{Anim, Color, Cx, El, Live, Shadow, Spring, Tx, TxHandler, el};

use crate::color::{ColorScheme, ContentColor, material_copy_alpha};
use crate::components::button::ButtonInteractions;
use crate::interaction::{
    DISABLED_CONTENT_OPACITY, PressInteractionSource, RippleError, RippleLayout, RippleParameters,
};
use crate::layout::{MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP, MinimumInteractiveComponentSize};
use crate::motion::{
    ColorLane, DEFAULT_VISIBILITY_THRESHOLD, MotionRole, MotionSpec, ScalarMotion,
};
use crate::shape::ShapeOutline;
use crate::theme::ThemeValues;

/// Geometry and theme colors for [`RadioButton`].
pub struct RadioButtonDefaults;

impl RadioButtonDefaults {
    pub const ICON_SIZE_DP: f32 = 20.0;
    pub const PADDING_DP: f32 = 2.0;
    pub const STROKE_WIDTH_DP: f32 = 2.0;
    /// Nominal dot diameter before insetting the fill by half the stroke width.
    pub const DOT_SIZE_DP: f32 = 12.0;
    pub const STATE_LAYER_SIZE_DP: f32 = 40.0;
    /// Footprint of a passive indicator, including padding.
    pub const SIZE_DP: f32 = Self::ICON_SIZE_DP + 2.0 * Self::PADDING_DP;

    /// Resolve default colors from the active theme's color scheme.
    pub fn colors(scheme: &ColorScheme) -> RadioButtonColors {
        let disabled = material_copy_alpha(scheme.on_surface, DISABLED_CONTENT_OPACITY);
        RadioButtonColors {
            selected: scheme.primary,
            unselected: scheme.on_surface_variant,
            disabled_selected: disabled,
            disabled_unselected: disabled,
        }
    }
}

/// The ring and dot share a color. Override individual fields using struct update
/// syntax with [`RadioButtonDefaults::colors`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RadioButtonColors {
    pub selected: Color,
    pub unselected: Color,
    pub disabled_selected: Color,
    pub disabled_unselected: Color,
}

impl RadioButtonColors {
    pub const fn resolve(self, enabled: bool, selected: bool) -> Color {
        match (enabled, selected) {
            (true, true) => self.selected,
            (true, false) => self.unselected,
            (false, true) => self.disabled_selected,
            (false, false) => self.disabled_unselected,
        }
    }
}

/// One choice in a caller-managed set. Selection changes only when the caller
/// supplies a new `selected` value.
#[derive(Clone, Debug)]
pub struct RadioButton {
    selected: bool,
    enabled: bool,
    label: Option<String>,
    colors: Option<RadioButtonColors>,
}

impl RadioButton {
    pub const fn new(selected: bool) -> Self {
        Self {
            selected,
            enabled: true,
            label: None,
            colors: None,
        }
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Accessible name for a standalone interactive choice. Passive indicators
    /// leave naming and checked semantics to the parent.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn colors(mut self, colors: RadioButtonColors) -> Self {
        self.colors = Some(colors);
        self
    }

    /// Decorative indicator for a selectable parent. Has no independent hit
    /// target, focus, semantics, ripple or minimum interaction reservation.
    pub fn view<S: 'static>(self, cx: &Cx<S>, state: &RadioButtonState) -> Result<El, RippleError> {
        self.render(cx, state, None)
    }

    /// A named radio target. Rune invokes `on_click` on activation, including
    /// when already selected. Space activates on release, Return on key-down.
    /// Group navigation uses the same callback as pointer activation.
    pub fn view_with_state<S: 'static>(
        mut self,
        cx: &Cx<S>,
        state: &RadioButtonState,
        on_click: impl Fn(&mut S) + 'static,
    ) -> Result<El, RippleError> {
        let minimum = MinimumInteractiveComponentSize::current(cx)
            .dp()
            .max(MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP);
        let mut target = el()
            .motion(Spring::NONE)
            .size(minimum, minimum)
            .min_w(minimum)
            .min_h(minimum)
            .center()
            .role("radio")
            .checked(self.selected)
            .focus_selected(self.selected)
            .disabled(!self.enabled)
            .focusable(self.enabled)
            .keyboard_focus_only()
            .press_on_return()
            .press_on_space_release();
        if let Some(label) = self.label.take().filter(|s| !s.trim().is_empty()) {
            target = target.label(label);
        }
        target = if self.enabled {
            target.on_press(on_click)
        } else {
            // Rune needs an input observer as well as .hit() on the radio role
            // to prevent click-through without exposing an activation action.
            target
                .hit()
                .on_hover_handler(TxHandler::any(|tx| tx.live_only()))
        };
        self.render(cx, state, Some(target))
    }

    fn render<S: 'static>(
        self,
        cx: &Cx<S>,
        state: &RadioButtonState,
        mut target: Option<El>,
    ) -> Result<El, RippleError> {
        let theme = ThemeValues::current(cx);
        let color = self
            .colors
            .unwrap_or_else(|| RadioButtonDefaults::colors(&theme.color_scheme))
            .resolve(self.enabled, self.selected);
        let options = Options::new(&theme, self.enabled, self.selected, color)?;
        let side = RadioButtonDefaults::SIZE_DP;
        let mut overlay = None;
        if self.enabled
            && let Some(action) = target
        {
            let input = state.interactions();
            let ripple = RippleParameters {
                bounded: false,
                radius_dp: Some(RadioButtonDefaults::STATE_LAYER_SIZE_DP * 0.5),
                ..RippleParameters::default()
            }
            .resolve_in(cx, ContentColor::current(cx), &theme.color_scheme);
            input.sync(
                cx,
                ripple,
                RippleLayout {
                    size: [side; 2],
                    bounded_clip: None,
                    focus_ring_shape: Some(ShapeOutline::RoundedRectangle {
                        rect: [0.0, 0.0, side, side],
                        radii: [side * 0.5; 4],
                    }),
                },
            )?;
            overlay = Some(input.overlay()?);
            target = Some(input.attach::<S>(action, true));
        } else {
            state.detach();
        }

        let mut slot = state.0.motion.borrow_mut();
        let motion = slot.get_or_insert_with(|| Motion::new(options));
        motion.sync(options, cx.is_reduced_motion());
        let mut visual = el()
            .motion(Spring::NONE)
            .size(side, side)
            .center()
            .inert()
            .a11y_hidden()
            .child(motion.icon());
        if let Some(overlay) = overlay {
            visual = visual.child(overlay);
        }
        if let Some(driver) = &motion.driver {
            visual = visual.child(driver.view());
        } else if motion.needs_retarget() {
            visual = visual.child(ButtonInteractions::poll_after_build());
        }
        Ok(match target {
            Some(action) => action.child(visual),
            None => visual,
        })
    }
}

/// Retained motion and input for one radio button. Clones share the same state.
#[derive(Clone, Default)]
pub struct RadioButtonState(Rc<Inner>);

#[derive(Default)]
struct Inner {
    input: OnceCell<ButtonInteractions>,
    motion: RefCell<Option<Motion>>,
}

impl RadioButtonState {
    pub fn new() -> Self {
        Self::default()
    }

    fn interactions(&self) -> &ButtonInteractions {
        self.0.input.get_or_init(ButtonInteractions::new)
    }

    /// Subscribe to the interactive target or drive its feedback externally.
    /// Positions are local to the padded visual. Schedule a poll after emitting.
    pub fn press_source(&self) -> &PressInteractionSource {
        self.interactions().press_source()
    }

    /// Call if the host intercepts a key release before Rune receives it.
    pub fn cancel_keyboard(&self, tx: &mut Tx) {
        if let Some(input) = self.0.input.get() {
            input.cancel_keyboard(tx);
        }
    }

    /// Poll from the app hook for both passive and interactive radios. All
    /// paint updates are live, so no view rebuild is required (`Ok(false)`).
    pub fn poll(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        if let Some(input) = self.0.input.get() {
            input.poll(tx)?;
        }
        if tx.window_visible()
            && let Some(motion) = self.0.motion.borrow_mut().as_mut()
        {
            motion.poll(tx)?;
        }
        Ok(false)
    }

    /// Cancel feedback and discard motion when removing or reusing this choice.
    pub fn clear(&self) {
        self.0.motion.take();
        self.detach();
    }

    fn detach(&self) {
        if let Some(input) = self.0.input.get() {
            input.clear_with_source();
        }
    }
}

#[derive(Clone, Copy)]
struct Options {
    enabled: bool,
    radius: f32,
    color: Color,
    spatial: MotionSpec,
    effects: MotionSpec,
}

impl Options {
    fn new(
        theme: &ThemeValues,
        enabled: bool,
        selected: bool,
        color: Color,
    ) -> Result<Self, RippleError> {
        if ![color.r, color.g, color.b, color.a]
            .into_iter()
            .all(f32::is_finite)
        {
            return Err(RippleError::InvalidColor);
        }
        let spatial = theme.motion(MotionRole::FastSpatial);
        let effects = theme.motion(MotionRole::DefaultEffects);
        spatial.validate()?;
        if enabled {
            effects.validate()?;
        }
        Ok(Self {
            enabled,
            radius: if selected {
                RadioButtonDefaults::DOT_SIZE_DP * 0.5
            } else {
                0.0
            },
            color,
            spatial,
            effects,
        })
    }
}

struct Motion {
    options: Options,
    dot: ScalarMotion,
    color: ColorLane,
    fraction: Live<f32>,
    ink: Live<Color>,
    last_frame: Duration,
    driver: Option<FrameDriver>,
}

// A poll wake alone advances Tx::t by at most 1/120 s per frame at this Rune
// revision. A finite track on the existing zero-size wake node lets Rune pace
// the window as animating, including at 60 Hz. Its value never feeds paint:
// both visible properties use the exact Material samples on the scaled clock.
struct FrameDriver {
    generation: u64,
    progress: Live<f32>,
    anim: Anim,
}

impl FrameDriver {
    fn new(spec: MotionSpec) -> Option<Self> {
        Some(Self {
            generation: rune::commit_generation(),
            progress: Live::new(0.0),
            anim: spec.to_rune_approx()?,
        })
    }

    fn view(&self) -> El {
        let threshold = DEFAULT_VISIBILITY_THRESHOLD / (RadioButtonDefaults::DOT_SIZE_DP * 0.5);
        ButtonInteractions::poll_after_build_at(self.generation)
            .live_w_frac(self.progress.smooth_with(self.anim).rest_within(threshold))
    }
}

impl Drop for FrameDriver {
    fn drop(&mut self) {
        // A live-only poll leaves the node mounted until the next view build.
        self.progress.snap(1.0);
    }
}

impl Motion {
    fn new(options: Options) -> Self {
        Self {
            options,
            dot: ScalarMotion::Rest(options.radius),
            color: ColorLane::rest(options.color),
            fraction: Live::new(dot_fraction(options.radius)),
            ink: Live::new(options.color),
            last_frame: Duration::ZERO,
            driver: None,
        }
    }

    fn sync(&mut self, options: Options, reduced: bool) {
        if reduced {
            self.dot = ScalarMotion::Rest(options.radius);
            self.fraction.snap(dot_fraction(options.radius));
            self.driver = None;
        }
        // RadioButtonImpl enters a fresh color animation on re-enable. The
        // spatial animation remains mounted across both enabled transitions.
        if reduced || !options.enabled || !self.options.enabled {
            self.color = ColorLane::rest(options.color);
            self.ink.snap(options.color);
        }
        self.options = options;
        if self.dot.target() != options.radius {
            self.driver = FrameDriver::new(options.spatial);
        } else if matches!(self.dot, ScalarMotion::Rest(_)) {
            if self.color.target() != options.color {
                self.driver = FrameDriver::new(options.effects);
            } else if !self.color.needs_frame() {
                self.driver = None;
            }
        }
    }

    fn icon(&self) -> El {
        let size = RadioButtonDefaults::ICON_SIZE_DP;
        let circle = || {
            el().motion(Spring::NONE)
                // AndroidX draws the spring-sampled circles with anti-aliasing. Rune's
                // default pixel snapping would quantize the small Expressive overshoot.
                .pixel_snap(false)
                .size(size, size)
                .radius(size * 0.5)
        };
        // A zero-blur inset keeps the stroke's fractional device pixels at
        // scales where Rune floors border widths. The dot resizes around the
        // same center without changing layout or hit testing.
        circle()
            .box_shadow(Shadow {
                inset: true,
                spread: RadioButtonDefaults::STROKE_WIDTH_DP,
                color: self.ink.get(),
                ..Shadow::default()
            })
            .live_shadow(&self.ink)
            .center()
            .child(
                circle()
                    .live_fill(&self.ink)
                    .live_w_frac(&self.fraction)
                    .live_h_frac(&self.fraction),
            )
    }

    fn needs_retarget(&self) -> bool {
        self.dot.target() != self.options.radius || self.color.target() != self.options.color
    }

    fn poll(&mut self, tx: &mut Tx) -> Result<(), RippleError> {
        if matches!(self.dot, ScalarMotion::Rest(_))
            && !self.color.needs_frame()
            && !self.needs_retarget()
        {
            return Ok(());
        }
        // A new Animatable starts at its first frame. On reversal it carries the
        // last frame's velocity and timestamp, including when a frame was missed.
        let now = Duration::try_from_secs_f64(tx.t()).map_err(|_| RippleError::InvalidTime)?;
        let options = self.options;
        let dot = if self.dot.target() == options.radius {
            self.dot
        } else {
            let start = if matches!(self.dot, ScalarMotion::Rest(_)) {
                now
            } else {
                self.last_frame
            };
            self.dot
                .retarget(options.radius, options.spatial, start, false)?
        };
        let (radius, _) = dot.sample(now)?;
        if !(radius * 2.0).is_finite() {
            return Err(RippleError::InvalidRadius);
        }
        let mut color = self.color.clone();
        let ink = color.advance_as_state(options.color, options.effects, now, self.last_frame)?;
        let dot_running = dot.running(now);
        self.last_frame = now;
        self.color = color;
        self.dot = if dot_running {
            dot
        } else {
            ScalarMotion::Rest(options.radius)
        };
        self.fraction.snap(dot_fraction(radius));
        self.ink.snap(ink);
        if dot_running || self.color.needs_frame() {
            if let Some(driver) = &self.driver {
                driver.progress.set(1.0);
            }
            tx.wake_after(Duration::ZERO);
        } else {
            self.driver = None;
        }
        Ok(())
    }
}

fn dot_fraction(radius: f32) -> f32 {
    (2.0 * radius - RadioButtonDefaults::STROKE_WIDTH_DP).max(0.0)
        / RadioButtonDefaults::ICON_SIZE_DP
}
