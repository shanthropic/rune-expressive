// Copyright 2021, 2022, 2024, 2025 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! `FlexibleBottomAppBar` in `AppBar.kt`, AndroidX Material3 1.6.0-alpha03.
//! Geometry comes from `DockedToolbarTokens` (41.1.19), elevation from
//! `AppBarTokens` and the surface color and shape from `BottomAppBarTokens`.

use rune::{Anim, Color, Cx, Direction, El, TxHandler, col, el, row};

use super::{BottomAppBarState, rounded};
use crate::{LayoutDirection, MeasurementToken, SurfaceScope, ThemeValues};

/// Placement along the logical horizontal axis of a flexible bottom app bar.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum BottomAppBarArrangement {
    #[default]
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
    /// A centered group with a gap in dp. When space is tight Rune flex
    /// distributes the shortfall among gaps and any shrinkable children.
    /// Keep the action targets at their minimum size and limit their count.
    Fixed(f32),
}

impl BottomAppBarArrangement {
    fn arrange(self, bar: El, actions: impl IntoIterator<Item = El>) -> El {
        match self {
            Self::SpaceBetween => bar.justify_between().children(actions),
            Self::SpaceAround => bar.justify_around().children(actions),
            Self::SpaceEvenly => bar.justify_evenly().children(actions),
            Self::Fixed(gap) => {
                let mut bar = bar.justify_center();
                for (index, action) in actions.into_iter().enumerate() {
                    if index > 0 && gap.is_finite() && gap > 0.0 {
                        bar = bar.child(el().w(gap).shrink());
                    }
                    bar = bar.child(action);
                }
                bar
            }
        }
    }
}

/// Defaults for [`FlexibleBottomAppBar`].
pub struct BottomAppBarDefaults;

impl BottomAppBarDefaults {
    pub const FLEXIBLE_HEIGHT_DP: f32 = 64.0;
    pub const FLEXIBLE_HORIZONTAL_PADDING_DP: f32 = MeasurementToken::Space200.dp();
    pub const FLEXIBLE_CONTENT_PADDING_DP: [f32; 4] = [
        Self::FLEXIBLE_HORIZONTAL_PADDING_DP,
        0.0,
        Self::FLEXIBLE_HORIZONTAL_PADDING_DP,
        0.0,
    ];
    pub const FLEXIBLE_FIXED_ARRANGEMENT: BottomAppBarArrangement =
        BottomAppBarArrangement::Fixed(32.0);

    /// Physical `[top, right, bottom, left]` insets, excluding the top edge.
    pub fn window_insets<S: 'static>(cx: &Cx<S>) -> [f32; 4] {
        let [_, right, bottom, left] = cx.safe_area();
        [0.0, right, bottom, left]
    }

    pub fn container_color<S: 'static>(cx: &Cx<S>) -> Color {
        ThemeValues::current(cx).color_scheme.surface_container
    }
}

/// A full-width surface for a row of actions at the bottom edge of a window.
///
/// Build the actions inside [`Self::view`] so that they inherit the surface's
/// content color and accumulated tonal elevation. Put the bar after the growing
/// content in a column. The caller decides which actions fit the available width.
#[derive(Clone)]
pub struct FlexibleBottomAppBar {
    container: Option<Color>,
    content: Option<Color>,
    height: f32,
    padding: [f32; 4],
    insets: Option<[f32; 4]>,
    arrangement: BottomAppBarArrangement,
    scroll: Option<BottomAppBarState>,
}

impl Default for FlexibleBottomAppBar {
    fn default() -> Self {
        Self::new()
    }
}

impl FlexibleBottomAppBar {
    pub const fn new() -> Self {
        Self {
            container: None,
            content: None,
            height: BottomAppBarDefaults::FLEXIBLE_HEIGHT_DP,
            padding: BottomAppBarDefaults::FLEXIBLE_CONTENT_PADDING_DP,
            insets: None,
            arrangement: BottomAppBarArrangement::SpaceBetween,
            scroll: None,
        }
    }

    pub fn container_color(mut self, color: Color) -> Self {
        self.container = Some(color);
        self
    }

    pub fn content_color(mut self, color: Color) -> Self {
        self.content = Some(color);
        self
    }

    /// Height in dp before window insets. Invalid heights restore the default.
    pub fn expanded_height(mut self, dp: f32) -> Self {
        self.height = if dp.is_finite() && dp > 0.0 {
            dp
        } else {
            BottomAppBarDefaults::FLEXIBLE_HEIGHT_DP
        };
        self
    }

    /// Logical `[start, top, end, bottom]` padding in dp inside the bar.
    pub fn content_padding(mut self, padding: [f32; 4]) -> Self {
        self.padding = padding;
        self
    }

    /// Physical `[top, right, bottom, left]` insets in Rune's `Cx::safe_area`
    /// order. Defaults to the horizontal and bottom safe area. Pass `[0.0; 4]`
    /// when the parent already accounts for system bars.
    pub fn window_insets(mut self, insets: [f32; 4]) -> Self {
        self.insets = Some(insets);
        self
    }

    pub fn horizontal_arrangement(mut self, arrangement: BottomAppBarArrangement) -> Self {
        self.arrangement = arrangement;
        self
    }

    /// Attach an exit-always controller. Rune exposes system screen-reader
    /// activity as a proxy for Android touch exploration. Where the host lacks
    /// detection (including the web), omit the controller for reader mode.
    pub fn scroll_behavior(mut self, state: &BottomAppBarState) -> Self {
        self.scroll = Some(state.clone());
        self
    }

    /// Retain `scope` for the lifetime of the bar. `build` returns the actions
    /// in logical order; Rune preserves that order for keyboard traversal.
    pub fn view<S: 'static, I: IntoIterator<Item = El>>(
        self,
        cx: &mut Cx<S>,
        scope: &SurfaceScope,
        build: impl FnOnce(&mut Cx<S>) -> I,
    ) -> El {
        let container = self
            .container
            .unwrap_or_else(|| BottomAppBarDefaults::container_color(cx));
        let scale = cx.env().scale;
        let dp = |v: f32| rounded(v, scale);
        let [top, right, bottom, left] = self
            .insets
            .unwrap_or_else(|| BottomAppBarDefaults::window_insets(cx))
            .map(dp);
        let height = dp(dp(self.height) + top + bottom);
        let scroll = self.scroll.filter(|_| !cx.system_screen_reader());
        let visible = scroll.as_ref().map_or(height, |state| {
            state.sync(cx, height);
            dp(height + state.height_offset()).min(height)
        });
        let [start, above, end, below] = self.padding.map(dp);
        let mut actions = row()
            .w_full()
            .h(dp(self.height))
            .items_center()
            .pl(start)
            .pt(above)
            .pr(end)
            .pb(below)
            // Pin the row inside the physical safe area. Its own contents
            // and padding still follow the inherited logical direction.
            .unmirrored();
        if let Some(direction) = cx.provided::<LayoutDirection>() {
            actions = actions.dir(match *direction {
                LayoutDirection::Ltr => Direction::Ltr,
                LayoutDirection::Rtl => Direction::Rtl,
            });
        }
        let bar = scope.provide(cx, container, self.content, 0.0, |cx, color| {
            let mut content = col()
                .w_full()
                .h(height)
                .shrink_by(0.0)
                .pl(left)
                .pt(top)
                .pr(right)
                .pb(bottom)
                .child(self.arrangement.arrange(actions, build(cx)));
            if visible == 0.0 {
                // Hide controls without cancelling a drag at the boundary.
                content = content.inert().a11y_hidden();
            }
            // Keep the full-height row at the top of the shrinking allocation
            // so the actions move off screen together without being resized.
            col()
                .role("toolbar")
                .frame_motion(Anim::INSTANT)
                .w_full()
                .h(visible)
                .shrink_by(0.0)
                .min_h(0.0)
                .fill(color)
                .clip_rounded(0.0)
                .a11y_clip()
                .hit()
                .on_hover_handler(TxHandler::any(|tx| tx.live_only()))
                .child(content)
        });
        match scroll {
            Some(state) => state.bind_drag(bar),
            None => bar,
        }
    }
}
