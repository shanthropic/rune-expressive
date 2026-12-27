// Copyright 2022 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Controlled switches from AndroidX Material3 1.6.0-alpha03, `Switch.kt` and
//! `SwitchTokens.kt` (41.1.19) at `eb1a68925b0b9759246783c594a7533e600dbc8c`.
//!
//! Retain one [`SwitchState`] per switch and poll it from the app hook. Rune
//! owns click, keyboard, accessibility and scroll arbitration. Its gesture slop
//! and velocity estimator can differ from Android's. Drag distances and speeds
//! are in window points; avoid scaling the interactive target with transforms.
//! A cancelled drag returns to the caller's value without requesting a change.
//! An inherited Rune direction mirrors both placement and drag. A provided
//! [`LayoutDirection`] also sets that direction on the switch.
//!
//! Rune has no automatic hit expansion. An interactive switch reserves at
//! least 48 dp in each dimension, even in a smaller minimum-size scope. The
//! thumb indication is unbounded; clipping ancestors can crop it. Track and
//! thumb use Rune's native rounded corners. Unsupported treatments of the
//! theme's `full` shape return a shape error.

use std::rc::Rc;

use rune::{Color, Cx, Direction, El, Spring, Transition, el};

use crate::color::{ColorScheme, ContentColor, material_composite_over};
use crate::components::button::button_direction;
use crate::interaction::{
    DISABLED_CONTENT_OPACITY, RippleError, RippleLayout, RippleParameters, RippleThemeConfiguration,
};
use crate::layout::{MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP, MinimumInteractiveComponentSize};
use crate::motion::MotionRole;
use crate::shape::LayoutDirection;
use crate::theme::{ThemeValues, surface_border};

mod state;
pub use state::SwitchState;

// Match Rune's mouse/pen click tolerance. OS drag-out thresholds can be
// larger, leaving a gap between a cancelled click and the first drag.
const CLICK_SLOP: f32 = 4.0;

/// Switch dimensions in logical dp, excluding the interactive reservation.
pub struct SwitchDefaults;

impl SwitchDefaults {
    pub const TRACK_WIDTH_DP: f32 = 52.0;
    pub const TRACK_HEIGHT_DP: f32 = 32.0;
    pub const TRACK_OUTLINE_WIDTH_DP: f32 = 2.0;
    pub const CHECKED_THUMB_DIAMETER_DP: f32 = 24.0;
    pub const UNCHECKED_THUMB_DIAMETER_DP: f32 = 16.0;
    pub const PRESSED_THUMB_DIAMETER_DP: f32 = 28.0;
    pub const ICON_SIZE_DP: f32 = 16.0;
    pub const STATE_LAYER_SIZE_DP: f32 = 40.0;

    /// The disabled colors already include their background, even when the
    /// switch is painted on a different surface or a tinted container.
    pub fn colors(scheme: &ColorScheme) -> SwitchColors {
        let disabled = |color, opacity| material_composite_over(color, opacity, scheme.surface);
        SwitchColors {
            checked_thumb: scheme.on_primary,
            checked_track: scheme.primary,
            checked_border: Color::TRANSPARENT,
            checked_icon: scheme.on_primary_container,
            unchecked_thumb: scheme.outline,
            unchecked_track: scheme.surface_container_highest,
            unchecked_border: scheme.outline,
            unchecked_icon: scheme.surface_container_highest,
            disabled_checked_thumb: disabled(scheme.surface, 1.0),
            disabled_checked_track: disabled(scheme.on_surface, 0.12),
            disabled_checked_border: Color::TRANSPARENT,
            disabled_checked_icon: disabled(scheme.on_surface, DISABLED_CONTENT_OPACITY),
            disabled_unchecked_thumb: disabled(scheme.on_surface, DISABLED_CONTENT_OPACITY),
            disabled_unchecked_track: disabled(scheme.surface_container_highest, 0.12),
            disabled_unchecked_border: disabled(scheme.on_surface, 0.12),
            disabled_unchecked_icon: disabled(
                scheme.surface_container_highest,
                DISABLED_CONTENT_OPACITY,
            ),
        }
    }
}

/// Override individual fields with struct update syntax on [`SwitchDefaults::colors`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwitchColors {
    pub checked_thumb: Color,
    pub checked_track: Color,
    pub checked_border: Color,
    pub checked_icon: Color,
    pub unchecked_thumb: Color,
    pub unchecked_track: Color,
    pub unchecked_border: Color,
    pub unchecked_icon: Color,
    pub disabled_checked_thumb: Color,
    pub disabled_checked_track: Color,
    pub disabled_checked_border: Color,
    pub disabled_checked_icon: Color,
    pub disabled_unchecked_thumb: Color,
    pub disabled_unchecked_track: Color,
    pub disabled_unchecked_border: Color,
    pub disabled_unchecked_icon: Color,
}

impl SwitchColors {
    /// Returns `(thumb, track, border, icon)` for the caller's current value.
    pub const fn resolve(&self, enabled: bool, checked: bool) -> (Color, Color, Color, Color) {
        match (enabled, checked) {
            (true, true) => (
                self.checked_thumb,
                self.checked_track,
                self.checked_border,
                self.checked_icon,
            ),
            (true, false) => (
                self.unchecked_thumb,
                self.unchecked_track,
                self.unchecked_border,
                self.unchecked_icon,
            ),
            (false, true) => (
                self.disabled_checked_thumb,
                self.disabled_checked_track,
                self.disabled_checked_border,
                self.disabled_checked_icon,
            ),
            (false, false) => (
                self.disabled_unchecked_thumb,
                self.disabled_unchecked_track,
                self.disabled_unchecked_border,
                self.disabled_unchecked_icon,
            ),
        }
    }
}

/// A single on/off setting. The caller owns the value and accessible name.
pub struct Switch<'a> {
    checked: bool,
    enabled: bool,
    colors: Option<SwitchColors>,
    label: Option<String>,
    content: Option<Box<dyn FnOnce(Color, f32) -> El + 'a>>,
}

impl<'a> Switch<'a> {
    pub const fn new(checked: bool) -> Self {
        Self {
            checked,
            enabled: true,
            colors: None,
            label: None,
            content: None,
        }
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Names the interactive target for accessibility. A passive indicator
    /// leaves the name and checked semantics to its parent.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn colors(mut self, colors: SwitchColors) -> Self {
        self.colors = Some(colors);
        self
    }

    /// Center decorative content in the thumb. The builder receives the icon
    /// tint and recommended side in dp. Rune cannot query intrinsic dimensions
    /// during the build, so the presence of this slot selects the larger thumb.
    /// For a checked-only icon, call this method only when checked.
    pub fn thumb_content(mut self, content: impl FnOnce(Color, f32) -> El + 'a) -> Self {
        self.content = Some(Box::new(content));
        self
    }

    /// Passive 52 × 32 dp indicator for a row that handles activation itself.
    pub fn view<S: 'static>(self, cx: &Cx<S>, state: &SwitchState) -> Result<El, RippleError> {
        self.build(cx, state, None::<fn(&mut S, bool)>)
    }

    /// A click requests the opposite value. A horizontal drag requests a new
    /// value once its anchor settles. Rebuild with the accepted value; leaving
    /// it unchanged animates the thumb back without a second request.
    pub fn view_with_state<S: 'static>(
        self,
        cx: &Cx<S>,
        state: &SwitchState,
        on_checked_change: impl Fn(&mut S, bool) + 'static,
    ) -> Result<El, RippleError> {
        self.build(cx, state, Some(on_checked_change))
    }

    fn build<S: 'static>(
        self,
        cx: &Cx<S>,
        state: &SwitchState,
        on_change: Option<impl Fn(&mut S, bool) + 'static>,
    ) -> Result<El, RippleError> {
        use SwitchDefaults as D;
        let theme = ThemeValues::current(cx);
        let scheme = &theme.color_scheme;
        let (thumb, track, border, icon) = self
            .colors
            .unwrap_or_else(|| D::colors(scheme))
            .resolve(self.enabled, self.checked);
        if [thumb, track, border, icon]
            .into_iter()
            .any(|c| ![c.r, c.g, c.b, c.a].into_iter().all(f32::is_finite))
        {
            return Err(RippleError::InvalidColor);
        }
        let size = [D::TRACK_WIDTH_DP, D::TRACK_HEIGHT_DP];
        let [w, h] = size;
        let shape = &theme.shapes.full;
        let corners = shape
            .rune_element_corners(size)
            .map_err(RippleError::Shape)?;
        let motion = state.prepare(
            cx,
            &self,
            on_change.is_some(),
            theme.motion(MotionRole::FastSpatial),
        )?;
        let [x, y, diameter] = motion.geometry()?;
        let mut handle = el()
            .absolute(x, y)
            .size(diameter, diameter)
            .motion(Spring::NONE)
            .center()
            .fill(thumb);
        if diameter > 0.0 {
            handle = handle.corners(
                shape
                    .rune_element_corners([diameter; 2])
                    .map_err(RippleError::Shape)?,
            );
        }
        if let Some(content) = self.content {
            handle = handle.child(content(icon, D::ICON_SIZE_DP).inert().a11y_hidden());
        }

        let mut visual = el()
            .size(w, h)
            .corners(corners)
            .fill(track)
            .motion(Spring::NONE)
            .inert()
            .a11y_hidden();
        let mut target = el().motion(Spring::NONE).center();
        if let Some(direction) = cx.provided::<LayoutDirection>() {
            target = target.dir(match *direction {
                LayoutDirection::Ltr => Direction::Ltr,
                LayoutDirection::Rtl => Direction::Rtl,
            });
        }
        if on_change.is_some() {
            let minimum = MinimumInteractiveComponentSize::current(cx)
                .dp()
                .max(MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP);
            target = target
                .size(w.max(minimum), h.max(minimum))
                .min_w(w.max(minimum))
                .min_h(h.max(minimum))
                .role("switch")
                .checked(self.checked)
                .focusable(self.enabled)
                .disabled(!self.enabled);
            if let Some(label) = self.label.filter(|s| !s.trim().is_empty()) {
                target = target.label(label);
            }
            if !self.enabled {
                // As for disabled toggle buttons, consume hits without an action.
                target = target
                    .hit()
                    .on_hover_handler(rune::TxHandler::any(|tx| tx.live_only()));
            }
        } else {
            target = target.size(w, h).inert().a11y_hidden();
        }

        let mut ring = None;
        if self.enabled {
            let inset = matches!(
                RippleThemeConfiguration::current(cx),
                RippleThemeConfiguration::InsetRing(_)
            );
            let foreground = ContentColor::current(cx);
            let config = RippleParameters {
                bounded: false,
                radius_dp: Some(D::STATE_LAYER_SIZE_DP / 2.0),
                enable_focus_indication: !inset,
                ..RippleParameters::default()
            }
            .resolve_in(cx, foreground, scheme);
            let mut layout = RippleLayout::new(size);
            let focus = if inset {
                layout.focus_ring_shape = Some(
                    shape
                        .resolve_outline([0.0, 0.0, w, h], button_direction(cx))
                        .map_err(RippleError::Shape)?,
                );
                RippleParameters {
                    enable_press_indication: false,
                    enable_hover_indication: false,
                    enable_drag_indication: false,
                    ..RippleParameters::default()
                }
                .resolve_in(cx, foreground, scheme)
            } else {
                None
            };
            state.input().sync(cx, focus, layout)?;
            if focus.is_some() {
                ring = Some(state.input().overlay()?);
            }
            if let Some(overlay) = state.thumb_overlay(cx, config, diameter)? {
                handle = handle.child(overlay);
                target = target.no_focus_ring();
            }
            if let Some(on_change) = on_change {
                target = bind_input(
                    target,
                    state,
                    self.checked,
                    motion.pending_change(),
                    on_change,
                );
            }
        }
        visual = visual.child(handle);
        if let Some(ring) = ring {
            visual = visual.child(ring);
        }
        if let Some((width, color)) = surface_border(
            Some((D::TRACK_OUTLINE_WIDTH_DP, border)),
            size,
            cx.env().scale,
        )
        .map_err(|_| RippleError::InvalidSize)?
        {
            // Keep the border above the content without insetting its layout.
            visual = visual.child(
                el().absolute(0.0, 0.0)
                    .size(w, h)
                    .corners(corners)
                    .motion(Spring::NONE)
                    .border(width, color),
            );
        }
        target = target.child(visual);
        if motion.needs_poll() {
            target = target.child(crate::motion::poll_after_build());
        }
        Ok(state.attach(target, motion))
    }
}

fn bind_input<S: 'static>(
    mut target: El,
    state: &SwitchState,
    checked: bool,
    settled: Option<bool>,
    on_change: impl Fn(&mut S, bool) + 'static,
) -> El {
    let on_change = Rc::new(on_change);
    if let Some(value) = settled {
        // The untyped poll hook has no app-state reference. Mount once at
        // settlement to invoke the latest callback before this frame draws.
        let action = on_change.clone();
        let control = state.clone();
        target = target.child(
            el().absolute(0.0, 0.0)
                .size(0.0, 0.0)
                .inert()
                .a11y_hidden()
                .key(format!(
                    "material-switch-settled-{}",
                    rune::commit_generation()
                ))
                .transition(Transition::none())
                .on_mount(move |s: &mut S, tx| {
                    if control.take_pending_change(value, tx) {
                        action(s, value);
                    }
                }),
        );
    }
    let control = state.clone();
    // Both axis declarations matter: touch and mouse-driven scrolling have
    // separate handoff paths. Rune suppresses on_press once either wins.
    target = target
        .keyboard_focus_only()
        .press_on_return()
        .press_on_space_release()
        .click_slop(CLICK_SLOP)
        .on_press(move |s: &mut S| on_change(s, !checked))
        .on_drag_any(move |d, tx| control.drag(d, tx))
        .touch_drag_axis(true)
        .claims_drag_axis(true);
    state.input().attach::<S>(target, true)
}
