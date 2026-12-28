// SPDX-License-Identifier: Apache-2.0

//! A smooth trend through ordered observations. Missing intervals keep their
//! place on the axis and separate both the stroke and the area into runs.
//! Retain one [`TrendChartState`] per mounted chart and window.

pub(in crate::extended) mod curve;

pub use super::visualization::cartesian::TrendChartError;

use super::ChartPoint;
use super::visualization::cartesian::{PointChart, PointState};
use crate::{ColorScheme, MeasurementToken, ShapeRole};
use rune::{Color, Cx, El, Tx};

/// Trend dimensions in logical points and colors resolved from the current scheme.
pub struct TrendChartDefaults;

impl TrendChartDefaults {
    pub const PLOT_HEIGHT: f32 = 120.;
    pub const LINE_WIDTH: f32 = 2.;
    pub const GUIDE_WIDTH: f32 = 1.;
    pub const MARKER_SIZE: f32 = MeasurementToken::Space125.dp();
    pub const MARKER_SHAPE: ShapeRole = ShapeRole::Full;

    pub fn color(scheme: &ColorScheme) -> Color {
        scheme.primary
    }

    pub fn area_color(scheme: &ColorScheme) -> Color {
        scheme.primary_container
    }

    pub fn guide_color(scheme: &ColorScheme) -> Color {
        scheme.outline_variant
    }
}

/// Clones refer to the same inspection cursor and displayed frame.
#[derive(Clone, Default)]
pub struct TrendChartState(PointState);

impl TrendChartState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Release observations, inspection and pending motion on removal.
    pub fn clear(&self) {
        self.0.clear();
    }

    /// Call from the app poll hook. Live drawing changes need no view rebuild.
    pub fn poll(&self, tx: &mut Tx) -> Result<bool, TrendChartError> {
        self.0.poll(tx)
    }
}

/// An equally spaced series with a zero baseline and one adjustable cursor.
/// Arrow keys inspect intervals; Home and End follow the supplied order.
/// A touch selection persists until another tap on it, Escape, removal of
/// the interval or a change to the resting interval.
pub struct TrendChart<'a>(PointChart<'a>);

impl<'a> TrendChart<'a> {
    pub fn new(points: &'a [ChartPoint]) -> Self {
        let mut chart = PointChart::new(points);
        chart.title = "Trend chart".into();
        chart.plot_height = TrendChartDefaults::PLOT_HEIGHT;
        Self(chart)
    }

    /// Chart heading and accessible name.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.0.title = title.into();
        self
    }

    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.0.unit = unit.into();
        self
    }

    /// At rest, use this interval or the last measurement if the key is absent.
    pub fn current_key(mut self, key: impl Into<String>) -> Self {
        self.0.current_key = Some(key.into());
        self
    }

    /// Fix the upper bound to a finite positive value covering all observations.
    pub fn maximum(mut self, value: f64) -> Self {
        self.0.maximum = Some(value);
        self
    }

    /// Add leading scale labels at strictly increasing values within the domain.
    pub fn value_ticks(mut self, ticks: &'a [f64]) -> Self {
        self.0.value_ticks = ticks;
        self
    }

    /// Override the value formatter for scale labels only.
    pub fn format_tick(mut self, format: impl Fn(f64) -> String + 'a) -> Self {
        self.0.format_tick = Some(Box::new(format));
        self
    }

    /// Format measurements and, by default, scale labels.
    pub fn format_value(mut self, format: impl Fn(f64) -> String + 'a) -> Self {
        self.0.format_value = Box::new(format);
        self
    }

    /// Supply the full accessible phrase for an interval, including its unit
    /// or missing status. The formatter receives the full label and raw value.
    pub fn format_accessible(mut self, format: impl Fn(&str, Option<f64>) -> String + 'a) -> Self {
        self.0.format_accessible = Some(Box::new(format));
        self
    }

    /// Localize the readout for an interval without a measurement.
    pub fn missing_text(mut self, text: impl Into<String>) -> Self {
        self.0.missing_text = text.into();
        self
    }

    /// Localize the message for an empty slice.
    pub fn empty_text(mut self, text: impl Into<String>) -> Self {
        self.0.empty_text = text.into();
        self
    }

    /// Override the stroke and marker. The area retains its container color.
    pub fn color(mut self, color: Color) -> Self {
        self.0.color = Some(color);
        self
    }

    /// Set the positive data height in dp, excluding marker and label clearance.
    pub fn plot_height(mut self, height: f32) -> Self {
        self.0.plot_height = height;
        self
    }

    /// Turn inspection on or off independently of the application action.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.0.enabled = enabled;
        self
    }

    /// Insert an application-owned control beside the title.
    pub fn header_action(mut self, action: El) -> Self {
        self.0.header_action = Some(action);
        self
    }

    /// Build in the current theme. Validation errors leave the previous frame intact.
    pub fn view_with_state<S: 'static>(
        self,
        cx: &mut Cx<S>,
        state: &TrendChartState,
    ) -> Result<El, TrendChartError> {
        self.0.view(cx, &state.0, true)
    }
}
