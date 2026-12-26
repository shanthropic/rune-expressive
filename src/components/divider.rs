// Copyright 2022 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Horizontal and vertical dividers from AndroidX Material3 1.6.0-alpha03,
//! `Divider.kt` and `DividerTokens.kt` (41.1.19).
//!
//! Give the parent a bounded width for a horizontal divider or a bounded height
//! for a vertical one. For insets, apply padding to the parent. Rune resolves
//! the line length as a percentage and the divider has no intrinsic length.
//!
//! Rune drops zero-width strokes. A hairline therefore paints one device pixel
//! from the top or leading edge of a zero-thickness box. Clipping the box or
//! covering it with the next sibling can hide the line.

use rune::{Color, Cx, El, Shape, Spring, el, shape::LineCap};

use crate::theme::ThemeValues;

/// Shared defaults for both divider orientations.
pub struct DividerDefaults;

impl DividerDefaults {
    /// Default line thickness in dp.
    pub const THICKNESS_DP: f32 = 1.0;

    /// The current theme's `outline_variant` color.
    pub fn color<S: 'static>(cx: &Cx<S>) -> Color {
        ThemeValues::current(cx).color_scheme.outline_variant
    }
}

macro_rules! divider {
    ($(#[$meta:meta])* $name:ident, $axis:ident) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug)]
        pub struct $name {
            thickness: f32,
            color: Option<Color>,
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }

        impl $name {
            /// Creates a divider using [`DividerDefaults`].
            pub const fn new() -> Self {
                Self {
                    thickness: DividerDefaults::THICKNESS_DP,
                    color: None,
                }
            }

            /// Sets the thickness in dp. Zero draws a one-device-pixel hairline
            /// without reserving space. Negative or non-finite widths use 1 dp.
            pub const fn thickness(mut self, dp: f32) -> Self {
                self.thickness = dp;
                self
            }

            /// Overrides the theme color, including its alpha.
            pub const fn color(mut self, color: Color) -> Self {
                self.color = Some(color);
                self
            }

            /// Builds a decorative line with no input or accessibility target.
            pub fn view<S: 'static>(self, cx: &Cx<S>) -> El {
                let color = self.color.unwrap_or_else(|| DividerDefaults::color(cx));
                Axis::$axis.view(self.thickness, color, cx.env().scale)
            }
        }
    };
}

divider!(
    /// A horizontal divider spanning its parent's width.
    HorizontalDivider, Horizontal
);
divider!(
    /// A vertical divider spanning its parent's height.
    VerticalDivider, Vertical
);

#[derive(Clone, Copy)]
enum Axis {
    Horizontal,
    Vertical,
}

impl Axis {
    fn sized(self, dp: f32) -> El {
        match self {
            Self::Horizontal => el().w_full().h(dp),
            Self::Vertical => el().h_full().w(dp),
        }
    }

    fn view(self, thickness: f32, color: Color, scale: f32) -> El {
        let scale = if scale > 0.0 && scale.is_finite() && scale.recip().is_finite() {
            scale
        } else {
            1.0
        };
        let thickness = if thickness >= 0.0 && (thickness * scale).is_finite() {
            thickness
        } else {
            DividerDefaults::THICKNESS_DP
        };
        // Compose rounds the layout dimension, but draws the unrounded stroke.
        let pixels = thickness * scale;
        let rounded = pixels.round();
        let slot = self
            .sized(rounded / scale)
            .motion(Spring::NONE)
            .inert()
            .a11y_hidden();
        if rounded == 0.0 {
            let child = self.sized(scale.recip()).absolute(0.0, 0.0);
            slot.child(if thickness == 0.0 {
                child.fill(color)
            } else {
                self.stroke(child, thickness, color)
            })
        } else if pixels == rounded {
            // A whole-pixel butt-capped line exactly covers its slot.
            slot.fill(color)
        } else {
            self.stroke(slot, thickness, color)
        }
    }

    fn stroke(self, line: El, thickness: f32, color: Color) -> El {
        line.shape_with(move |[w, h], _| {
            let mid = thickness * 0.5;
            let (start, end) = match self {
                Self::Horizontal => ([0.0, mid], [w, mid]),
                Self::Vertical => ([mid, 0.0], [mid, h]),
            };
            Shape::new().segment(start, end, thickness, LineCap::Butt, color)
        })
    }
}
