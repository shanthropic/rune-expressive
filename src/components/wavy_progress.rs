// Copyright 2024-2025 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Material 3 Expressive wavy progress indicators, Material3 1.6.0-alpha03,
//! token version 41.1.19.
//!
//! Retain each controller, build it with `view`, and call `poll` from the app
//! poll hook. Finite progress is clamped to `0..=1`; non-finite progress selects
//! indeterminate operation. Call `clear` when removing a controller.
//!
//! Rune exposes Butt, Round, and Square stroke caps; `Shape::stroke_with` uses
//! round polyline joints for Round caps and bevel joints for expanded Butt and
//! Square strokes. Translucent multi-segment polylines and Square-cap strokes
//! use Rune's non-overlapping stroke expansion, avoiding alpha accumulation at
//! joints. Rune provides `Path::length` and `Path::sample_at`,
//! but no documented contour extraction or reusable segment table. Arc-length
//! segmentation remains local so moving waves retain every flattened vertex
//! without repeatedly scanning or resampling the complete contour.
//! Stroke widths must be finite and positive; Rune cannot paint zero-width
//! hairlines, so both indicators reject them instead of silently omitting paint.
//! Rune cannot inflate just the semantics bounds vertically by 10 dp; callers
//! can reserve additional layout space around the visual instead.

use std::fmt;

use rune::shape::LineCap;
use rune::{El, Spring, el};

mod circular;
mod linear;

pub use circular::CircularWavyProgressIndicator;
pub use linear::LinearWavyProgressIndicator;

fn progress_bar(size: [f32; 2], progress: f32, visual: El, running: bool) -> El {
    // Rune can patch live shapes in place only when they remain leaves. Keep
    // the wake observer beside the drawing, with range semantics on the owner.
    let visual = visual
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .motion(Spring::NONE)
        .inert()
        .a11y_hidden();
    let mut root = el()
        .size(size[0], size[1])
        .motion(Spring::NONE)
        .role("progressbar")
        .range_value(f64::from(progress), 0.0, 1.0)
        .child(visual);
    if running {
        root = root.child(crate::motion::poll_after_build());
    }
    root
}

/// Width and cap of an active or track stroke, in logical dp.
/// Widths must be finite and strictly positive; hairlines are unsupported.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WavyProgressStroke {
    pub width: f32,
    pub cap: LineCap,
}

impl Default for WavyProgressStroke {
    fn default() -> Self {
        Self {
            width: 4.0,
            cap: LineCap::Round,
        }
    }
}

/// Invalid indicator configuration or an unrepresentable animation sample.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProgressIndicatorError {
    InvalidGeometry,
    InvalidTime,
    UnrepresentableSample,
}

impl fmt::Display for ProgressIndicatorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidGeometry => {
                "indicator geometry must be finite and within supported bounds"
            }
            Self::InvalidTime => "invalid or backwards indicator animation time",
            Self::UnrepresentableSample => "indicator animation sample cannot be represented",
        })
    }
}

impl std::error::Error for ProgressIndicatorError {}

/// Default amplitude target: no wave near the beginning and end of progress.
pub fn default_wavy_amplitude(progress: f32) -> f32 {
    if progress.is_finite() && (progress <= 0.1 || progress >= 0.95) {
        0.0
    } else {
        1.0
    }
}
