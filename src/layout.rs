// Copyright 2026 The Android Open Source Project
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

//! Shared layout values from AndroidX Material3 1.6.0-alpha03,
//! commit `eb1a68925b0b9759246783c594a7533e600dbc8c`.
//!
//! Measurement values follow `MeasurementTokens.kt` (41.1.19). The measured
//! minimum-size adapter follows `InteractiveComponentSize.kt`.
//!
//! Rune's flex layout does not expose Compose's measure-policy or custom
//! alignment-line APIs. The measured-child adapter below places explicit pixel
//! geometry; it does not implement Compose's parent constraint coercion. Use
//! Rune's native min/max sizing and alignment for ordinary flex layout.

use rune::{Cx, El};

/// `LocalMinimumInteractiveComponentSize` from `InteractiveComponentSize.kt`.
///
/// Reserve at least this much layout space in both dimensions around an
/// interactive element, keeping smaller visuals centered. This value does not
/// enlarge hit testing by itself. Accessible hit targets belong to the input
/// implementation's independent policy (48 by 48 dp by default in Compose).
pub const MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP: f32 = 48.0;

/// Scoped layout reservation corresponding to `LocalMinimumInteractiveComponentSize`.
///
/// Keep a `Provided<MinimumInteractiveComponentSize>` in application state and
/// install it with `Cx::provide`. The nearest scope wins; theme boundaries leave
/// it intact. Disabling this reservation does not disable accessible hit targets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MinimumInteractiveComponentSize(f32);

impl Default for MinimumInteractiveComponentSize {
    fn default() -> Self {
        Self(MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP)
    }
}

impl MinimumInteractiveComponentSize {
    /// Equivalent to zero or unspecified dp in Compose's layout modifier.
    pub const DISABLED: Self = Self(0.0);

    /// Negative sizes coerce to zero as in Compose. Numeric inputs must be finite;
    /// use [`Self::DISABLED`] for an unspecified size instead of a NaN sentinel.
    pub fn from_dp(size_dp: f32) -> Option<Self> {
        size_dp.is_finite().then(|| Self(size_dp.max(0.0)))
    }

    pub fn current<S: 'static>(cx: &Cx<S>) -> Self {
        cx.provided::<Self>()
            .map(|value| *value)
            .unwrap_or_default()
    }

    pub const fn dp(self) -> f32 {
        self.0
    }

    /// The centered visual's top-left offset inside the space reserved by
    /// [`Self::reserve_dp`], in logical dp. Hit testing remains independent.
    pub fn content_offset_dp(self, width_dp: f32, height_dp: f32) -> (f32, f32) {
        let size_dp = self.reserve_dp(width_dp, height_dp);
        ((size_dp.0 - width_dp) * 0.5, (size_dp.1 - height_dp) * 0.5)
    }

    /// Measures an attached minimum-size reservation around a child that has
    /// already been measured under its incoming constraints. The result can
    /// exceed those constraints, as in `InteractiveComponentSize.kt`.
    ///
    /// The minimum dp and centered placement round to pixels before publication.
    /// The physical left/top alignment lines describe the visual body's inset,
    /// not the parent's constraint-coerced size or an expanded input target.
    /// Rune cannot publish or propagate these custom alignment lines.
    ///
    /// Returns `None` for negative child sizes, invalid density, or an
    /// unrepresentable minimum pixel size. Disabled enforcement returns no active
    /// lines; this stateless helper does not retain Compose's alignment-line cache.
    pub fn layout_px(
        self,
        width_px: i32,
        height_px: i32,
        density: f32,
    ) -> Option<InteractiveComponentLayout> {
        if width_px < 0 || height_px < 0 || !density.is_finite() || density <= 0.0 {
            return None;
        }
        let min_px = self.0 * density;
        if !min_px.is_finite() || f64::from(min_px) > f64::from(i32::MAX) {
            return None;
        }
        let min_px = min_px.round() as i32;
        let (width, height) = (width_px.max(min_px), height_px.max(min_px));
        let centered = |outer: i32, inner: i32| round_to_int((outer - inner) as f32 * 0.5);
        let offset = (centered(width, width_px), centered(height, height_px));
        let enforce_lines = self.0 > 0.0;
        Some(InteractiveComponentLayout {
            size_px: (width, height),
            visual_offset_px: offset,
            left_alignment_line_px: enforce_lines.then_some(offset.0),
            top_alignment_line_px: enforce_lines.then_some(offset.1),
        })
    }

    /// Wraps an already measured visual in its minimum-size layout reservation.
    /// Pass the child's measured pixel size and pixels per Rune logical unit
    /// (normally `cx.env().scale`). The visual's root box is sized and positioned
    /// explicitly; root margins are removed and min/max sizes match the supplied
    /// measurement. Put parent-facing margins, keys and constraints on the returned
    /// wrapper. Do not combine this with live sizing or `aspect_fit` on the visual.
    ///
    /// The parent must allow the reserved size. Rune does not provide Compose's
    /// distinction between actual measurement and the constrained size seen by a
    /// parent. Custom alignment lines remain available through [`Self::layout_px`]
    /// for manual parent placement, but cannot be attached to a Rune element.
    ///
    /// The wrapper has no input handlers: existing handlers remain on the visual.
    /// Accessible target expansion and press-to-scroll handoff belong to input.
    pub fn wrap_measured(
        self,
        visual: El,
        width_px: i32,
        height_px: i32,
        density: f32,
    ) -> Option<El> {
        let layout = self.layout_px(width_px, height_px, density)?;
        if self.0 == 0.0 {
            return Some(visual);
        }
        let width = width_px as f32 / density;
        let height = height_px as f32 / density;
        let reserved_width = layout.size_px.0 as f32 / density;
        let reserved_height = layout.size_px.1 as f32 / density;
        let x = layout.visual_offset_px.0 as f32 / density;
        let y = layout.visual_offset_px.1 as f32 / density;
        if ![width, height, reserved_width, reserved_height, x, y]
            .iter()
            .all(|value| value.is_finite())
        {
            return None;
        }
        Some(
            rune::el().size(reserved_width, reserved_height).child(
                visual
                    .size(width, height)
                    .min_w(width)
                    .max_w(width)
                    .min_h(height)
                    .max_h(height)
                    .mx(0.0)
                    .my(0.0)
                    .absolute(x, y)
                    .unmirrored(),
            ),
        )
    }

    /// Reserves space around already measured visuals, in logical dp. The
    /// component centers the visuals within the result; pixel rounding and layout
    /// constraints belong to its layout implementation. This does not change input.
    pub fn reserve_dp(self, width_dp: f32, height_dp: f32) -> (f32, f32) {
        assert!(width_dp.is_finite() && width_dp >= 0.0);
        assert!(height_dp.is_finite() && height_dp >= 0.0);
        (width_dp.max(self.0), height_dp.max(self.0))
    }
}

/// Pixel geometry returned by [`MinimumInteractiveComponentSize::layout_px`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InteractiveComponentLayout {
    /// Actual reservation before any parent coercion.
    pub size_px: (i32, i32),
    /// Physical placement within the reservation; do not mirror again in RTL.
    pub visual_offset_px: (i32, i32),
    /// Alignment line from the reserved left edge to the original visual left.
    pub left_alignment_line_px: Option<i32>,
    /// Alignment line from the reserved top edge to the original visual top.
    pub top_alignment_line_px: Option<i32>,
}

fn round_to_int(value: f32) -> i32 {
    assert!(value.is_finite());
    if value >= i32::MAX as f32 {
        i32::MAX
    } else if value <= i32::MIN as f32 {
        i32::MIN
    } else {
        (value + 0.5).floor() as i32
    }
}

/// The complete shared spacing scale in the pinned `MeasurementTokens.kt`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MeasurementToken {
    Space0,
    Space25,
    Space50,
    Space75,
    Space100,
    Space125,
    Space150,
    Space175,
    Space200,
    Space250,
    Space300,
    Space400,
    Space450,
    Space500,
    Space600,
    Space700,
    Space800,
    Space900,
}

impl MeasurementToken {
    pub const ALL: [Self; 18] = [
        Self::Space0,
        Self::Space25,
        Self::Space50,
        Self::Space75,
        Self::Space100,
        Self::Space125,
        Self::Space150,
        Self::Space175,
        Self::Space200,
        Self::Space250,
        Self::Space300,
        Self::Space400,
        Self::Space450,
        Self::Space500,
        Self::Space600,
        Self::Space700,
        Self::Space800,
        Self::Space900,
    ];

    pub const fn dp(self) -> f32 {
        match self {
            Self::Space0 => 0.0,
            Self::Space25 => 2.0,
            Self::Space50 => 4.0,
            Self::Space75 => 6.0,
            Self::Space100 => 8.0,
            Self::Space125 => 10.0,
            Self::Space150 => 12.0,
            Self::Space175 => 14.0,
            Self::Space200 => 16.0,
            Self::Space250 => 20.0,
            Self::Space300 => 24.0,
            Self::Space400 => 32.0,
            Self::Space450 => 36.0,
            Self::Space500 => 40.0,
            Self::Space600 => 48.0,
            Self::Space700 => 56.0,
            Self::Space800 => 64.0,
            Self::Space900 => 72.0,
        }
    }
}
