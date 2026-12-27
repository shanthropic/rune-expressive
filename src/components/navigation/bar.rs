// Copyright 2021, 2024 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Material 3 Expressive `ShortNavigationBar` from AndroidX 1.6.0-alpha03,
//! `ShortNavigationBar.kt` and `NavigationBarTokens.kt` (41.1.19).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use rune::{Color, Cx, Direction, El, FocusGroupAxis, Orientation, Spring, Tx, col, row};

use super::item::direction;
use super::{NavigationItemState, NavigationPadding, ShortNavigationBarItem};
use crate::color::content_color_for;
use crate::{RippleError, SurfaceScope, ThemeValues};

/// Distribution of destinations inside the bar's horizontal insets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShortNavigationBarArrangement {
    /// Each destination gets an equal share of the available width.
    #[default]
    EqualWeight,
    /// Center the group and let individual items grow to fit their contents.
    Centered,
}

/// Defaults for the short navigation bar surface and layout.
pub struct ShortNavigationBarDefaults;

impl ShortNavigationBarDefaults {
    /// Minimum height before applying window insets.
    pub const CONTAINER_HEIGHT_DP: f32 = 64.0;
    pub const ARRANGEMENT: ShortNavigationBarArrangement =
        ShortNavigationBarArrangement::EqualWeight;

    pub fn container_color<S: 'static>(cx: &Cx<S>) -> Color {
        ThemeValues::current(cx).color_scheme.surface_container
    }

    /// The foreground for the default container, independent of a custom fill.
    pub fn content_color<S: 'static>(cx: &Cx<S>) -> Color {
        content_color_for(cx, Self::container_color(cx))
    }

    /// Horizontal and bottom safe areas, in logical order for the provided
    /// [`crate::LayoutDirection`] (left first when no direction is provided).
    pub fn window_insets<S: 'static>(cx: &Cx<S>) -> NavigationPadding {
        let [_, right, bottom, left] = cx.safe_area();
        let rtl = direction(cx) == Some(Direction::Rtl);
        NavigationPadding {
            start: if rtl { right } else { left },
            top: 0.0,
            end: if rtl { left } else { right },
            bottom,
        }
    }
}

/// A retained row of primary destinations. The caller owns selection.
///
/// Keep one controller per bar and call [`Self::poll`] in the app poll hook.
/// Item state follows logical slice indices, including in RTL. Call [`Self::clear`]
/// when removing the bar or replacing or reordering its destinations.
pub struct ShortNavigationBar {
    pub arrangement: ShortNavigationBarArrangement,
    pub container_color: Option<Color>,
    pub content_color: Option<Color>,
    pub window_insets: Option<NavigationPadding>,
    pub width_dp: Option<f32>,
    key: Rc<str>,
    surface: SurfaceScope,
    states: RefCell<Vec<NavigationItemState>>,
}

impl Default for ShortNavigationBar {
    fn default() -> Self {
        Self::new()
    }
}

impl ShortNavigationBar {
    pub fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self {
            arrangement: ShortNavigationBarDefaults::ARRANGEMENT,
            container_color: None,
            content_color: None,
            window_insets: None,
            width_dp: None,
            key: format!(
                "material-short-bar-{}",
                NEXT.fetch_add(1, Ordering::Relaxed)
            )
            .into(),
            surface: SurfaceScope::new(),
            states: RefCell::default(),
        }
    }

    pub fn arrangement(mut self, arrangement: ShortNavigationBarArrangement) -> Self {
        self.arrangement = arrangement;
        self
    }

    pub fn container_color(mut self, color: Color) -> Self {
        self.container_color = Some(color);
        self
    }

    /// Sets the surface foreground. Items have their own icon and label colors.
    pub fn content_color(mut self, color: Color) -> Self {
        self.content_color = Some(color);
        self
    }

    /// Replaces the default safe areas. Rune does not track consumed insets;
    /// pass zero padding when the parent already accounts for them.
    pub fn window_insets(mut self, insets: NavigationPadding) -> Self {
        self.window_insets = Some(insets);
        self
    }

    /// Sets the outer width in dp, including insets. Use this in a horizontally
    /// unbounded parent. By default the surface fills the available width.
    pub fn width(mut self, width_dp: f32) -> Self {
        self.width_dp = Some(width_dp);
        self
    }

    /// Builds a horizontal tab group. Arrow keys move focus; activation reports
    /// the logical index to `on_select`. `icon` receives the index, tint and size in dp.
    ///
    /// Rune settles the measured inner width during layout. The first build
    /// estimates it from the explicit width or window width. An empty bar or
    /// one with less than one device pixel per item keeps its minimum height.
    /// Allow enough horizontal space for each destination's touch target.
    /// Rune cannot expand a target outside the width allocated by the bar.
    pub fn view<S: 'static>(
        &self,
        cx: &mut Cx<S>,
        items: &[ShortNavigationBarItem],
        mut icon: impl FnMut(usize, Color, f32) -> El,
        on_select: impl Fn(&mut S, usize) + 'static,
    ) -> Result<El, RippleError> {
        let scale = cx.env().scale;
        if !scale.is_finite() || scale <= 0.0 {
            return Err(RippleError::InvalidScale);
        }
        let container = self
            .container_color
            .unwrap_or_else(|| ShortNavigationBarDefaults::container_color(cx));
        let content = self
            .content_color
            .unwrap_or_else(|| ShortNavigationBarDefaults::content_color(cx));
        for color in [container, content] {
            if ![color.r, color.g, color.b, color.a]
                .into_iter()
                .all(f32::is_finite)
            {
                return Err(RippleError::InvalidColor);
            }
        }

        let insets = self.insets(cx, scale)?;
        let width = self.width_dp.map(|dp| snap(dp, scale)).transpose()?;
        let available = cx
            .layout_with(&self.key, |rect| rect[2])
            .unwrap_or_else(|| {
                (width.unwrap_or_else(|| cx.window_width()) - insets.horizontal()).max(0.0)
            });
        let layout =
            self.arrangement
                .measure(cx, items, checked_pixels(available * scale)?, scale)?;
        let mut surface = col()
            .motion(Spring::NONE)
            .min_w(0.0)
            .h(layout.height + insets.vertical())
            .pl(insets.start)
            .pr(insets.end)
            .pt(insets.top)
            .pb(insets.bottom)
            .clip_rounded(0.0)
            // Consume presses in the surface's empty space, as Surface does.
            .no_window_drag();
        surface = match width {
            Some(width) => surface.w(width),
            None => surface.w_full(),
        };
        let mut group = row()
            .key(&self.key)
            .motion(Spring::NONE)
            .w_full()
            .min_w(0.0)
            .h(layout.height)
            .role("tablist")
            .orientation(Orientation::Horizontal)
            .focus_group()
            .focus_group_axis(FocusGroupAxis::Horizontal)
            .no_focus_follows();
        if let Some(direction) = direction(cx) {
            surface = surface.dir(direction);
        } else if self.window_insets.is_none() && insets.start != insets.end {
            // Keep physical safe areas in place under an inherited Rune RTL
            // direction. The group's own children still follow that direction.
            group = group.unmirrored();
        }

        self.resize(layout.widths_px.len());
        let states = self.states.borrow();
        let on_select = Rc::new(on_select);
        // ShortNavigationBar uses Surface's zero local elevation.
        self.surface
            .provide(cx, container, Some(content), 0.0, |cx, background| {
                let mut x = layout.offset_px;
                for (index, width) in layout.widths_px.into_iter().enumerate() {
                    let select = Rc::clone(&on_select);
                    let item = items[index].view(
                        cx,
                        &states[index],
                        width as f32 / scale,
                        layout.height,
                        |color, size| icon(index, color, size),
                        move |s| select(s, index),
                    )?;
                    group = group.child(
                        item.absolute(x as f32 / scale, 0.0)
                            .position_in_set(index + 1, items.len()),
                    );
                    x += width;
                }
                Ok(surface.fill(background).child(group))
            })
    }

    /// Shared state for a mounted destination, including its press source.
    pub fn item_state(&self, index: usize) -> Option<NavigationItemState> {
        self.states.borrow().get(index).cloned()
    }

    /// Poll every destination. `true` requests a view rebuild.
    pub fn poll(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        let mut rebuild = false;
        for state in self.states.borrow().iter() {
            rebuild |= state.poll(tx)?;
        }
        Ok(rebuild)
    }

    /// Detach all item indications and discard their retained state.
    pub fn clear(&self) {
        self.resize(0);
    }

    fn resize(&self, count: usize) {
        let mut states = self.states.borrow_mut();
        for removed in states.iter().skip(count) {
            removed.clear();
        }
        states.resize_with(count, NavigationItemState::default);
    }

    fn insets<S: 'static>(&self, cx: &Cx<S>, scale: f32) -> Result<NavigationPadding, RippleError> {
        let insets = self
            .window_insets
            .unwrap_or_else(|| ShortNavigationBarDefaults::window_insets(cx));
        if !insets.valid() {
            return Err(RippleError::InvalidSize);
        }
        Ok(NavigationPadding {
            start: snap(insets.start, scale)?,
            top: snap(insets.top, scale)?,
            end: snap(insets.end, scale)?,
            bottom: snap(insets.bottom, scale)?,
        })
    }
}

struct BarLayout {
    widths_px: Vec<i32>,
    height: f32,
    offset_px: i32,
}

impl ShortNavigationBarArrangement {
    fn measure<S: 'static>(
        self,
        cx: &Cx<S>,
        items: &[ShortNavigationBarItem],
        width: i32,
        scale: f32,
    ) -> Result<BarLayout, RippleError> {
        let mut height = checked_pixels(ShortNavigationBarDefaults::CONTAINER_HEIGHT_DP * scale)?;
        let count = i32::try_from(items.len()).map_err(|_| RippleError::InvalidSize)?;
        if count == 0 || width < count {
            return Ok(BarLayout {
                widths_px: Vec::new(),
                height: height as f32 / scale,
                offset_px: 0,
            });
        }
        let max = width / count;
        // Three through six destinations initially occupy 60%, 70%, 80%, 90%.
        let mut offset = if self == Self::Centered && count <= 6 {
            ((7 - count) as f32 / 20.0 * width as f32).round() as i32
        } else {
            0
        };
        // A mounted Rune target must have positive width, even at tiny sizes.
        offset = offset.min((width - count) / 2);
        let min = (width - 2 * offset) / count;
        let mut widths = Vec::with_capacity(items.len());
        for item in items {
            // Compose measures height at the minimum width even for items
            // that subsequently grow. Each growth consumes half from start,
            // rounded down independently in device pixels.
            let [item_width, item_height] = item.intrinsics_px(cx, min as f32)?;
            height = height.max(checked_pixels(item_height)?);
            let item_width = if min < max {
                checked_pixels(item_width)?.clamp(min, max)
            } else {
                max
            };
            offset -= (item_width - min) / 2;
            widths.push(item_width);
        }
        Ok(BarLayout {
            widths_px: widths,
            height: height as f32 / scale,
            offset_px: offset,
        })
    }
}

fn snap(dp: f32, scale: f32) -> Result<f32, RippleError> {
    Ok(checked_pixels(dp * scale)? as f32 / scale)
}

fn checked_pixels(px: f32) -> Result<i32, RippleError> {
    if (0.0..i32::MAX as f32).contains(&px) {
        Ok(px.round() as i32)
    } else {
        Err(RippleError::InvalidSize)
    }
}
