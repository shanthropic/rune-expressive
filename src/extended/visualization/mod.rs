// SPDX-License-Identifier: Apache-2.0

//! Shared layouts, drawing and presentation for the Extended data views.

pub mod cartesian;
mod frame;
mod geometry;
pub mod motion;
pub mod paint;

pub use frame::{Host, View};
pub use geometry::{Bands, Cells};

/// A stable identifier and a localized label for a chart interval or grid axis.
/// Keys must be unique within an axis, even when labels repeat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChartLabel {
    pub(super) key: String,
    pub(super) label: String,
    pub(super) short: Option<String>,
}

impl ChartLabel {
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            short: None,
        }
    }

    /// Use an abbreviated axis label while retaining the full inspection label.
    pub fn short_label(mut self, label: impl Into<String>) -> Self {
        self.short = Some(label.into());
        self
    }

    pub(super) fn valid(&self) -> bool {
        !self.key.trim().is_empty()
            && !self.label.trim().is_empty()
            && self.short.as_ref().is_none_or(|s| !s.trim().is_empty())
    }

    pub(super) fn display(&self) -> &str {
        self.short.as_deref().unwrap_or(&self.label)
    }
}

/// One interval on the equally spaced axis shared by column and trend charts.
#[derive(Clone, Debug, PartialEq)]
pub struct ChartPoint {
    pub(super) label: ChartLabel,
    pub(super) value: Option<f64>,
}

impl ChartPoint {
    /// Measurements must be finite and nonnegative. Zero is a measured value.
    pub fn new(key: impl Into<String>, label: impl Into<String>, value: f64) -> Self {
        Self {
            label: ChartLabel::new(key, label),
            value: Some(value),
        }
    }

    /// Reserve a labeled interval with no observation. A trend breaks here.
    pub fn missing(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            label: ChartLabel::new(key, label),
            value: None,
        }
    }

    /// Abbreviate only the axis label.
    pub fn short_label(mut self, label: impl Into<String>) -> Self {
        self.label = self.label.short_label(label);
        self
    }
}
