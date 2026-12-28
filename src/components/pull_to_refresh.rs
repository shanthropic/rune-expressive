// Copyright 2023 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Pull-to-refresh from AndroidX Material3 1.6.0-alpha03, `PullToRefresh.kt`.
//! The box always uses the Expressive contained loading indicator.
//!
//! Pass a bounded vertical Rune **viewport** to [`PullToRefreshBox::view`].
//! It remains responsible for taps, axis arbitration, drag slop, scrolling and
//! flings. The box observes direct elastic travel above its start, including
//! when a drag starts further down the list. It installs the one stateful
//! scroll observer; ordinary `on_scroll_offset` observers can coexist.
//!
//! Rune `6e57ad7` reports positions after arbitration, without a gesture phase,
//! release reason or pre-fling velocity. A direct report can include momentum
//! or rebound in the same frame. The box discounts observed residual stretch
//! and checks a crossing against mouse travel, another direct sample or a
//! frame held past the threshold. The first subsequent rebound or momentum
//! report stands in for release. Native content still stretches.
//! Coalesced or missing reports can hide a crossing, reversal or gesture
//! boundary. Once Rune has reported focus, losing it cancels a pull. Unreported
//! focus loss and other cancellations can look like releases. Trackpads can
//! use a different stretch curve. Nonelastic viewports cannot report a pull.
//! For exact consumption and cancellation use a host-owned gesture pipeline
//! with [`PullToRefreshBox::view_with_nested_scroll`].

mod state;

use std::{fmt, rc::Rc};

use rune::{Color, Cx, El, Spring, Tx, col, el};

use crate::color::{ColorScheme, material_copy_alpha};
use crate::components::loading_indicator::{LoadingIndicatorDefaults, LoadingIndicatorError};
use crate::elevation::Elevation;
use crate::motion::{MotionError, MotionRole, poll_after_build};
use crate::theme::ThemeValues;

pub use state::PullToRefreshState;

/// Defaults for the gesture and its top-centered morphing indicator.
pub struct PullToRefreshDefaults;

impl PullToRefreshDefaults {
    pub const POSITIONAL_THRESHOLD_DP: f32 = 80.0;
    pub const INDICATOR_MAX_DISTANCE_DP: f32 = Self::POSITIONAL_THRESHOLD_DP;
    pub const LOADING_INDICATOR_ELEVATION_DP: f32 = Elevation::Level0.dp();

    pub fn loading_indicator_color(scheme: &ColorScheme) -> Color {
        LoadingIndicatorDefaults::contained_indicator_color(scheme)
    }

    pub fn loading_indicator_container_color(scheme: &ColorScheme) -> Color {
        LoadingIndicatorDefaults::contained_container_color(scheme)
    }
}

/// Invalid geometry, indicator configuration, or motion sample.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PullToRefreshError {
    InvalidGeometry,
    Indicator(LoadingIndicatorError),
    Motion(MotionError),
}

impl fmt::Display for PullToRefreshError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidGeometry => f.write_str("invalid pull-to-refresh dimensions"),
            Self::Indicator(e) => e.fmt(f),
            Self::Motion(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for PullToRefreshError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidGeometry => None,
            Self::Indicator(e) => Some(e),
            Self::Motion(e) => Some(e),
        }
    }
}

impl From<LoadingIndicatorError> for PullToRefreshError {
    fn from(value: LoadingIndicatorError) -> Self {
        Self::Indicator(value)
    }
}

impl From<MotionError> for PullToRefreshError {
    fn from(value: MotionError) -> Self {
        Self::Motion(value)
    }
}

/// Controlled refresh container. Retain [`PullToRefreshState`] across builds.
pub struct PullToRefreshBox {
    refreshing: bool,
    enabled: bool,
    threshold: f32,
    max_distance: f32,
    elevation: f32,
    color: Option<Color>,
    container_color: Option<Color>,
    label: String,
}

impl PullToRefreshBox {
    /// Set `is_refreshing` from application state, including on the first build.
    pub fn new(is_refreshing: bool) -> Self {
        Self {
            refreshing: is_refreshing,
            enabled: true,
            threshold: PullToRefreshDefaults::POSITIONAL_THRESHOLD_DP,
            max_distance: PullToRefreshDefaults::INDICATOR_MAX_DISTANCE_DP,
            elevation: PullToRefreshDefaults::LOADING_INDICATOR_ELEVATION_DP,
            color: None,
            container_color: None,
            label: "Refresh".into(),
        }
    }

    /// Disable pull requests and the accessibility action without disabling
    /// scrolling or hiding an application-initiated refresh.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Trigger distance in dp, after the 0.5 drag multiplier. Must round to
    /// at least one physical pixel. Release must strictly exceed this distance.
    pub fn threshold(mut self, dp: f32) -> Self {
        self.threshold = dp;
        self
    }

    /// Bottom edge of the indicator at fraction one, in dp. Independent of
    /// the trigger threshold; a resisted overshoot can reach twice this value.
    pub fn max_distance(mut self, dp: f32) -> Self {
        self.max_distance = dp;
        self
    }

    /// Shadow elevation in dp. Nonzero values use Rune's approximate blur.
    pub fn elevation(mut self, dp: f32) -> Self {
        self.elevation = dp;
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn container_color(mut self, color: Color) -> Self {
        self.container_color = Some(color);
        self
    }

    /// Accessible name for the progress bar and custom refresh action.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// Pass the result of [`crate::interaction::ScrollViewport::view`] or an
    /// element with `El::scroll` or `El::scroll_xy` on its root. Enables
    /// mouse panning and allows pulls on short or empty lists.
    /// Set the refreshing flag in `on_refresh` before the next build to keep
    /// the indicator visible. Supply a visible keyboard action as well.
    pub fn view<S: 'static>(
        self,
        cx: &Cx<S>,
        state: &PullToRefreshState,
        viewport: El,
        on_refresh: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> Result<El, PullToRefreshError> {
        let on_refresh = Rc::new(on_refresh);
        let mut viewport = viewport.scroll_mouse_drag(true);
        let observe = self.enabled && !self.refreshing;
        if observe {
            let callback = on_refresh.clone();
            let pull = state.clone();
            viewport = viewport.always_bounce_y(true).on_scroll_offset_state(
                move |app: &mut S, pos, tx| {
                    if !pull.on_viewport(pos, tx, |tx| callback(app, tx)) {
                        tx.live_only();
                    }
                },
            );
        }
        let root =
            self.view_with_nested_scroll(cx, state, viewport, move |app, tx| on_refresh(app, tx))?;
        Ok(if observe {
            state.observe_pointer::<S>(root)
        } else {
            root
        })
    }

    /// Render the same indicator and accessibility action, leaving input
    /// bindings to the caller. Forward [`PullToRefreshState::on_viewport`]
    /// from a shared viewport observer, or supply direct pre/post scroll and
    /// pre-fling events. Route both release and the action to the same task.
    pub fn view_with_nested_scroll<S: 'static>(
        self,
        cx: &Cx<S>,
        state: &PullToRefreshState,
        mut content: El,
        on_refresh: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> Result<El, PullToRefreshError> {
        if self.enabled && !self.refreshing {
            let pull = state.clone();
            content = content.a11y_action("refresh", self.label.clone(), move |app: &mut S, tx| {
                if pull.request_refresh(tx) {
                    on_refresh(app, tx);
                } else {
                    tx.live_only();
                }
            });
        }
        self.render(cx, state, content)
    }

    fn render<S: 'static>(
        self,
        cx: &Cx<S>,
        state: &PullToRefreshState,
        content: El,
    ) -> Result<El, PullToRefreshError> {
        let scale = cx.env().scale;
        let round_dp = |dp: f32| (dp * scale).round() / scale;
        let threshold = round_dp(self.threshold);
        let distance = round_dp(self.max_distance);
        let clip_height = (distance * 2.0).max(LoadingIndicatorDefaults::CONTAINER_HEIGHT_DP);
        if ![scale, threshold, distance]
            .into_iter()
            .all(|v| v > 0.0 && v.is_finite())
            || !(clip_height * scale).is_finite()
            || self.elevation < 0.0
            || !(self.elevation * 2.0 * scale).is_finite()
        {
            return Err(PullToRefreshError::InvalidGeometry);
        }
        let theme = ThemeValues::current(cx);
        let color = self
            .color
            .unwrap_or_else(|| PullToRefreshDefaults::loading_indicator_color(&theme.color_scheme));
        let container = self.container_color.unwrap_or_else(|| {
            PullToRefreshDefaults::loading_indicator_container_color(&theme.color_scheme)
        });
        if [color, container]
            .into_iter()
            .any(|c| ![c.r, c.g, c.b, c.a].into_iter().all(f32::is_finite))
        {
            return Err(LoadingIndicatorError::InvalidColor.into());
        }
        let next = state.0.data.get().sync(
            self.refreshing,
            self.enabled,
            threshold,
            cx.window_focused(),
            cx.is_reduced_motion(),
            theme.motion(MotionRole::DefaultEffects),
        )?;
        let bottom = next.fraction * distance;
        // Rune clips both ends of a vertical band. Extend it below the
        // current pull so even custom fractions and shadows remain visible.
        let clip_height = clip_height.max(bottom) + self.elevation * 4.0;
        if !(clip_height * scale).is_finite() {
            return Err(PullToRefreshError::InvalidGeometry);
        }
        let mut root = col().w_full().child(content);
        let mix = next.mix;
        let loading_visible = self.refreshing || (mix > 0.0 && next.fraction > 0.0);
        if next.fraction > 0.0 || self.refreshing {
            // A single semantic owner avoids duplicate range announcements
            // during the crossfade. Neither layer takes a hit or layout space.
            let w = LoadingIndicatorDefaults::CONTAINER_WIDTH_DP;
            let h = LoadingIndicatorDefaults::CONTAINER_HEIGHT_DP;
            let mut indicator = el()
                .size(w, h)
                .motion(Spring::NONE)
                .offset(0.0, bottom - h)
                .role("progressbar")
                .label(self.label)
                .range_value(
                    if self.refreshing {
                        f64::NAN
                    } else {
                        f64::from(next.fraction.min(1.0))
                    },
                    0.0,
                    1.0,
                )
                .corners([w / 2.0; 4])
                .fill(container);
            if self.elevation > 0.0 {
                indicator = indicator.shadow(
                    self.elevation,
                    2.0 * self.elevation,
                    material_copy_alpha(Color::BLACK, 0.24),
                );
            }
            let mut layers = el().size(w, h).clip_rounded(w / 2.0).inert().a11y_hidden();
            if next.fraction > 0.0 && mix < 1.0 {
                let extra_turn = -((next.fraction - 1.0).max(0.0) % 2.0) * std::f32::consts::PI;
                let pull = state
                    .0
                    .pull
                    .clone()
                    .color(color)
                    .container_color(container)
                    .view(cx, next.fraction)?;
                layers = layers.child(
                    pull.key("pull")
                        .absolute(0.0, 0.0)
                        .rotate(extra_turn)
                        .layer_opacity(1.0 - mix),
                );
            }
            if loading_visible {
                let loading = state
                    .0
                    .loading
                    .clone()
                    .color(color)
                    .container_color(container)
                    .view(cx, f32::NAN)?;
                layers = layers.child(loading.key("loading").absolute(0.0, 0.0).layer_opacity(mix));
            }
            let edge = Some(0.0);
            root = root.child(
                col()
                    .pin(edge, edge, edge, None)
                    .h(clip_height)
                    .items_center()
                    .clip_y()
                    .motion(Spring::NONE)
                    .child(indicator.child(layers)),
            );
        }
        if state.0.loading_mounted.replace(loading_visible) && !loading_visible {
            state.0.loading.clear();
        }
        if next.needs_start() {
            root = root.child(poll_after_build());
        }
        state.0.data.set(next);
        Ok(root)
    }
}
