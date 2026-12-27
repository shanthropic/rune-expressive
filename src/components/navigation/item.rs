// Copyright 2024 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Intrinsic measurement and placement from NavigationItem.kt. Rune mirrors
//! absolute insets with the parent direction, like Compose's placeRelative.
//! Measure and place in whole device pixels, converting back to dp at the
//! public API, text measurement and Rune element boundaries.

use rune::text::{RichLayoutOptions, measure_with};
use rune::{Color, Cx, Direction, El, LineHeightMode, Spring, TextStyle, el};

use super::state::ItemFrame;
use super::{
    Destination, NavigationItemColors, NavigationItemIconPosition as Position, NavigationItemState,
    NavigationPadding, ShortNavigationBarItem, ShortNavigationBarItemDefaults as Bar,
    WideNavigationRailDefaults, WideNavigationRailItem, WideNavigationRailItemDefaults as Rail,
};
use crate::layout::{MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP, MeasurementToken};
use crate::{
    LayoutDirection, MinimumInteractiveComponentSize, RippleError, TextStyleScope, ThemeValues,
};

pub(super) fn direction<S: 'static>(cx: &Cx<S>) -> Option<Direction> {
    cx.provided::<LayoutDirection>().map(|dir| match *dir {
        LayoutDirection::Ltr => Direction::Ltr,
        LayoutDirection::Rtl => Direction::Rtl,
    })
}

// Compose divides integer offsets toward zero, including negative overhangs.
fn center(outer: f32, inner: f32) -> f32 {
    ((outer - inner) / 2.0).trunc()
}

fn lerp_px(start: f32, end: f32, progress: f32) -> f32 {
    // AndroidX interpolates integer coordinates in Double, with ties toward +∞.
    start + (f64::from(end - start) * f64::from(progress) + 0.5).floor() as f32
}

struct Label {
    font: TextStyle,
    unwrapped: f32,
    width: f32,
    height: f32,
}

impl Destination {
    fn measure<S: 'static>(
        &self,
        cx: &Cx<S>,
        large: bool,
        limit_px: f32,
    ) -> Result<Label, RippleError> {
        let typography = ThemeValues::current(cx).typography;
        let role = if large {
            typography.label_large
        } else {
            typography.label_medium
        };
        if !self.show_label {
            return Ok(Label {
                font: role.font,
                unwrapped: 0.0,
                width: 0.0,
                height: 0.0,
            });
        }
        let scale = cx.env().scale;
        let font = TextStyleScope::current(cx)
            .merge(role.as_override())
            .resolve_scaled_font(role.font, cx.system_text_scale(), scale)
            .map_err(|_| RippleError::InvalidScale)?;
        let options = RichLayoutOptions::new()
            .line_height_mode(LineHeightMode::Absolute)
            .direction(
                Direction::of(&self.label)
                    .or_else(|| direction(cx))
                    .unwrap_or(Direction::Ltr),
            )
            .wrap_anywhere();
        let (w, h) = measure_with(&self.label, &[], font, None, options);
        let unwrapped = (w * scale).ceil();
        let width = unwrapped.min(limit_px.max(0.0));
        let h = if width < unwrapped {
            // Keep the constrained box width. Feeding the last line's ink width
            // back into layout can cause an extra line on the next build.
            measure_with(&self.label, &[], font, Some(width / scale), options).1
        } else {
            h
        };
        // Rune quantizes measured height to 1/64 dp. Recover the already
        // pixel-rounded absolute line heights without adding another pixel.
        let height = if font.line_height > 0.0 {
            (h * scale).round()
        } else {
            (h * scale).ceil()
        };
        if ![unwrapped, width, height]
            .into_iter()
            .all(|v| v.is_finite() && v >= 0.0)
        {
            return Err(RippleError::InvalidSize);
        }
        Ok(Label {
            font,
            unwrapped,
            width,
            height,
        })
    }
}

impl ShortNavigationBarItem {
    fn padding(&self) -> NavigationPadding {
        if self.0.position == Some(Position::Start) {
            NavigationPadding::symmetric(
                MeasurementToken::Space200.dp(),
                (Bar::START_INDICATOR_HEIGHT_DP - Bar::ICON_SIZE_DP) / 2.0,
            )
        } else {
            NavigationPadding::symmetric(
                (Bar::INDICATOR_WIDTH_DP - Bar::ICON_SIZE_DP) / 2.0,
                (Bar::INDICATOR_HEIGHT_DP - Bar::ICON_SIZE_DP) / 2.0,
            )
        }
    }

    fn inline(&self) -> bool {
        self.0.show_label && self.0.position == Some(Position::Start)
    }

    /// Unwrapped width in dp for centered arrangements, including the scoped minimum.
    pub fn intrinsic_width<S: 'static>(&self, cx: &Cx<S>) -> f32 {
        self.intrinsics_px(cx, f32::INFINITY)
            .map_or(0.0, |size| size[0] / cx.env().scale)
    }

    /// Height in dp at the bar's initial column width, before sharing the
    /// maximum across all destinations.
    pub fn intrinsic_height<S: 'static>(&self, cx: &Cx<S>, width: f32) -> f32 {
        let scale = cx.env().scale;
        self.intrinsics_px(cx, (width * scale).round())
            .map_or(0.0, |size| size[1] / scale)
    }

    pub(super) fn intrinsics_px<S: 'static>(
        &self,
        cx: &Cx<S>,
        width_px: f32,
    ) -> Result<[f32; 2], RippleError> {
        let scale = cx.env().scale;
        if !scale.is_finite() || scale <= 0.0 {
            return Err(RippleError::InvalidScale);
        }
        let px = |dp: f32| (dp * scale).round();
        let minimum = px(MinimumInteractiveComponentSize::current(cx).dp());
        let size = px(Bar::ICON_SIZE_DP);
        let padding = self.padding();
        // Both policies query label height at the full initial column width.
        // Only final placement deducts the inline icon and gap.
        let label = self.0.measure(cx, false, width_px)?;
        let (width, height) = if self.inline() {
            (
                size + label.unwrapped + px(padding.horizontal() + Bar::ICON_LABEL_SPACE_DP),
                size.max(label.height) + px(padding.vertical()),
            )
        } else {
            let outer = if self.0.show_label {
                2.0 * Bar::VERTICAL_PADDING_DP
            } else {
                0.0
            };
            (
                (size + px(padding.horizontal())).max(label.unwrapped),
                size + label.height + px(outer + padding.vertical() + Bar::ICON_LABEL_SPACE_DP),
            )
        };
        Ok([width.max(minimum), height.max(minimum)])
    }

    /// Build a standalone destination with an allocated width and height in dp.
    /// [`crate::ShortNavigationBar`] supplies these constraints and state automatically.
    /// Reserve at least 48 dp per destination for the interactive target.
    pub fn view<S: 'static>(
        &self,
        cx: &mut Cx<S>,
        state: &NavigationItemState,
        width: f32,
        height: f32,
        icon: impl FnOnce(Color, f32) -> El,
        on_press: impl Fn(&mut S) + 'static,
    ) -> Result<El, RippleError> {
        let position = self.0.position.unwrap_or_default();
        let draw = self.0.prepare(cx, state, position, false, width, height)?;
        let scale = cx.env().scale;
        let px = |dp: f32| (dp * scale).round();
        let width = px(width);
        let height = px(height);
        let inline = self.inline();
        let padding = self.padding();
        let size = px(Bar::ICON_SIZE_DP);
        let gap = px(Bar::ICON_LABEL_SPACE_DP);
        let vertical = px(padding.vertical());
        // TopIconOrIconOnlyMeasurePolicy reserves padding independently on
        // each axis. A narrow column still has a full-height icon placeable.
        let (iw, ih) = if inline {
            (size.min(width), size.min(height))
        } else {
            (
                (width - px(padding.horizontal())).clamp(0.0, size),
                (height - vertical).clamp(0.0, size),
            )
        };
        let mut label = self
            .0
            .measure(cx, false, if inline { width - iw - gap } else { width })?;
        let natural_width = if inline {
            iw + label.width + px(Bar::ICON_LABEL_SPACE_DP + padding.horizontal())
        } else {
            iw + px(padding.horizontal())
        };
        let w = natural_width.min(width);
        let content_height = if inline { ih.max(label.height) } else { ih };
        let h = (content_height + vertical).min(height);
        let x = center(width, w);
        let (y, icon_x, icon_y, label_x, label_y) = if inline {
            label.height = label.height.min(height);
            let icon_x = center(width, iw + gap + label.width);
            (
                center(height, h),
                icon_x,
                center(height, ih),
                icon_x + iw + gap,
                center(height, label.height),
            )
        } else if self.0.show_label {
            label.height = label.height.min((height - h - gap).max(0.0));
            let icon_y = px(Bar::VERTICAL_PADDING_DP + padding.top);
            let label_y = icon_y + ih + px(padding.bottom + Bar::ICON_LABEL_SPACE_DP);
            (
                icon_y - px(padding.top),
                center(width, iw),
                icon_y,
                center(width, label.width),
                label_y,
            )
        } else {
            let y = center(height, h);
            (y, x + center(w, iw), y + center(h, ih), 0.0, 0.0)
        };
        let layout = Placement {
            width,
            height,
            pill: [x, y, w, h],
            natural_width,
            icon: [icon_x, icon_y, iw, ih],
            label,
            label_x,
            label_y,
            label_alpha: 1.0,
            indicator: if self.0.show_label {
                Indicator::ItemCenter
            } else {
                Indicator::RippleCenter
            },
        };
        draw.view(cx, layout, icon, on_press)
    }
}

impl WideNavigationRailItem {
    fn position(&self, expanded: bool) -> Position {
        self.item
            .position
            .unwrap_or_else(|| Rail::icon_position_for(expanded))
    }

    /// Natural endpoint width in dp, including the outer item padding.
    pub fn intrinsic_width<S: 'static>(&self, cx: &Cx<S>, expanded: bool) -> f32 {
        self.settled_layout(cx, expanded, f32::INFINITY)
            .map_or(0.0, |layout| layout.width / cx.env().scale)
    }

    /// Height in dp after expansion or collapse settles. Pass the width available
    /// to one item, excluding rail content padding and window insets. Includes
    /// scaled, wrapped text and the rail's item minimum, excluding inter-item space.
    /// The collapsed rail supplies a 64 dp minimum; the expanded rail uses the
    /// scoped minimum. Rune reserves at least 48 dp for the interactive target.
    pub fn intrinsic_height<S: 'static>(&self, cx: &Cx<S>, expanded: bool, max_width: f32) -> f32 {
        self.settled_layout(cx, expanded, max_width)
            .map_or(0.0, |layout| layout.height / cx.env().scale)
    }

    fn settled_layout<S: 'static>(
        &self,
        cx: &Cx<S>,
        expanded: bool,
        max_width: f32,
    ) -> Result<Placement, RippleError> {
        if max_width.is_nan()
            || max_width < 0.0
            || !self.collapsed.valid()
            || !self.expanded.valid()
        {
            return Err(RippleError::InvalidSize);
        }
        let position = self.position(expanded);
        let progress = if position == Position::Start {
            1.0
        } else {
            0.0
        };
        let min_height = if expanded {
            MinimumInteractiveComponentSize::current(cx).dp()
        } else {
            WideNavigationRailDefaults::COLLAPSED_ITEM_MIN_HEIGHT_DP
        };
        self.layout(cx, position, progress, max_width, min_height)
    }

    /// Build a standalone rail destination. The rail normally supplies its target
    /// expansion state, available width and animated minimum height in dp.
    #[allow(clippy::too_many_arguments)]
    pub fn view<S: 'static>(
        &self,
        cx: &mut Cx<S>,
        state: &NavigationItemState,
        expanded: bool,
        max_width: f32,
        min_height: f32,
        icon: impl FnOnce(Color, f32) -> El,
        on_press: impl Fn(&mut S) + 'static,
    ) -> Result<El, RippleError> {
        if !self.collapsed.valid() || !self.expanded.valid() {
            return Err(RippleError::InvalidSize);
        }
        let position = self.position(expanded);
        let draw = self
            .item
            .prepare(cx, state, position, true, max_width, min_height)?;
        let layout = self.layout(
            cx,
            position,
            draw.frame.position.max(0.0),
            max_width,
            min_height,
        )?;
        draw.view(cx, layout, icon, on_press)
    }

    fn layout<S: 'static>(
        &self,
        cx: &Cx<S>,
        position: Position,
        p: f32,
        max_width: f32,
        min_height: f32,
    ) -> Result<Placement, RippleError> {
        let scale = cx.env().scale;
        if !scale.is_finite() || scale <= 0.0 {
            return Err(RippleError::InvalidScale);
        }
        let px = |dp: f32| (dp * scale).round();
        let max_width = px(max_width);
        let touch = px(MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP);
        let minimum = px(MinimumInteractiveComponentSize::current(cx).dp()).max(touch);
        // defaultMinSize supplies only missing constraints. The rail already
        // supplies a nonzero animated minimum height for most frames.
        let min_height = match px(min_height) {
            0.0 => minimum,
            height => height.max(touch),
        };
        let inset = px(Rail::ITEM_HORIZONTAL_PADDING_DP);
        let size = px(Rail::ICON_SIZE_DP);
        if !self.item.show_label {
            let padding = px(Rail::INDICATOR_WIDTH_DP - Rail::ICON_SIZE_DP);
            let iw = (max_width - padding).clamp(0.0, size);
            let w = (iw + padding).min(max_width);
            let h = size + padding;
            // placeIcon(centered = false) leaves extra minimum space at the end.
            return Ok(Placement {
                width: (w + 2.0 * inset).max(minimum).min(max_width),
                height: h.max(min_height),
                pill: [inset, 0.0, w, h],
                natural_width: iw + padding,
                icon: [inset + center(w, iw), center(h, size), iw, size],
                label: self.item.measure(cx, false, max_width)?,
                label_x: 0.0,
                label_y: 0.0,
                label_alpha: 0.0,
                indicator: Indicator::RippleCenter,
            });
        }

        let top = position == Position::Top;
        let pad = self.collapsed.interpolate(self.expanded, p);
        let horizontal = px(pad.horizontal());
        let iw = size.min(max_width);
        let gap = px(Rail::START_ICON_LABEL_SPACE_DP);
        // AnimatedMeasurePolicy measures both slots loosely. For start labels
        // reserve their leading content and padding so long text wraps inside
        // Rune's clipped rail surface instead of losing the end of each line.
        let available = if p >= 0.5 {
            max_width - inset - horizontal - iw - gap
        } else {
            max_width
        };
        let label = self.item.measure(cx, !top || p >= 0.5, available)?;
        let natural_width = lerp_px(iw, iw + label.width + gap, p) + horizontal;
        let w = natural_width.min(max_width);
        let h = lerp_px(size, size.max(label.height), p) + px(pad.vertical());
        let outer = if top { 2.0 * inset } else { inset };
        let top_width = ((iw + horizontal).max(label.width) + outer).min(max_width);
        let start_width = (w + outer).min(max_width);
        let width = (top_width + (start_width - top_width) * p).round();
        let height = lerp_px(h + px(Rail::TOP_ICON_LABEL_SPACE_DP) + label.height, h, p);
        let icon_x = px(pad.start);
        let icon_y = lerp_px(px(pad.top), center(height, size), p);
        let (label_x, label_y) = if p < 0.5 {
            (
                center(iw + horizontal, label.width),
                icon_y + size + px(pad.bottom + Rail::TOP_ICON_LABEL_SPACE_DP),
            )
        } else {
            let offset = if top { 0.0 } else { inset * (1.0 - p) };
            (
                ((icon_x + iw + gap - offset) * p).trunc(),
                center(height, label.height),
            )
        };
        // The inner layout uses loose constraints. Compose's Placeable centers
        // its measured bounds inside the size reported to the selectable box.
        let target_width = width.max(minimum).min(max_width);
        let target_height = height.max(min_height);
        let x = inset + center(target_width, width);
        let y = center(target_height, height);
        Ok(Placement {
            width: target_width,
            height: target_height,
            pill: [x, y, w, h],
            natural_width,
            icon: [x + icon_x, y + icon_y, iw, size],
            label,
            label_x: x + label_x,
            label_y: y + label_y,
            label_alpha: (4.0 * (p - 0.5) * (p - 0.5)).min(1.0),
            indicator: Indicator::Start { max_width },
        })
    }
}

enum Indicator {
    ItemCenter,
    RippleCenter,
    Start { max_width: f32 },
}

struct Placement {
    width: f32,
    height: f32,
    pill: [f32; 4],
    natural_width: f32,
    icon: [f32; 4],
    label: Label,
    label_x: f32,
    label_y: f32,
    label_alpha: f32,
    indicator: Indicator,
}

struct DestinationView<'a> {
    item: &'a Destination,
    state: &'a NavigationItemState,
    position: Position,
    indicator: Color,
    frame: ItemFrame,
}

impl Destination {
    fn prepare<'a, S: 'static>(
        &'a self,
        cx: &Cx<S>,
        state: &'a NavigationItemState,
        position: Position,
        rail: bool,
        width: f32,
        height: f32,
    ) -> Result<DestinationView<'a>, RippleError> {
        let scale = cx.env().scale;
        if !scale.is_finite() || scale <= 0.0 {
            return Err(RippleError::InvalidScale);
        }
        if !width.is_finite()
            || width <= 0.0
            || !height.is_finite()
            || height < 0.0
            || (!rail && height == 0.0)
        {
            return Err(RippleError::InvalidSize);
        }
        let colors = self.colors.unwrap_or_else(|| {
            NavigationItemColors::from_scheme(&ThemeValues::current(cx).color_scheme)
        });
        let indicator = colors.selected_indicator;
        if ![indicator.r, indicator.g, indicator.b, indicator.a]
            .into_iter()
            .all(f32::is_finite)
        {
            return Err(RippleError::InvalidColor);
        }
        let frame = state.sync(
            cx,
            self,
            position == Position::Start,
            colors.icon_color(self.selected, self.enabled),
            colors.text_color(self.selected, self.enabled, position),
            rail,
        )?;
        Ok(DestinationView {
            item: self,
            state,
            position,
            indicator,
            frame,
        })
    }
}

impl DestinationView<'_> {
    fn view<S: 'static>(
        self,
        cx: &Cx<S>,
        layout: Placement,
        icon: impl FnOnce(Color, f32) -> El,
        on_press: impl Fn(&mut S) + 'static,
    ) -> Result<El, RippleError> {
        let Placement {
            width,
            height,
            pill: [x, y, w, h],
            natural_width,
            icon: [ix, iy, iw, ih],
            label,
            label_x,
            label_y,
            label_alpha,
            indicator,
        } = layout;
        let scale = cx.env().scale;
        let dp = |px: f32| px / scale;
        if ![width, height, w, h, natural_width]
            .into_iter()
            .all(|v| v > 0.0 && dp(v).is_finite())
            || ![x, y, ix, iy, iw, ih, label_x, label_y]
                .into_iter()
                .all(|v| dp(v).is_finite())
        {
            return Err(RippleError::InvalidSize);
        }
        let mut target = el().size(dp(width), dp(height)).motion(Spring::NONE);
        // Without a provided override, inherit the Rune parent's direction.
        // It only becomes available after build, when absolute insets mirror.
        if let Some(direction) = direction(cx) {
            target = target.dir(direction);
        }
        let progress = self.frame.selection.max(0.0);
        // Constrain the animated indicator and the resting ripple independently.
        let limit = match indicator {
            Indicator::Start { max_width } => max_width,
            _ => width,
        };
        let animated_width = (natural_width * progress).round().min(limit);
        if animated_width > 0.0 {
            let leading = match indicator {
                Indicator::ItemCenter => center(width, animated_width),
                Indicator::RippleCenter => x + center(w, animated_width),
                Indicator::Start { .. } => x,
            };
            let corners = ThemeValues::current(cx)
                .shapes
                .full
                .rune_element_corners([dp(animated_width), dp(h)])
                .map_err(RippleError::Shape)?;
            target = target.child(
                el().absolute(dp(leading), dp(y))
                    .size(dp(animated_width), dp(h))
                    .corners(corners)
                    .fill(self.indicator)
                    .opacity(progress.min(1.0))
                    .motion(Spring::NONE)
                    .inert()
                    .a11y_hidden(),
            );
        }
        if iw > 0.0 && ih > 0.0 {
            // The public icon slot takes one square size. Fit its artwork
            // inside the independently constrained width and height.
            target = target.child(
                el().absolute(dp(ix), dp(iy))
                    .size(dp(iw), dp(ih))
                    .center()
                    .clip_rounded(0.0)
                    .child(icon(self.frame.icon, dp(iw.min(ih))))
                    .motion(Spring::NONE)
                    .inert()
                    .a11y_hidden(),
            );
        }
        if self.item.show_label && label.width > 0.0 && label.height > 0.0 {
            target = target.child(
                rune::text(self.item.label.clone())
                    .absolute(dp(label_x), dp(label_y))
                    .dir(Direction::Auto)
                    .size(dp(label.width), dp(label.height))
                    .font(label.font)
                    .color(self.frame.text)
                    .line_height_mode(LineHeightMode::Absolute)
                    .wrap_anywhere()
                    .clip_corners([0.0; 4])
                    .opacity(label_alpha)
                    .motion(Spring::NONE)
                    .inert()
                    .a11y_hidden(),
            );
        }
        // AndroidX maps top-icon presses using the token width and a fixed
        // vertical offset, independently of the animated pill's paint bounds.
        let delta = if self.position == Position::Top {
            [
                dp(width - (Bar::INDICATOR_WIDTH_DP * scale).round()) / 2.0,
                12.0,
            ]
        } else {
            [0.0; 2]
        };
        let overlay = self.state.overlay(
            cx,
            [dp(width), dp(height)],
            [delta[0], delta[1], dp(w), dp(h)],
            self.item.enabled,
        )?;
        let target = target.child(overlay.absolute(dp(x), dp(y)).motion(Spring::NONE));
        Ok(self.state.bind(
            target,
            &self.item.label,
            self.item.selected,
            self.item.enabled,
            on_press,
        ))
    }
}
