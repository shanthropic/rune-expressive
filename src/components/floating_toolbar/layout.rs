// Copyright 2024 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Keep independently measured groups at their natural size as the reveal
//! clips change. Layout placement also keeps menu anchors in window coordinates.

use rune::{
    Cx, Direction, El, FocusGroupAxis, Orientation, Spring, Transition, TxHandler, col, el, row,
};

use super::{
    Content, FloatingToolbarColors, FloatingToolbarDefaults as Defaults,
    FloatingToolbarExitDirection as Edge, FloatingToolbarState, Slot, Toolbar,
};
use crate::color::material_copy_alpha;
use crate::components::app_bar::{ActionSpace, layout_scale, rounded};
use crate::components::button::button_direction;
use crate::interaction::RippleError;
use crate::layout::MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP;
use crate::motion::{MotionRole, poll_after_build};
use crate::shape::{LayoutDirection, ShapeRole};
use crate::theme::{ThemeValues, retained_value};

struct Axis<'a> {
    vertical: bool,
    scale: f32,
    scope: &'a str,
    state: &'a FloatingToolbarState,
    focusable: bool,
}

impl Axis<'_> {
    fn provide<S: 'static, R>(
        &self,
        cx: &mut Cx<S>,
        index: usize,
        extent: f32,
        active: bool,
        build: impl FnOnce(&mut Cx<S>) -> R,
    ) -> R {
        let space = retained_value(
            &self.state.0.spaces[index],
            ActionSpace {
                vertical: self.vertical,
                extent: extent.max(0.0),
                interactive: active,
                focusable: active && self.focusable,
            },
        );
        cx.provide(&space, build)
    }

    fn dp(&self, value: f32) -> f32 {
        rounded(value, self.scale)
    }

    fn pair(&self, main: f32, cross: f32) -> [f32; 2] {
        if self.vertical {
            [cross, main]
        } else {
            [main, cross]
        }
    }

    fn line(&self) -> El {
        let line = if self.vertical { col() } else { row() };
        line.items_center()
            .shrink_by(0.0)
            .motion(Spring::NONE)
            .transition(Transition::none())
    }

    fn size(&self, element: El, length: f32, breadth: f32) -> El {
        let [w, h] = self.pair(length, breadth);
        element.size(w, h)
    }

    fn place(&self, element: El, start: f32, top: f32) -> El {
        let [x, y] = self.pair(start, top);
        element.absolute(x, y).motion(Spring::NONE)
    }

    fn measured<S: 'static>(&self, cx: &Cx<S>, key: &str) -> [f32; 2] {
        let [w, h] = cx
            .layout_size_in(self.scope, key)
            .unwrap_or([MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP; 2]);
        self.pair(w, h).map(|v| self.dp(v))
    }

    fn group(&self, key: &'static str, children: impl IntoIterator<Item = El>) -> El {
        // Rune's focusable flag only affects the element itself. Apply it to
        // direct controls and let AppBarRow handle its own inline actions.
        let children = children.into_iter().map(|el| {
            if self.focusable {
                el
            } else {
                el.focusable(false)
            }
        });
        self.line().key(key).w_fit().h_fit().children(children)
    }

    fn side<S: 'static>(
        &self,
        cx: &mut Cx<S>,
        key: &'static str,
        slot: Option<Slot<'_, S>>,
        [visible, breadth]: [f32; 2],
        from_end: bool,
        expanded: bool,
    ) -> Option<El> {
        let build = slot?;
        let mut clip = self
            .size(self.line(), visible, breadth)
            .clip_rounded(0.0)
            .a11y_clip();
        if from_end {
            clip = clip.justify_end();
        }
        if !expanded || visible == 0.0 {
            clip = clip.inert().a11y_hidden();
        }
        Some(clip.child(self.group(key, build(cx))))
    }
}

impl<S: 'static> Toolbar<'_, S> {
    pub(super) fn render<I: IntoIterator<Item = El>>(
        self,
        cx: &mut Cx<S>,
        state: &FloatingToolbarState,
        build: impl FnOnce(&mut Cx<S>) -> I,
    ) -> Result<El, RippleError> {
        let theme = ThemeValues::current(cx);
        let colors = self
            .colors
            .unwrap_or_else(|| FloatingToolbarColors::standard(&theme.color_scheme));
        let shape = self
            .shape
            .unwrap_or_else(|| theme.shapes.get(ShapeRole::Full));
        let reader = self.exploration || cx.system_screen_reader();
        let scroll = self.scroll.filter(|_| !reader);
        let expanded = state.effective_expanded(self.expanded, reader);
        let has_fab = matches!(self.content, Content::Fab(_));
        let scale = layout_scale(cx);
        let scope = format!(
            "{}-{}",
            state.0.surface.layout_key(),
            state.0.identity.get()
        );
        let mut axis = Axis {
            vertical: self.vertical,
            scale,
            scope: &scope,
            state,
            focusable: true,
        };
        let dp = |v| rounded(v, scale);
        let has_sides = matches!(
            self.content,
            Content::Groups {
                leading: Some(_),
                ..
            } | Content::Groups {
                trailing: Some(_),
                ..
            }
        );
        let spatial = self
            .spec
            .unwrap_or_else(|| theme.motion(MotionRole::FastSpatial));
        let effects = theme.motion(MotionRole::DefaultEffects);
        let balance = !(has_fab || expanded && has_sides)
            && self.alignment_lines[0] != self.alignment_lines[1];
        let ([progress, inset], mut wake) = state.sync(
            cx,
            [f32::from(expanded), f32::from(balance)],
            [spatial, effects],
        )?;
        let inset = if expanded
            && matches!(
                self.content,
                Content::Groups {
                    leading: Some(_),
                    trailing: Some(_)
                }
            ) {
            0.0
        } else {
            inset
        };
        let [start, top, end, bottom] = self.padding.map(dp);
        let [pad_main, pad_cross] = axis.pair(start + end, top + bottom);
        let [left_line, top_line] = self.alignment_lines.map(dp);
        let [extra_main, extra_cross] = axis.pair(
            dp((top_line - left_line) * inset),
            dp((left_line - top_line) * inset),
        );
        let window = if self.vertical {
            cx.window_height()
        } else {
            cx.window_width()
        };
        let max = dp(self
            .max_extent
            .unwrap_or(window - 2.0 * Defaults::SCREEN_OFFSET_DP));
        let min_cross = dp(Defaults::CONTAINER_SIZE_DP);
        let fab_small = dp(Defaults::FAB_SIZE_DP);
        let fab_large = dp(Defaults::COLLAPSED_FAB_SIZE_DP);
        let fab_space = if has_fab {
            fab_small + dp(Defaults::TOOLBAR_TO_FAB_GAP_DP)
        } else {
            0.0
        };
        let limit = (max - fab_space).max(0.0);
        let (leading, trailing, fab) = match self.content {
            Content::Groups { leading, trailing } => {
                state.0.fab.clear();
                let show = expanded || progress > 0.0;
                (leading.filter(|_| show), trailing.filter(|_| show), None)
            }
            Content::Fab(fab) => (None, None, Some(fab)),
        };

        // Resolve the allocation and exit before building any action slot. An
        // overflow menu lives in a portal and must close in the same build that
        // makes its trigger inert. Rune settles the size reads on first layout.
        let side_size = |present, key| {
            if present {
                let [length, breadth] = axis.measured(cx, key);
                [dp(length * progress.max(0.0)), breadth]
            } else {
                [0.0; 2]
            }
        };
        let before = side_size(leading.is_some(), "toolbar-leading");
        let after = side_size(trailing.is_some(), "toolbar-trailing");
        let [center, center_cross] = axis.measured(cx, "toolbar-main");
        let side_extent = before[0] + after[0];
        let bar_length = center + extra_main * 2.0 + side_extent;
        let bar_cross = (center_cross + extra_cross * 2.0)
            .max(before[1])
            .max(after[1]);
        let full = (bar_length + pad_main).min(limit);
        let cross = (bar_cross + pad_cross).max(min_cross);
        let length = if has_fab && progress < 1.0 {
            // The intrinsic measurement and outer allocation stay fixed while
            // the viewport reveals the strip toward its remote edge.
            (((full * scale).round() * progress.max(0.0)).trunc() / scale).min(full)
        } else {
            full
        };
        let in_view = (length - pad_main).max(0.0);
        let total = if has_fab {
            (full + fab_space).max(fab_large)
        } else {
            full
        };
        let breadth = if has_fab { cross.max(fab_large) } else { cross };
        let direction = button_direction(cx);
        let [width, height] = axis.pair(total, breadth);
        let mut strip = axis.size(axis.line(), total, breadth).key(axis.scope);
        let drag = if let Some(behavior) = scroll {
            let horizontal = matches!(behavior.exit_direction, Edge::Start | Edge::End);
            let positive = matches!(behavior.exit_direction, Edge::End | Edge::Bottom);
            let distance = if horizontal { width } else { height };
            let snap = behavior.snap_animation_spec.unwrap_or(effects);
            snap.validate()?;
            wake |= state
                .0
                .exit
                .sync_toolbar(cx, distance + dp(behavior.edge_distance_dp), snap);
            let delta = dp(-state.offset()) * if positive { 1.0 } else { -1.0 };
            let reverse = positive ^ (horizontal && direction == LayoutDirection::Rtl);
            // Layout translation keeps portal anchors aligned with the strip.
            strip = if horizontal {
                strip.absolute(delta, 0.0)
            } else {
                strip.absolute(0.0, delta)
            };
            Some((horizontal, reverse))
        } else {
            state.0.exit.clear();
            None
        };

        // The exit range also includes the resting edge inset. Compare each
        // target's far edge with the parent edge in logical device pixels.
        let travel = dp(-state.offset());
        let visible = |origin: [f32; 2], size: [f32; 2]| {
            scroll.is_none_or(|behavior| {
                let [x, y] = origin;
                let [w, h] = size;
                let distance = match behavior.exit_direction {
                    Edge::Start => x + w,
                    Edge::End => width - x,
                    Edge::Top => y + h,
                    Edge::Bottom => height - y,
                };
                travel < dp(distance + dp(behavior.edge_distance_dp))
            })
        };
        let bar_start = if self.fab_first && has_fab {
            total - full
        } else {
            full - length
        };
        let bar_top = dp((breadth - cross) / 2.0);
        let [x, y] = axis.pair(bar_start, bar_top);
        let actions_active = (!has_fab || expanded)
            && in_view > 0.0
            && visible([x + start, y + top], axis.pair(in_view, cross - pad_cross));
        // Only the overloads without a FAB suppress focus during partial exit.
        axis.focusable = actions_active && (has_fab || state.offset() == 0.0);
        let bar = state.0.surface.provide(
            cx,
            colors.toolbar_container,
            Some(colors.toolbar_content),
            0.0,
            |cx, _| {
                // Each adaptive slot reserves the other two groups.
                let budget = limit - pad_main - extra_main * 2.0;
                let leading_group = axis.provide(
                    cx,
                    0,
                    budget - center - after[0],
                    actions_active && expanded && before[0] > 0.0,
                    |cx| {
                        axis.side(
                            cx,
                            "toolbar-leading",
                            leading,
                            before,
                            self.vertical || !expanded,
                            expanded,
                        )
                    },
                );
                let trailing_group = axis.provide(
                    cx,
                    2,
                    budget - center - before[0],
                    actions_active && expanded && after[0] > 0.0,
                    |cx| {
                        axis.side(
                            cx,
                            "toolbar-trailing",
                            trailing,
                            after,
                            !self.vertical && expanded,
                            expanded,
                        )
                    },
                );
                let actions = axis.provide(cx, 1, budget - side_extent, actions_active, build);
                let mut content = axis.line().w_fit().h_fit();
                if let Some(group) = leading_group {
                    content = content.child(group);
                }
                let [px, py] = axis.pair(extra_main, extra_cross);
                content = content.child(
                    axis.line()
                        .key("toolbar-center")
                        .px(px)
                        .py(py)
                        .child(axis.group("toolbar-main", actions)),
                );
                if let Some(group) = trailing_group {
                    content = content.child(group);
                }
                content
            },
        );

        let mut content = if has_fab || bar_length > in_view {
            let viewport = if self.vertical {
                state.0.viewport.view(cx, bar)
            } else {
                state.0.viewport.view_x(cx, bar).scroll_x_wheel(true)
            };
            axis.size(viewport, in_view, (cross - pad_cross).max(0.0))
                .items_center()
                .scroll_mouse_drag(true)
        } else {
            bar
        };
        if !actions_active {
            content = content.inert().a11y_hidden();
        }

        // Resolve the native shape at the actual reveal size. Keep the
        // measurement subtree mounted at zero width but remove it from input.
        let bounds = axis.pair(length.max(axis.scale.recip()), cross);
        let corners = shape
            .rune_element_corners(bounds)
            .map_err(RippleError::Shape)?;
        let inner = axis
            .size(axis.line(), length, cross)
            .justify_center()
            .pl(start)
            .pr(end)
            .pt(top)
            .pb(bottom)
            .corners(corners)
            .clip_corners(corners)
            .a11y_clip()
            .child(content);
        let mut surface = axis
            .size(el(), length, cross)
            .key("toolbar-surface")
            .corners(corners)
            .fill(colors.toolbar_container)
            .hit()
            .on_hover_handler(TxHandler::any(|tx| tx.live_only()))
            .child(inner);
        let [low, high] = self.elevations.unwrap_or([
            Defaults::COLLAPSED_ELEVATION_DP,
            if has_fab {
                Defaults::EXPANDED_ELEVATION_WITH_FAB_DP
            } else {
                Defaults::EXPANDED_ELEVATION_DP
            },
        ]);
        let elevation = low + (high - low) * progress.clamp(0.0, 1.0);
        if !elevation.is_finite() || !(2.0 * elevation).is_finite() {
            return Err(RippleError::InvalidSize);
        }
        if length == 0.0 {
            surface = surface.inert().a11y_hidden().opacity(0.0);
        } else if elevation > 0.0 {
            surface = surface.shadow(
                elevation,
                2.0 * elevation,
                material_copy_alpha(rune::Color::BLACK, 0.24),
            );
        }
        // The fixed allocation includes the gap and the unrevealed strip.
        // Only the visible surface and companion square should claim drags.
        // Rune cancels held drags when an ancestor goes inert, so disable
        // only the action descendants, leaving both drag owners live.
        let draggable = |element| match drag {
            Some((horizontal, reverse)) => {
                state.0.exit.bind_toolbar_drag(element, horizontal, reverse)
            }
            None => element,
        };
        if length > 0.0 {
            surface = draggable(surface);
        }
        strip = strip.child(axis.place(surface, bar_start, bar_top));
        let mut toolbar_visible = actions_active;
        if let Some(fab) = fab {
            // The reveal is bounded, but the FAB follows spring overshoot.
            let size = dp(Defaults::FAB_SIZE_DP
                + (Defaults::COLLAPSED_FAB_SIZE_DP - Defaults::FAB_SIZE_DP) * (1.0 - progress));
            if !size.is_finite() || size <= 0.0 {
                return Err(RippleError::InvalidSize);
            }
            let mut action = fab(cx, &state.0.fab, size, colors)?;
            let start = if self.fab_first { 0.0 } else { total - size };
            // Integer division toward zero also centers a button wider than
            // its default allocation during the collapse spring's overshoot.
            let extra_px = (breadth * scale).round() - (size * scale).round();
            let cross_offset = (extra_px * 0.5).trunc() / scale;
            let fab_visible = visible(axis.pair(start, cross_offset), [size; 2]);
            toolbar_visible |= fab_visible;
            if !fab_visible {
                action = action.inert().a11y_hidden();
            }
            let button = el()
                .size(size, size)
                .key("toolbar-fab")
                .center()
                .child(action);
            strip = strip.child(axis.place(draggable(button), start, cross_offset));
        }
        if wake {
            strip = strip.child(poll_after_build());
        }

        let mut owner = el()
            .size(width, height)
            .shrink_by(0.0)
            .motion(Spring::NONE)
            .role("toolbar")
            .expanded(expanded)
            .focus_group()
            .no_focus_follows();
        owner = if self.vertical {
            owner
                .orientation(Orientation::Vertical)
                .focus_group_axis(FocusGroupAxis::Vertical)
        } else {
            owner
                .orientation(Orientation::Horizontal)
                .focus_group_axis(FocusGroupAxis::Horizontal)
        };
        if cx.provided::<LayoutDirection>().is_some() {
            owner = owner.dir(if direction == LayoutDirection::Rtl {
                Direction::Rtl
            } else {
                Direction::Ltr
            });
        }
        let access = state.clone();
        let automatic = self.expanded || reader;
        owner = owner.a11y_action(
            "toolbar-expansion",
            self.action_labels[usize::from(expanded)].clone(),
            move |_: &mut S, tx| {
                // Release a forced collapse when the app or touch exploration
                // already requests expansion. Otherwise Expand must opt in.
                access.set_expanded_override(if expanded {
                    Some(false)
                } else {
                    (!automatic).then_some(true)
                });
                tx.instant();
            },
        );
        if !toolbar_visible {
            owner = owner.a11y_hidden();
        }
        Ok(state.attach(owner.child(strip)))
    }
}
