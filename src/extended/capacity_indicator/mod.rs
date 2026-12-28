// SPDX-License-Identifier: Apache-2.0

//! Exact counts against a fixed capacity, with a shared chip legend and selection.
//! Retain one [`CapacityIndicatorState`] per mounted indicator and call its
//! [`poll`](CapacityIndicatorState::poll) from the application poll hook.
//!
//! Plot picking uses the displayed rectangular bounds, including for custom
//! outlines. The legend uses [`crate::FilterChip`] and inherits its native
//! rounded-clip requirement for chip surfaces. The meter's numeric range uses
//! Rune's `f64`; its spoken value and the category labels use integer counts.
//! On WebAssembly, Rune exposes the read-only range as a `progressbar` because
//! its web accessibility mirror does not support `meter`.

mod geometry;
mod state;
mod view;

pub use state::CapacityIndicatorState;

use crate::extended::visualization::paint;
use crate::{ColorScheme, MeasurementToken as Space, MotionError, RippleError, Shape, Shapes};
use rune::{Color, El};
use std::collections::HashSet;
use std::fmt;

/// One category in logical fill order. A zero count still has a legend entry.
#[derive(Clone, Debug, PartialEq)]
pub struct CapacitySegment {
    key: String,
    label: String,
    count: u64,
    color: Option<Color>,
}

impl CapacitySegment {
    pub fn new(key: impl Into<String>, label: impl Into<String>, count: u64) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            count,
            color: None,
        }
    }

    /// Override this category and its swatch without shifting the accent cycle.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

/// Presentations of the same ordered categories, capacity and pinned selection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CapacityIndicatorLayout {
    /// Proportional spans from logical start to end.
    #[default]
    Linear,
    /// 128 equal cells, filled down each column from logical start.
    Grid,
}

/// Dimensions in logical dp and theme role mappings for both layouts.
pub struct CapacityIndicatorDefaults;

impl CapacityIndicatorDefaults {
    pub const LINEAR_HEIGHT_DP: f32 = Space::Space500.dp();
    pub const GAP_DP: f32 = Space::Space25.dp();
    pub const CHIP_GAP_DP: f32 = Space::Space75.dp();
    pub const GRID_COLUMNS: usize = 16;
    pub const GRID_ROWS: usize = 8;

    pub fn segment_color(scheme: &ColorScheme, index: usize) -> Color {
        paint::accent(scheme, index, None)
    }

    pub fn remainder_color(scheme: &ColorScheme) -> Color {
        scheme.outline_variant
    }

    /// Copy only the exterior sizes. The inner shape supplies the treatment.
    pub fn linear_shape(shapes: &Shapes, first: bool, last: bool) -> Shape {
        let mut shape = shapes.extra_small.clone();
        for (i, exterior) in [first, last, last, first].into_iter().enumerate() {
            if exterior {
                shape.corners[i].clone_from(&shapes.small.corners[i]);
            }
        }
        Shape::CornerBased(shape)
    }

    pub fn cell_shape(shapes: &Shapes) -> Shape {
        shapes.full.as_shape()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapacityIndicatorError {
    ZeroCapacity,
    CountOverflow,
    OverCapacity,
    InvalidLabel,
    DuplicateKey,
    InvalidGeometry,
    TextLayout,
    Chip(RippleError),
    Motion(MotionError),
}

impl From<MotionError> for CapacityIndicatorError {
    fn from(value: MotionError) -> Self {
        Self::Motion(value)
    }
}

impl From<RippleError> for CapacityIndicatorError {
    fn from(value: RippleError) -> Self {
        Self::Chip(value)
    }
}

impl fmt::Display for CapacityIndicatorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::ZeroCapacity => "capacity must be positive",
            Self::CountOverflow => "category counts overflow u64",
            Self::OverCapacity => "total usage exceeds capacity",
            Self::InvalidLabel => "title, labels and keys must be nonempty",
            Self::DuplicateKey => "category keys must be unique",
            Self::InvalidGeometry => "invalid capacity indicator geometry or color",
            Self::TextLayout => "could not measure capacity indicator text",
            Self::Chip(error) => return error.fmt(f),
            Self::Motion(error) => return error.fmt(f),
        })
    }
}

impl std::error::Error for CapacityIndicatorError {}

type Usage<'a> = Box<dyn Fn(u64, u64) -> String + 'a>;
type Category<'a> = Box<dyn Fn(&str, u64) -> String + 'a>;

/// A read-only usage meter with interactive category inspection. The unused
/// portion has no control. Hover or keyboard focus previews a category. Tapping
/// a segment focuses its chip. Activation pins the category; repeat to unpin.
/// Escape clears inspection while a legend chip has focus.
pub struct CapacityIndicator<'a> {
    capacity: u64,
    segments: &'a [CapacitySegment],
    layout: CapacityIndicatorLayout,
    title: String,
    unit: String,
    enabled: bool,
    header_action: Option<El>,
    gap: f32,
    format_value: Box<dyn Fn(u64) -> String + 'a>,
    usage: Option<Usage<'a>>,
    category: Option<Category<'a>>,
    accessible_usage: Usage<'a>,
    accessible_category: Category<'a>,
}

impl<'a> CapacityIndicator<'a> {
    /// Start with a linear indicator. Supply a positive capacity and unique keys.
    pub fn new(capacity: u64, segments: &'a [CapacitySegment]) -> Self {
        Self {
            capacity,
            segments,
            layout: CapacityIndicatorLayout::Linear,
            title: "Capacity".into(),
            unit: String::new(),
            enabled: true,
            header_action: None,
            gap: CapacityIndicatorDefaults::GAP_DP,
            format_value: Box::new(|value| value.to_string()),
            usage: None,
            category: None,
            accessible_usage: Box::new(|used, capacity| format!("{used} of {capacity}")),
            accessible_category: Box::new(|label, value| format!("{label}: {value}")),
        }
    }

    pub fn layout(mut self, layout: CapacityIndicatorLayout) -> Self {
        self.layout = layout;
        self
    }

    /// Visible heading and accessible meter name.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Suffix for the headline and spoken phrases, including custom phrases.
    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = unit.into();
        self
    }

    /// Disable inspection independently of the application-owned header action.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn header_action(mut self, action: El) -> Self {
        self.header_action = Some(action);
        self
    }

    /// Preferred spacing between adjacent spans or cells in logical dp.
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    /// Format numbers in the default visible headline and legend. Spoken counts
    /// stay exact even if this formatter abbreviates values.
    pub fn format_value(mut self, format: impl Fn(u64) -> String + 'a) -> Self {
        self.format_value = Box::new(format);
        self
    }

    /// Replace the visible “used of capacity” phrase, before the unit.
    pub fn format_usage(mut self, format: impl Fn(u64, u64) -> String + 'a) -> Self {
        self.usage = Some(Box::new(format));
        self
    }

    /// Replace the chip and inspection phrase using the label and count.
    pub fn format_segment(mut self, format: impl Fn(&str, u64) -> String + 'a) -> Self {
        self.category = Some(Box::new(format));
        self
    }

    /// Localize the meter value. Include both exact counts, before the unit.
    pub fn format_accessible_usage(mut self, format: impl Fn(u64, u64) -> String + 'a) -> Self {
        self.accessible_usage = Box::new(format);
        self
    }

    /// Localize the chip name. Include the label and exact count, before the unit.
    pub fn format_accessible_segment(mut self, format: impl Fn(&str, u64) -> String + 'a) -> Self {
        self.accessible_category = Box::new(format);
        self
    }

    fn boundaries(&self) -> Result<Vec<u64>, CapacityIndicatorError> {
        use CapacityIndicatorError::*;
        if self.capacity == 0 {
            return Err(ZeroCapacity);
        }
        if self.title.trim().is_empty() {
            return Err(InvalidLabel);
        }
        let mut keys = HashSet::new();
        let mut ends = Vec::with_capacity(self.segments.len());
        let mut total = 0_u64;
        for segment in self.segments {
            if segment.key.trim().is_empty() || segment.label.trim().is_empty() {
                return Err(InvalidLabel);
            }
            if !keys.insert(&segment.key) {
                return Err(DuplicateKey);
            }
            total = total.checked_add(segment.count).ok_or(CountOverflow)?;
            ends.push(total);
        }
        if total > self.capacity {
            return Err(OverCapacity);
        }
        Ok(ends)
    }
}
