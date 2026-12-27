// Copyright 2024 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Toggleable floating action button from AndroidX Material3 1.6.0-alpha03
//! `FloatingActionButtonMenu.kt`, token version 41.1.19.
//!
//! ToggleFloatingActionButton animates its container size, corner radius,
//! container and icon colors, and icon size with `FastSpatial`. Retain one
//! value per action and call [`ToggleFloatingActionButton::poll`] from the app
//! poll hook. The outer layout reserves the unchecked size and narrows the
//! interactive container from the logical top-end corner as it is checked,
//! matching Compose's `contentAlignment = Alignment.TopEnd` default.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use rune::{Color, Cx, El, Spring, Tx, el};

use super::super::button::{ButtonInteractions, button_direction};
use crate::color::{ColorScheme, ContentColor, material_copy_alpha};
use crate::elevation::Elevation;
use crate::interaction::{Indication, ResolvedRipple, RippleError, RippleLayout};
use crate::motion::{MaterialValue, MotionRole, MotionScheme, MotionSpec, ScalarMotion};
use crate::shape::CornerBasedShape;
use crate::theme::ThemeValues;

const FINAL_SIZE_DP: f32 = 56.0;
const FINAL_CORNER_RADIUS_DP: f32 = 28.0;
const FINAL_ICON_SIZE_DP: f32 = 20.0;
const INITIAL_CORNER_RADIUS_DP: f32 = 16.0;
const INITIAL_ICON_SIZE_DP: f32 = 24.0;

/// Horizontal alignment for toggleable FAB content and menu items.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FloatingActionButtonAlignment {
    Start,
    Center,
    #[default]
    End,
}

/// Defaults for [`ToggleFloatingActionButton`] from
/// `ToggleFloatingActionButtonDefaults`.
pub struct ToggleFloatingActionButtonDefaults;

impl ToggleFloatingActionButtonDefaults {
    /// Final checked container size in logical dp.
    pub const FINAL_SIZE_DP: f32 = FINAL_SIZE_DP;
    /// Final checked corner radius in logical dp.
    pub const FINAL_CORNER_RADIUS_DP: f32 = FINAL_CORNER_RADIUS_DP;
    /// Final checked icon size in logical dp.
    pub const FINAL_ICON_SIZE_DP: f32 = FINAL_ICON_SIZE_DP;
    /// Default unchecked container size in logical dp.
    pub const INITIAL_SIZE_DP: f32 = 56.0;
    /// Default unchecked corner radius in logical dp.
    pub const INITIAL_CORNER_RADIUS_DP: f32 = INITIAL_CORNER_RADIUS_DP;
    /// Default unchecked icon size in logical dp.
    pub const INITIAL_ICON_SIZE_DP: f32 = INITIAL_ICON_SIZE_DP;
    /// Medium preset unchecked container size in logical dp.
    pub const MEDIUM_INITIAL_SIZE_DP: f32 = 80.0;
    /// Medium preset unchecked corner radius in logical dp.
    pub const MEDIUM_INITIAL_CORNER_RADIUS_DP: f32 = 20.0;
    /// Medium preset unchecked icon size in logical dp.
    pub const MEDIUM_INITIAL_ICON_SIZE_DP: f32 = 28.0;
    /// Large preset unchecked container size in logical dp.
    pub const LARGE_INITIAL_SIZE_DP: f32 = 96.0;
    /// Large preset unchecked corner radius in logical dp.
    pub const LARGE_INITIAL_CORNER_RADIUS_DP: f32 = 28.0;
    /// Large preset unchecked icon size in logical dp.
    pub const LARGE_INITIAL_ICON_SIZE_DP: f32 = 36.0;

    /// Default initial container color from `MaterialTheme.colorScheme`.
    pub fn initial_container_color(scheme: &ColorScheme) -> Color {
        scheme.primary_container
    }

    /// Default final container color from `MaterialTheme.colorScheme`.
    pub fn final_container_color(scheme: &ColorScheme) -> Color {
        scheme.primary
    }

    /// Default initial icon color from `MaterialTheme.colorScheme`.
    pub fn initial_icon_color(scheme: &ColorScheme) -> Color {
        scheme.on_primary_container
    }

    /// Default final icon color from `MaterialTheme.colorScheme`.
    pub fn final_icon_color(scheme: &ColorScheme) -> Color {
        scheme.on_primary
    }

    /// Shadow elevation in logical dp (`FabPrimaryContainerTokens.ContainerElevation`).
    pub const fn shadow_elevation_dp() -> f32 {
        Elevation::Level3.dp()
    }

    /// Explicit ripple radius used by the toggleable FAB: half the diagonal of
    /// the initial square, matching `hypot(fabSizeHalf, fabSizeHalf)`.
    pub fn ripple_radius_dp(initial_size_dp: f32) -> f32 {
        let half = initial_size_dp * 0.5;
        half.hypot(half)
    }
}

#[derive(Clone, Copy)]
struct ToggleConfig {
    initial_size_dp: f32,
    final_size_dp: f32,
    initial_radius_dp: f32,
    final_radius_dp: f32,
    initial_icon_dp: f32,
    final_icon_dp: f32,
    initial_container: Option<Color>,
    final_container: Option<Color>,
    initial_icon_color: Option<Color>,
    final_icon_color: Option<Color>,
    content_alignment: FloatingActionButtonAlignment,
}

impl ToggleConfig {
    const fn new() -> Self {
        Self {
            initial_size_dp: ToggleFloatingActionButtonDefaults::INITIAL_SIZE_DP,
            final_size_dp: FINAL_SIZE_DP,
            initial_radius_dp: INITIAL_CORNER_RADIUS_DP,
            final_radius_dp: FINAL_CORNER_RADIUS_DP,
            initial_icon_dp: INITIAL_ICON_SIZE_DP,
            final_icon_dp: FINAL_ICON_SIZE_DP,
            initial_container: None,
            final_container: None,
            initial_icon_color: None,
            final_icon_color: None,
            content_alignment: FloatingActionButtonAlignment::End,
        }
    }
}

struct ToggleState {
    interactions: ButtonInteractions,
    progress: Cell<ScalarMotion>,
    desired: Cell<bool>,
    presented: Cell<f32>,
    initialized: Cell<bool>,
    reduced: Cell<bool>,
    spec: Cell<MotionSpec>,
}

/// Retained toggleable floating action button. Keep one in application state
/// and poll it from the app hook. Clones share the retained motion and
/// indication. Call [`Self::clear`] when removing the action.
#[derive(Clone)]
pub struct ToggleFloatingActionButton {
    label: String,
    config: ToggleConfig,
    state: Rc<ToggleState>,
}

impl ToggleFloatingActionButton {
    /// Creates a 56 dp toggleable FAB that closes to 56 dp with a 28 dp corner
    /// radius and 20 dp icon. The label names the toggle for accessibility.
    pub fn new(label: impl Into<String>) -> Self {
        let state = ToggleState {
            interactions: ButtonInteractions::new(),
            progress: Cell::new(ScalarMotion::Rest(0.0)),
            desired: Cell::new(false),
            presented: Cell::new(0.0),
            initialized: Cell::new(false),
            reduced: Cell::new(false),
            spec: Cell::new(MotionScheme::expressive().fast_spatial),
        };
        Self {
            label: label.into(),
            config: ToggleConfig::new(),
            state: Rc::new(state),
        }
    }

    /// Applies the medium preset: 80 dp initial container, 20 dp corner radius
    /// and 28 dp icon, collapsing to the 56 dp close button.
    pub fn medium(mut self) -> Self {
        self.config.initial_size_dp = ToggleFloatingActionButtonDefaults::MEDIUM_INITIAL_SIZE_DP;
        self.config.initial_radius_dp =
            ToggleFloatingActionButtonDefaults::MEDIUM_INITIAL_CORNER_RADIUS_DP;
        self.config.initial_icon_dp =
            ToggleFloatingActionButtonDefaults::MEDIUM_INITIAL_ICON_SIZE_DP;
        self
    }

    /// Applies the large preset: 96 dp initial container, 28 dp corner radius
    /// and 36 dp icon, collapsing to the 56 dp close button.
    pub fn large(mut self) -> Self {
        self.config.initial_size_dp = ToggleFloatingActionButtonDefaults::LARGE_INITIAL_SIZE_DP;
        self.config.initial_radius_dp =
            ToggleFloatingActionButtonDefaults::LARGE_INITIAL_CORNER_RADIUS_DP;
        self.config.initial_icon_dp =
            ToggleFloatingActionButtonDefaults::LARGE_INITIAL_ICON_SIZE_DP;
        self
    }

    /// Initial and final container size in logical dp.
    pub fn container_size(mut self, initial_dp: f32, final_dp: f32) -> Self {
        if initial_dp.is_finite() && initial_dp > 0.0 {
            self.config.initial_size_dp = initial_dp;
        }
        if final_dp.is_finite() && final_dp > 0.0 {
            self.config.final_size_dp = final_dp;
        }
        self
    }

    /// Initial and final container corner radius in logical dp.
    pub fn container_corner_radius(mut self, initial_dp: f32, final_dp: f32) -> Self {
        if initial_dp.is_finite() && initial_dp >= 0.0 {
            self.config.initial_radius_dp = initial_dp;
        }
        if final_dp.is_finite() && final_dp >= 0.0 {
            self.config.final_radius_dp = final_dp;
        }
        self
    }

    /// Initial and final icon side length in logical dp.
    pub fn icon_size(mut self, initial_dp: f32, final_dp: f32) -> Self {
        if initial_dp.is_finite() && initial_dp > 0.0 {
            self.config.initial_icon_dp = initial_dp;
        }
        if final_dp.is_finite() && final_dp > 0.0 {
            self.config.final_icon_dp = final_dp;
        }
        self
    }

    /// Initial and final container colors.
    pub fn container_colors(mut self, initial: Color, final_color: Color) -> Self {
        self.config.initial_container = Some(initial);
        self.config.final_container = Some(final_color);
        self
    }

    /// Initial and final icon colors.
    pub fn icon_colors(mut self, initial: Color, final_color: Color) -> Self {
        self.config.initial_icon_color = Some(initial);
        self.config.final_icon_color = Some(final_color);
        self
    }

    /// Horizontal placement of the collapsing container in its reserved square.
    pub fn content_alignment(mut self, alignment: FloatingActionButtonAlignment) -> Self {
        self.config.content_alignment = alignment;
        self
    }

    /// Builds the toggleable FAB with caller-supplied icon content. The builder
    /// receives the interpolated icon tint and side length.
    pub fn view<S: 'static>(
        &self,
        cx: &Cx<S>,
        checked: bool,
        icon: impl FnOnce(Color, f32) -> El,
        on_checked_change: impl Fn(&mut S, bool) + 'static,
    ) -> Result<El, RippleError> {
        self.view_with_progress(
            cx,
            checked,
            |tint, size, _| icon(tint, size),
            on_checked_change,
        )
    }

    /// Like [`Self::view`], also passing checked progress: unchecked = 0 and
    /// checked = 1, with spatial overshoot preserved. Colors stop at their
    /// endpoints. Use a threshold to switch glyphs or shapes, as in Compose's
    /// `ToggleFloatingActionButtonScope.checkedProgress`.
    pub fn view_with_progress<S: 'static>(
        &self,
        cx: &Cx<S>,
        checked: bool,
        icon: impl FnOnce(Color, f32, f32) -> El,
        on_checked_change: impl Fn(&mut S, bool) + 'static,
    ) -> Result<El, RippleError> {
        let theme = ThemeValues::current(cx);
        let scheme = &theme.color_scheme;
        self.state.spec.set(theme.motion(MotionRole::FastSpatial));
        let reduced = cx.is_reduced_motion();
        self.state.reduced.set(reduced);
        self.state.desired.set(checked);
        let initialized = self.state.initialized.replace(true);

        let desired_progress = if checked { 1.0 } else { 0.0 };
        if !initialized || reduced {
            self.state
                .progress
                .set(ScalarMotion::Rest(desired_progress));
            self.state.presented.set(desired_progress);
        }
        let progress = self.state.presented.get();
        let config = self.config;
        let size = lerp(config.initial_size_dp, config.final_size_dp, progress).max(1.0);
        let radius = lerp(config.initial_radius_dp, config.final_radius_dp, progress).max(0.0);
        let icon_size = lerp(config.initial_icon_dp, config.final_icon_dp, progress).max(0.0);
        let initial_container = config
            .initial_container
            .unwrap_or_else(|| ToggleFloatingActionButtonDefaults::initial_container_color(scheme));
        let final_container = config
            .final_container
            .unwrap_or_else(|| ToggleFloatingActionButtonDefaults::final_container_color(scheme));
        let initial_icon_color = config
            .initial_icon_color
            .unwrap_or_else(|| ToggleFloatingActionButtonDefaults::initial_icon_color(scheme));
        let final_icon_color = config
            .final_icon_color
            .unwrap_or_else(|| ToggleFloatingActionButtonDefaults::final_icon_color(scheme));
        let container = lerp_color(initial_container, final_container, progress);
        let tint = lerp_color(initial_icon_color, final_icon_color, progress);

        let corners = current_corners(size, radius);
        let initial_size = config.initial_size_dp;
        let direction = button_direction(cx);

        // ToggleFloatingActionButton passes ripple(radius = hypot(half, half),
        // focusRingShape = shape), with its clip following the animated shape.
        let configuration = match Indication::current(cx).unwrap_or_default() {
            Indication::None => None,
            Indication::Ripple(params) => params
                .resolve_in(cx, ContentColor::current(cx), scheme)
                .map(|mut resolved: ResolvedRipple| {
                    resolved.radius_dp = Some(
                        ToggleFloatingActionButtonDefaults::ripple_radius_dp(initial_size),
                    );
                    resolved
                }),
        };
        let shape = CornerBasedShape::rounded(radius);
        let outline = shape
            .resolve_outline([0.0, 0.0, size, size], direction)
            .map_err(RippleError::Shape)?;
        let layout = RippleLayout {
            size: [size, size],
            bounded_clip: Some(outline.clone()),
            focus_ring_shape: Some(outline),
        };
        self.state.interactions.sync(cx, configuration, layout)?;

        let content = icon(tint, icon_size, progress);
        let overlay = self.state.interactions.overlay()?;
        let elevation = ToggleFloatingActionButtonDefaults::shadow_elevation_dp();

        let mut inner = el()
            .size(size, size)
            .motion(Spring::NONE)
            .corners(corners)
            .clip_corners(corners)
            .center()
            .child(content.inert());
        inner = inner.child(overlay);

        let mut visual = el()
            .motion(Spring::NONE)
            .center()
            .corners(corners)
            .fill(container);
        // Shadow caster stays outside the content clip, like ButtonFace.
        if elevation > 0.0 {
            visual = visual.shadow(
                elevation,
                2.0 * elevation,
                material_copy_alpha(Color::BLACK, 0.24),
            );
        }
        visual = visual.child(inner);

        let state = self.state.clone();
        let mut target = el()
            .size(size, size)
            .label(self.label.clone())
            .role("button")
            .checked(checked)
            .focusable(true)
            .keyboard_focus_only()
            .press_on_return()
            .press_on_space_release()
            .motion(Spring::NONE)
            .on_press(move |s: &mut S| on_checked_change(s, !checked));
        target = state.interactions.attach::<S>(target, true);

        let aligned = match config.content_alignment {
            FloatingActionButtonAlignment::Start => el().justify_start().items_start(),
            FloatingActionButtonAlignment::Center => el().justify_center().items_start(),
            FloatingActionButtonAlignment::End => el().justify_end().items_start(),
        };
        let mut aligned = aligned
            .size(initial_size, initial_size)
            .child(target.center().child(visual));

        // A layout read can repeat the build before the first poll.
        if self.state.progress.get().target() != desired_progress {
            aligned = aligned.child(crate::motion::poll_after_build());
        }
        Ok(super::with_direction(cx, aligned))
    }

    /// Advances the toggle transitions and indication. Returns true when the
    /// presented geometry or icon color changed and the app should rebuild.
    pub fn poll(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        if !tx.window_visible() {
            // Release held input and cancel delayed presses before suspending.
            return self.state.interactions.poll_button(tx);
        }
        let now = Duration::try_from_secs_f64(tx.t()).map_err(|_| RippleError::InvalidTime)?;
        let target = if self.state.desired.get() { 1.0 } else { 0.0 };
        let mut motion = self.state.progress.get();
        if motion.target() != target {
            motion =
                motion.retarget(target, self.state.spec.get(), now, self.state.reduced.get())?;
        }
        // Validate the complete candidate before publishing either trajectory or
        // progress, so failed retargets and samples preserve the previous frame.
        let (progress, _) = motion.sample(now)?;
        let running = motion.running(now);
        let indication_changed = self.state.interactions.poll_button(tx)?;
        self.state.progress.set(if running {
            motion
        } else {
            ScalarMotion::Rest(motion.target())
        });
        let previous = self.state.presented.replace(progress);
        if running {
            // Keep waking when Rune's scaled clock is paused: it has no public
            // resume notification. Resting transitions request no further frames.
            tx.wake_after(Duration::ZERO);
        }
        Ok(previous != progress || indication_changed)
    }

    /// Cancels presses, detaches the indication and resets retained motion so
    /// reusing the value snaps to the next checked state.
    pub fn clear(&self) {
        self.state.interactions.clear();
        self.state.initialized.set(false);
        self.state.progress.set(ScalarMotion::Rest(0.0));
        self.state.presented.set(0.0);
        self.state.desired.set(false);
        self.state.reduced.set(false);
    }
}

fn current_corners(size: f32, radius: f32) -> [f32; 4] {
    let radius = radius.clamp(0.0, size * 0.5);
    [radius; 4]
}

fn lerp(from: f32, to: f32, progress: f32) -> f32 {
    from + (to - from) * progress
}

fn lerp_color(from: Color, to: Color, progress: f32) -> Color {
    // Compose's graphics lerp clamps the fraction before mixing Oklab lanes.
    let progress = progress.clamp(0.0, 1.0);
    let a = from.to_vector();
    let b = to.to_vector();
    Color::from_vector(std::array::from_fn(|i| lerp(a[i], b[i], progress)))
}
