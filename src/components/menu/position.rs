// Copyright 2022, 2023, 2025 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Dropdown popup placement from AndroidX Material3 1.6.0-alpha03 `Menu.kt`,
//! `MenuDefaults.kt`, `ExposedDropdownMenu.kt` and `internal/MenuPosition.kt`.

use std::rc::Rc;

use crate::LayoutDirection;

const HORIZONTAL_MARGIN_DP: f32 = 8.0;
const VERTICAL_MARGIN_DP: f32 = 48.0;

/// Usable bounds in window coordinates. Custom candidates still see the full window.
#[derive(Clone, Copy)]
pub(super) struct MenuViewport {
    window: [f32; 2],
    start: [f32; 2],
    end: [f32; 2],
}

impl MenuViewport {
    pub(super) fn current<S: 'static>(cx: &rune::Cx<S>) -> Self {
        let (w, h) = cx.window_size();
        let [x, y, width, height] = cx.visible_viewport();
        let [top, right, bottom, left] = cx.safe_area();
        // Intersect in window coordinates: the visible band may already exclude
        // the keyboard or be panned away from the window origin.
        let bottom = bottom.max(cx.keyboard_inset());
        let start = [x.max(left).min(w), y.max(top).min(h)];
        let end = [
            (x + width).min(w - right).max(start[0]),
            (y + height).min(h - bottom).max(start[1]),
        ];
        Self {
            window: [w, h],
            start,
            end,
        }
    }

    pub(super) fn size(self) -> [f32; 2] {
        [self.end[0] - self.start[0], self.end[1] - self.start[1]]
    }

    // ExposedDropdownMenu.calculateMaxHeight reserves the anchor as well as the
    // keyboard. Limit to the larger side so a scrollable menu never covers the editor.
    pub(super) fn exposed_height(self, [_, top, _, height]: [f32; 4]) -> f32 {
        let start = self.start[1] + VERTICAL_MARGIN_DP;
        let end = self.end[1] - VERTICAL_MARGIN_DP;
        let above = top - start;
        let below = end - (top + height);
        above.max(below).min(end - start).max(0.0)
    }
}

/// Measured geometry for custom candidates, in whole device pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuPositionScope {
    /// `[x, y, width, height]` relative to the window's top left.
    pub anchor_bounds_px: [i32; 4],
    /// `[width, height]` of the window.
    pub window_size_px: [i32; 2],
    /// `[width, height]` of the popup viewport.
    pub menu_size_px: [i32; 2],
    pub layout_direction: LayoutDirection,
}

/// Preferred menu placement. Each axis falls back independently.
#[derive(Clone, Default)]
pub enum MenuAnchorPosition {
    /// Try above the anchor, then below.
    Above,
    /// Try below the anchor, then above.
    #[default]
    Below,
    /// Same candidates as `Start`, including in RTL, in the pinned implementation.
    Left,
    /// Same candidates as `End`, including in RTL, in the pinned implementation.
    Right,
    /// Try the anchor's logical start side, then its end side.
    Start,
    /// Try the anchor's logical end side, then its start side.
    End,
    /// Caller-supplied window coordinates, in order of preference.
    Custom {
        x_candidates: Rc<dyn Fn(MenuPositionScope) -> Vec<i32>>,
        y_candidates: Rc<dyn Fn(MenuPositionScope) -> Vec<i32>>,
    },
}

impl MenuAnchorPosition {
    /// Supply physical left and top coordinates in device pixels, before the
    /// provider's offset. An empty list places that axis at the start of the
    /// usable viewport (zero when resolving against the full window).
    pub fn custom(
        x_candidates: impl Fn(MenuPositionScope) -> Vec<i32> + 'static,
        y_candidates: impl Fn(MenuPositionScope) -> Vec<i32> + 'static,
    ) -> Self {
        Self::Custom {
            x_candidates: Rc::new(x_candidates),
            y_candidates: Rc::new(y_candidates),
        }
    }
}

/// Physical top-left position in logical window points and the popup's scale pivot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuPlacement {
    pub x: f32,
    pub y: f32,
    /// Fractions of the measured popup size for `El::origin`.
    pub origin: [f32; 2],
}

/// Places a dropdown below its anchor by default, with zero offset.
///
/// The popup intersects the visible viewport with safe-area and keyboard
/// insets. At non-default `Cx::zoom`, these insets can be inaccurate: Rune
/// reports them in unzoomed window points and exposes no zoom getter on `Cx`.
#[derive(Clone, Default)]
pub struct DropdownMenuPopupPositionProvider {
    pub anchor_position: MenuAnchorPosition,
    /// `[toward logical end, down]` in logical points.
    pub offset_dp: [f32; 2],
}

impl DropdownMenuPopupPositionProvider {
    pub fn new(anchor_position: MenuAnchorPosition) -> Self {
        Self {
            anchor_position,
            offset_dp: [0.0; 2],
        }
    }

    /// Shift each candidate before checking whether it fits. Positive `x_dp`
    /// shifts left in RTL and right in LTR.
    pub fn offset(mut self, x_dp: f32, y_dp: f32) -> Self {
        self.offset_dp = [x_dp, y_dp];
        self
    }

    /// Maximum viewport `[width, height]` in logical points after reserving
    /// 8 dp on each side and 48 dp above and below, before pixel rounding.
    pub fn max_size(&self, window: [f32; 2]) -> [f32; 2] {
        [
            (window[0] - 2.0 * HORIZONTAL_MARGIN_DP).max(0.0),
            (window[1] - 2.0 * VERTICAL_MARGIN_DP).max(0.0),
        ]
    }

    /// Resolve `anchor` (`[x, y, width, height]`), `window` and measured `menu`
    /// (`[width, height]`) in logical window points using `cx.env().scale`.
    /// Use `Cx::window_layout` to follow a scrolled anchor. Rune layout reads
    /// omit visual transforms; map transformed anchors to window points first.
    /// Apply the result in a window-sized parent with `El::absolute` and
    /// `El::unmirrored` so RTL layout keeps the calculated physical position.
    pub fn resolve(
        &self,
        anchor: [f32; 4],
        window: [f32; 2],
        menu: [f32; 2],
        direction: LayoutDirection,
        scale: f32,
    ) -> MenuPlacement {
        let viewport = MenuViewport {
            window,
            start: [0.0; 2],
            end: window,
        };
        self.resolve_in(anchor, viewport, menu, direction, scale, false)
    }

    pub(super) fn resolve_in(
        &self,
        anchor: [f32; 4],
        viewport: MenuViewport,
        menu: [f32; 2],
        direction: LayoutDirection,
        scale: f32,
        exposed: bool,
    ) -> MenuPlacement {
        use MenuAnchorPosition::*;

        let scale = match scale {
            s if s.is_finite() && s > 0.0 && s.recip().is_finite() => s,
            _ => 1.0,
        };
        // Compose rounds ties toward positive infinity, including negative offsets.
        let px = |dp: f32| (f64::from(dp * scale) + 0.5).floor() as i32;
        let size_px = |dp: f32| px(dp).max(0);
        let scope = MenuPositionScope {
            anchor_bounds_px: [
                px(anchor[0]),
                px(anchor[1]),
                size_px(anchor[2]),
                size_px(anchor[3]),
            ],
            window_size_px: viewport.window.map(size_px),
            menu_size_px: menu.map(size_px),
            layout_direction: direction,
        };
        // Widen before adding positions, sizes and offsets (including custom coordinates).
        let [left, top, width, height] = scope.anchor_bounds_px.map(i64::from);
        let [x0, y0] = viewport.start.map(size_px).map(i64::from);
        let [x1, y1] = viewport.end.map(size_px).map(i64::from);
        let [menu_w, menu_h] = scope.menu_size_px.map(i64::from);
        let rtl = direction == LayoutDirection::Rtl;
        let [dx, dy] = self.offset_dp.map(px).map(i64::from);
        let horizontal = Axis {
            start: x0,
            end: x1,
            menu: menu_w,
            // Exposed menus try logical start, end, then the viewport edge
            // against the full usable width, even for an edge-to-edge field.
            margin: if exposed {
                0
            } else {
                px(HORIZONTAL_MARGIN_DP).into()
            },
            offset: if rtl { -dx } else { dx },
        };
        let vertical = Axis {
            start: y0,
            end: y1,
            menu: menu_h,
            margin: px(VERTICAL_MARGIN_DP).into(),
            offset: dy,
        };
        let right = left + width;
        let bottom = top + height;
        let x_edge = horizontal.window_edge(left + width / 2);
        let y_edge = vertical.window_edge(top + height / 2);
        let (x, y) = match &self.anchor_position {
            Above | Below => {
                let [start, end] = if rtl {
                    [right - menu_w, left]
                } else {
                    [left, right - menu_w]
                };
                let above = top - menu_h;
                let [first, second] = if matches!(self.anchor_position, Above) {
                    [above, bottom]
                } else {
                    [bottom, above]
                };
                let center_to_top = top - (menu_h + 1) / 2;
                (
                    horizontal.choose([start, end, x_edge]),
                    vertical.choose([first, second, center_to_top, y_edge]),
                )
            }
            Left | Right | Start | End => {
                let start_first = matches!(self.anchor_position, Left | Start);
                let [first, second] = if start_first != rtl {
                    [left - menu_w, right]
                } else {
                    [right, left - menu_w]
                };
                (
                    horizontal.choose([first, second, x_edge]),
                    vertical.choose([top, bottom - menu_h, y_edge]),
                )
            }
            Custom {
                x_candidates,
                y_candidates,
            } => (
                horizontal.choose(x_candidates(scope).into_iter().map(i64::from)),
                vertical.choose(y_candidates(scope).into_iter().map(i64::from)),
            ),
        };
        MenuPlacement {
            x: x as f32 / scale,
            y: y as f32 / scale,
            origin: [pivot(left, right, x, menu_w), pivot(top, bottom, y, menu_h)],
        }
    }
}

struct Axis {
    start: i64,
    end: i64,
    menu: i64,
    margin: i64,
    offset: i64,
}

impl Axis {
    fn window_edge(&self, anchor_center: i64) -> i64 {
        if anchor_center < self.start.midpoint(self.end) {
            self.start
        } else {
            self.end - self.menu
        }
    }

    fn choose(&self, candidates: impl IntoIterator<Item = i64>) -> i64 {
        let min = self.start + self.margin;
        let max = self.end - self.menu - self.margin;
        let mut last = None;
        for candidate in candidates {
            let position = candidate + self.offset;
            if (min..=max).contains(&position) {
                return position;
            }
            last = Some(position);
        }
        match last {
            None => self.start,
            // Center in the usable span, rounding half-pixels up even for oversize menus.
            Some(_) if max <= min => (min + max + 1).div_euclid(2),
            Some(position) => position.clamp(min, max),
        }
    }
}

fn pivot(anchor_start: i64, anchor_end: i64, start: i64, size: i64) -> f32 {
    let end = start + size;
    if start >= anchor_end {
        0.0
    } else if end <= anchor_start {
        1.0
    } else if size == 0 {
        0.0
    } else {
        let center = (start.max(anchor_start) + end.min(anchor_end)) / 2;
        (center - start) as f32 / size as f32
    }
}
