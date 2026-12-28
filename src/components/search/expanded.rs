// Copyright 2024 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! The two Expressive result layouts in Material3 1.6.0-alpha03 `SearchBar.kt`.

use rune::{Anim, BackSwipeEdge, Color, Cx, El, FocusGroupAxis, Transition, Tx, col, el};

use super::{
    SearchBar, SearchBarDefaults as Defaults, SearchBarValue, TextFieldLineLimits,
    button_direction, surface,
};
use crate::layout::MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP;
use crate::{CornerBasedShape, Shape, ShapeRole, ThemeValues};

/// A focusable popup with an independently rounded results surface, anchored
/// to the shared input. The scrim covers the window even in a scrolling page.
pub struct ExpandedDockedSearchBarWithGap {
    shape: Option<Shape>,
    dropdown_shape: Shape,
    gap: f32,
    dismiss_outside: bool,
}

impl Default for ExpandedDockedSearchBarWithGap {
    fn default() -> Self {
        Self::new()
    }
}

impl ExpandedDockedSearchBarWithGap {
    pub fn new() -> Self {
        Self {
            shape: None,
            dropdown_shape: CornerBasedShape::rounded(Defaults::DOCKED_DROPDOWN_RADIUS_DP)
                .as_shape(),
            gap: Defaults::DOCKED_DROPDOWN_GAP_DP,
            dismiss_outside: true,
        }
    }

    pub fn shape(mut self, shape: Shape) -> Self {
        self.shape = Some(shape);
        self
    }

    pub fn dropdown_shape(mut self, shape: Shape) -> Self {
        self.dropdown_shape = shape;
        self
    }

    pub fn dropdown_gap_size(mut self, gap_dp: f32) -> Self {
        if gap_dp.is_finite() && gap_dp >= 0.0 {
            self.gap = gap_dp;
        }
        self
    }

    pub fn dismiss_on_click_outside(mut self, enabled: bool) -> Self {
        self.dismiss_outside = enabled;
        self
    }

    /// Pair with `remember_search_bar_with_gap_state`. Supply a natural-height
    /// column of results. The panel owns vertical scrolling and caps its total
    /// height at half the window. Near the keyboard or bottom edge it shifts
    /// upwards as necessary to keep the input and suggestions reachable.
    pub fn view<S: 'static>(
        &self,
        cx: &mut Cx<S>,
        bar: &SearchBar<'_, S>,
        content: impl FnOnce(&mut Cx<S>) -> El,
    ) -> Option<El> {
        let state = bar.state;
        if !state.is_mounted() {
            return None;
        }
        let area = Area::new(cx, &state.anchor, None);
        let [left, top, width, height] = area.anchor;
        let colors = bar.palette(cx);
        let w = width.min(area.right - area.left);
        let x = left.clamp(area.left, (area.right - w).max(area.left));
        let minimum = match bar.limits {
            TextFieldLineLimits::SingleLine => height,
            TextFieldLineLimits::MultiLine { .. } => Defaults::INPUT_FIELD_HEIGHT_DP,
        };
        let max_height = (area.h * Defaults::DOCKED_MAX_HEIGHT_FRACTION)
            .max(minimum)
            .min(area.bottom - area.top);
        // The 240 dp minimum applies to the popup layout, not the painted
        // results. A single row only paints its measured height.
        let y = top.clamp(
            area.top,
            (area.bottom - max_height.min(240.0)).max(area.top),
        );
        let available = (area.bottom - y).min(max_height);
        let height = bar.expanded_input_height(height, available - self.gap);
        let panel_height = lerp(height, max_height, state.position().max(0.0)).min(available);
        let results_height = (panel_height - height - self.gap).max(0.0);
        let shape = self
            .shape
            .clone()
            .unwrap_or_else(|| ThemeValues::current(cx).shape(ShapeRole::ExtraLarge));
        let input = bar.input(cx, [w, height], shape, true);
        let mut body =
            layer(x, y, w, panel_height.max(height)).child(layer(0.0, 0.0, w, height).child(input));
        if results_height > 0.0 && (state.progress() > 0.1 || state.slide() > 0.0) {
            let (content, background) =
                state
                    .surface
                    .provide(cx, colors.container, None, bar.tonal, |cx, background| {
                        (content(cx), background)
                    });
            let (results, h) = bar.results(cx, content, w, results_height);
            let offset = -h * 0.5 * (1.0 - state.slide());
            let panel = surface(
                results
                    .offset(0.0, offset)
                    .offset_motion(Anim::INSTANT)
                    .opacity_motion(Anim::INSTANT)
                    .opacity(state.content_progress()),
                self.dropdown_shape.clone(),
                [w, h],
                background,
                button_direction(cx),
                bar.shadow,
            )
            .preserve_focus_on_press(true)
            .on_background_press(|_: &mut S, tx: &mut Tx| tx.live_only());
            body = body.child(layer(0.0, height + self.gap, w, h).child(panel));
        }
        let mut scrim = layer(0.0, 0.0, area.w, area.h)
            .fill(Color {
                a: colors.scrim.a * state.progress(),
                ..colors.scrim
            })
            .hit();
        if self.dismiss_outside {
            let bind = bar.bind;
            let close = move |s: &mut S, tx: &mut Tx| {
                bind(s).animate_to_collapsed();
                tx.request_poll();
            };
            scrim = scrim
                .role("button")
                .label(&bar.dismiss)
                .focusable(false)
                .on_background_press(close)
                .on_middle_press(close)
                .on_secondary_press(move |s: &mut S, _, tx| close(s, tx));
        } else {
            scrim = scrim.a11y_hidden();
        }
        Some(bar.dialog(&area, body, scrim))
    }
}

/// A full-window search dialog. The original field moves into the safe area
/// while the window background and the result column fade independently.
#[derive(Clone, Default)]
pub struct ExpandedFullScreenContainedSearchBar {
    insets: Option<[f32; 4]>,
}

impl ExpandedFullScreenContainedSearchBar {
    pub fn new() -> Self {
        Self::default()
    }

    /// Override the safe area `[top, right, bottom, left]`. The visible viewport
    /// and keyboard still constrain content.
    pub fn window_insets(mut self, insets: [f32; 4]) -> Self {
        if insets.iter().all(|n| n.is_finite() && *n >= 0.0) {
            self.insets = Some(insets);
        }
        self
    }

    /// Pair with `remember_contained_search_bar_state`. Provide a natural-height
    /// result column. Offer an explicit close action in the input for touch users.
    pub fn view<S: 'static>(
        &self,
        cx: &mut Cx<S>,
        bar: &SearchBar<'_, S>,
        content: impl FnOnce(&mut Cx<S>) -> El,
    ) -> Option<El> {
        let state = bar.state;
        if !state.is_mounted() {
            return None;
        }
        let area = Area::new(cx, &state.anchor, self.insets);
        let [left, top, width, height] = area.anchor;
        let progress = state.progress();
        let back = state.back.get().filter(|_| !cx.is_reduced_motion());
        let fraction = back.map_or(0.0, |back| back.fraction);
        let top_padding = area.top + Defaults::FULL_SCREEN_TOP_PADDING_DP;
        // A contained surface is full-size from the first frame. Predictive
        // Back alone changes its size. Keep the endpoint over the anchor.
        let end_w = (area.w * 0.9).max(width).min(area.w);
        let end_h = (area.h * 0.9).max(height).min(area.h);
        let w = lerp(area.w, end_w, fraction);
        let h = lerp(area.h, end_h, fraction);
        let (x, y) = back.map_or((0.0, 0.0), |back| {
            let edge = match back.edge {
                BackSwipeEdge::Left => area.w - 8.0 - end_w,
                BackSwipeEdge::Right => 8.0,
            };
            let room = ((area.h - end_h) * 0.5 - 8.0).clamp(0.0, 24.0);
            let offset = room * (back.delta_y / area.h.max(1.0)).clamp(-1.0, 1.0);
            (
                edge.max(left + width - end_w).min(left) * fraction,
                (top_padding + offset).min(top) * fraction,
            )
        });
        let start = x + area.left;
        let end = (x + w - (area.w - area.right)).max(start);
        let target_w = (end - start - 2.0 * Defaults::FULL_SCREEN_HORIZONTAL_PADDING_DP).max(0.0);
        let field_w = lerp(width, target_w, state.position()).clamp(0.0, area.w);
        let field_x =
            lerp(left + width * 0.5, (start + end) * 0.5, state.position()) - field_w * 0.5;
        let field_y = lerp(top, y, progress) + top_padding * progress.min(1.0 - fraction);
        let bottom = y + h - (area.h - area.bottom);
        let height = bar.expanded_input_height(
            height,
            bottom - field_y - Defaults::FULL_SCREEN_RESULTS_GAP_DP,
        );
        let results_y = field_y + height + Defaults::FULL_SCREEN_RESULTS_GAP_DP;
        let results_height = (bottom - results_y).max(0.0);
        let palette = bar.palette(cx);
        let (content, color) = state.surface.provide(
            cx,
            palette.full_screen_container,
            None,
            bar.tonal,
            |cx, background| (content(cx), background),
        );
        let shape = bar.input_shape(cx);
        let full = ThemeValues::current(cx).shape(ShapeRole::None);
        let background_shape =
            if shape == CornerBasedShape::FULL.as_shape() && full == Shape::Rectangle {
                CornerBasedShape::rounded(
                    Defaults::INPUT_FIELD_HEIGHT_DP * 0.5 * (1.0 - progress).max(fraction),
                )
                .as_shape()
            } else if progress < 0.5 {
                shape.clone()
            } else {
                full
            };
        let background = layer(x, y, w, h)
            .opacity(progress)
            .a11y_hidden()
            .child(surface(
                el(),
                background_shape,
                [w, h],
                color,
                button_direction(cx),
                bar.shadow,
            ));
        let input = bar.input(cx, [field_w, height], shape, true);
        let (results, results_h) = bar.results(cx, content, end - start, results_height);
        let body = layer(0.0, 0.0, area.w, area.h)
            .child(layer(field_x, field_y, field_w, height).child(input))
            .child(
                layer(start, results_y, end - start, results_h)
                    .opacity(state.content_progress())
                    .child(results),
            );
        Some(bar.dialog(&area, body, background))
    }
}

impl<S: 'static> SearchBar<'_, S> {
    // A caller can request unlimited lines, even with the keyboard open. Keep
    // one touch target for results whenever the minimum field and gap fit too.
    fn expanded_input_height(&self, height: f32, available: f32) -> f32 {
        match self.limits {
            TextFieldLineLimits::SingleLine => height,
            TextFieldLineLimits::MultiLine { .. } => height.min(
                (available - MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP)
                    .max(Defaults::INPUT_FIELD_HEIGHT_DP),
            ),
        }
    }

    fn dialog(&self, area: &Area, body: El, background: El) -> El {
        let bind = self.bind;
        let close = move |s: &mut S, tx: &mut Tx| {
            let state = bind(s);
            if tx.by_keys() {
                state.touch.set(false);
            }
            state.animate_to_collapsed();
            tx.request_poll();
        };
        let mut dialog = layer(0.0, 0.0, area.w, area.h)
            .key(&self.state.dialog)
            .role("dialog")
            .label(&self.label)
            .modal_trap()
            .raise()
            .on_any_press(move |s: &mut S, _, press, tx| {
                let state = bind(s);
                state.pending_down.set(false);
                state.touch.set(press.touch());
                tx.live_only();
            })
            .on_escape(close)
            .a11y_action("dismiss", &self.dismiss, close)
            .on_back_gesture(move |s: &mut S, event, tx| {
                bind(s).gesture(event, tx);
                true
            });
        if !self.state.touch.get() {
            dialog = dialog.focus_return(self.state.input_key());
        }
        let body = if self.state.target_value() == SearchBarValue::Collapsed {
            body.inert().a11y_hidden()
        } else {
            body
        };
        dialog.child(body.paint_order(1)).child(background)
    }

    fn results(&self, cx: &Cx<S>, content: El, width: f32, available: f32) -> (El, f32) {
        let state = self.state;
        let bind = self.bind;
        let key = format!("{}-content", state.results);
        let height = cx
            .layout_size(&key)
            .map_or(available, |size| size[1].min(available));
        let content = col()
            .key(key)
            .w(width)
            .h_fit()
            .shrink_by(0.0)
            .child(content);
        let view = state
            .viewport
            .view(cx, content)
            .key(&state.results)
            .size(width, height)
            .scroll_mouse_drag(true)
            .focus_group()
            .focus_group_axis(FocusGroupAxis::Vertical)
            .focus_group_wrap(false)
            .no_focus_follows()
            // Docked results mount partway through entrance; full-screen
            // results mount immediately but start at zero opacity.
            .on_visible(move |s: &mut S, visible, tx| bind(s).results_visibility(visible, tx))
            .on_unmount(move |s: &mut S, tx| bind(s).results_visibility(false, tx))
            .role("list")
            .label(&self.suggestions);
        (view, height)
    }
}

fn lerp(from: f32, to: f32, t: f32) -> f32 {
    from + (to - from) * t
}

fn layer(x: f32, y: f32, w: f32, h: f32) -> El {
    col()
        .absolute(x, y)
        .unmirrored()
        .size(w, h)
        .frame_motion(Anim::INSTANT)
        .opacity_motion(Anim::INSTANT)
        .motion(rune::Spring::NONE)
        .transition(Transition::none())
}

struct Area {
    anchor: [f32; 4],
    w: f32,
    h: f32,
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

impl Area {
    fn new<S: 'static>(cx: &Cx<S>, anchor: &str, insets: Option<[f32; 4]>) -> Self {
        let (w, h) = cx.window_size();
        let [x, y, width, height] = cx.visible_viewport();
        let [top, right, bottom, left] = insets.unwrap_or_else(|| cx.safe_area());
        let left = x.max(left).min(w);
        let top = y.max(top).min(h);
        Self {
            anchor: cx.window_layout(anchor).unwrap_or([
                0.0,
                0.0,
                Defaults::MIN_WIDTH_DP.min(w),
                Defaults::INPUT_FIELD_HEIGHT_DP,
            ]),
            w,
            h,
            left,
            top,
            right: (x + width).min(w - right).max(left),
            bottom: (y + height)
                .min(h - bottom.max(cx.keyboard_inset()))
                .max(top),
        }
    }
}
