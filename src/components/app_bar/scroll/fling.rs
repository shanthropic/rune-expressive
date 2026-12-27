// Copyright 2020 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! The position half of Compose's `SplineBasedDecay.kt` and `FlingCalculator.kt`.
//! App bars start a fresh, zero-velocity snap after the decay. Rune has no
//! nested-fling continuation to receive AndroidX's remaining velocity.

use std::time::Duration;

const INFLECTION: f32 = 0.35;
const SAMPLES: usize = 100;
const POSITIONS: [f32; SAMPLES + 1] = {
    let mut table = [1.0; SAMPLES + 1];
    let mut low = 0.0;
    let mut i = 0;
    while i < SAMPLES {
        let t = i as f32 / SAMPLES as f32;
        let mut high = 1.0;
        loop {
            let x = low + (high - low) / 2.0;
            let c = 3.0 * x * (1.0 - x);
            let time =
                c * ((1.0 - x) * (0.5 * INFLECTION) + x * (1.0 - (1.0 - INFLECTION))) + x * x * x;
            if (time - t).abs() < 1e-5 {
                table[i] = c * ((1.0 - x) * 0.5 + x) + x * x * x;
                break;
            }
            if time > t {
                high = x;
            } else {
                low = x;
            }
        }
        i += 1;
    }
    table
};

#[derive(Clone, Copy)]
pub(super) struct Fling {
    start: Option<Duration>,
    millis: u64,
    distance_px: f32,
    last_px: f32,
}

impl Fling {
    pub(super) fn new(velocity_px: f32, scale: f32) -> Option<Self> {
        // Rune has no ViewConfiguration.getScrollFriction(); use Android's
        // platform value of 0.015, and the window's pixels per point for density.
        let friction = f64::from(0.015 * (9.80665 * 39.37 * scale * 160.0 * 0.84));
        let rate = f64::from((0.78_f64.ln() / 0.9_f64.ln()) as f32);
        let deceleration = (f64::from(INFLECTION * velocity_px.abs()) / friction).ln();
        let seconds = (deceleration / (rate - 1.0)).exp();
        let distance_px = (friction * (rate / (rate - 1.0) * deceleration).exp()) as f32;
        if !distance_px.is_finite() || !seconds.is_finite() || seconds * 1e9 >= i64::MAX as f64 {
            return None;
        }
        Some(Self {
            start: None,
            // The pinned animation-core defaults to whole milliseconds.
            millis: (seconds * 1e9) as u64 / 1_000_000,
            distance_px: distance_px.copysign(velocity_px),
            last_px: 0.0,
        })
    }

    pub(super) fn step(&mut self, now: Duration) -> (f32, bool) {
        let ms = now
            .saturating_sub(*self.start.get_or_insert(now))
            .as_millis();
        let done = ms >= u128::from(self.millis);
        let t = if done {
            1.0
        } else {
            (ms as f64 / self.millis as f64) as f32
        };
        let index = (t * SAMPLES as f32) as usize;
        let position = if index < SAMPLES {
            let lo = index as f32 / SAMPLES as f32;
            let hi = (index + 1) as f32 / SAMPLES as f32;
            let slope = (POSITIONS[index + 1] - POSITIONS[index]) / (hi - lo);
            self.distance_px * (POSITIONS[index] + (t - lo) * slope)
        } else {
            self.distance_px
        };
        let delta = position - self.last_px;
        self.last_px = position;
        (delta, done)
    }
}
