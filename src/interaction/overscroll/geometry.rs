// Copyright (C) 2010 The Android Open Source Project
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! Adapts `EdgeEffect.java`'s `dampStretchVector` (AOSP android-15.0.0_r1)
//! to Rune's touch and phased trackpad scrolling. Rune drives the entire return.

use std::f64::consts::E;

use rune::{Direction, ScrollPos, ScrollSource};

#[derive(Default)]
pub(super) struct Stretch {
    /// Physical child `live_offset` in points to cancel the excess scroll.
    pub(super) offset: [f32; 2],
    /// Damped stretch per axis, positive at the left or top, negative at the right or bottom.
    pub(super) intensity: [f32; 2],
}

/// Rune reports one source for the frame. Retain geometry even when no stretch
/// is visible, including across rebuilds that replace the scroll observer.
#[derive(Debug, Default)]
pub(super) struct History {
    previous: ScrollPos,
    bottom_slack: f32,
}

impl History {
    /// Use the presented extent while the viewport animates. Rune reports logical
    /// offsets before pixel snapping, so compensation can round slightly differently.
    pub(super) fn stretch(&mut self, pos: ScrollPos, axes: Option<[bool; 2]>) -> Stretch {
        let mut result = Stretch::default();
        for axis in 0..2 {
            // Rune can retain and report X after a keyed viewport becomes
            // vertical-only. Its painter no longer applies that translation.
            if axes.is_some_and(|enabled| !enabled[axis]) {
                continue;
            }
            let offset = pos.offset[axis];
            let max = pos.max[axis];
            let drawn = pos.drawn[axis];
            if !offset.is_finite()
                || !max.is_finite()
                || max < 0.0
                || !drawn.is_finite()
                || drawn <= 0.0
            {
                if axis == 1 {
                    *self = Self::default();
                }
                continue;
            }

            // A pan retains ownership if the range shrinks to zero. It can
            // even pass through zero and pull the other edge before release.
            let mut excess = offset - offset.clamp(0.0, max);
            if axis == 1 && axes.is_none() {
                excess = self.vertical_excess(pos, excess);
            }
            if excess == 0.0 {
                continue;
            }

            // Paint subtracts AxisScroll::shift(), which negates X in RTL.
            if axis == 0 && pos.direction == Direction::Rtl {
                excess = -excess;
            }
            result.offset[axis] = excess;
            result.intensity[axis] = damp(excess.abs(), drawn).copysign(-excess);
        }
        result
    }

    fn vertical_excess(&mut self, pos: ScrollPos, excess: f32) -> f32 {
        let old = std::mem::replace(&mut self.previous, pos);
        let old_excess = (old.offset[1] - old.max[1]).max(0.0);
        let grew = old.drawn[1] > 0.0 && pos.drawn[1] > old.drawn[1];
        let held = pos.offset[1] == old.offset[1]
            && (pos.max[1] == old.max[1]
                || pos.source == ScrollSource::None
                || (pos.max[1] < old.max[1] && !grew));
        // The source covers both axes. Horizontal movement can mask a
        // pinned stack gaining room or an already observed gap closing.
        let layout = matches!(pos.source, ScrollSource::None | ScrollSource::Programmatic)
            || (pos.offset[0] != old.offset[0] && (grew || excess <= self.bottom_slack));

        if held {
            // A rebuild or bounds change under a stationary finger preserves
            // both the gap and the last cause of vertical motion.
            self.previous.source = old.source;
        } else if layout && excess >= 0.0 {
            // Layout slack alone cannot move Y past the top. Preserve the
            // gap during a top pull even if X clamps in the same frame.
            if old_excess <= self.bottom_slack || excess <= self.bottom_slack {
                self.bottom_slack = excess;
            }
        } else if pos.source == ScrollSource::Direct
            && matches!(
                old.source,
                ScrollSource::Momentum | ScrollSource::EdgeReturn
            )
        {
            // Catching a coast folds any room inside the range into Rune's
            // offset. Within one pan the gap survives even crossing max.
            self.bottom_slack = self.bottom_slack.min(old_excess);
        }

        if excess > 0.0 {
            (excess - self.bottom_slack).max(0.0)
        } else {
            excess
        }
    }
}

fn damp(distance: f32, drawn: f32) -> f32 {
    // Estimate the raw pull as in Rune's runtime/scroll/touch.rs::inv_rubber_band.
    // Its 99% cap keeps the inverse finite even during a fling or edge return.
    const BAND: f64 = 300.0;
    let distance = f64::from(distance).min(0.99 * BAND);
    let pull = distance / (0.55 * (1.0 - distance / BAND));
    let q = (pull / f64::from(drawn)).min(1.0);

    // exp_m1 preserves the exponential contribution as the pull approaches zero.
    (0.016 * (q - (-q * E / 0.33).exp_m1())) as f32
}
