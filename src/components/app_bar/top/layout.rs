// Copyright 2021, 2024, 2025 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! `TopAppBarMeasurePolicy`, using bounded flex rows and scoped layout reads.

use rune::{Color, Cx, Direction, Easing, El, Spring, TextStyle, TxHandler, col, row, text};

use super::super::{ActionSpace, BarClip, layout_scale, pixels, rounded};
use super::{
    Bar, Kind, Label, TopAppBarAlignment, TopAppBarColors, TopAppBarDefaults, TopAppBarScope,
};
use crate::theme::{TextStyleScope, ThemeValues, retained_value};
use crate::{ContentColor, LayoutDirection, TypographyRole};

const NAVIGATION: &str = "material-navigation";
pub(super) const ACTIONS: &str = "material-actions";
const VIEWPORTS: [&str; 2] = ["material-upper-row", "material-lower-row"];
const AREAS: [&str; 2] = ["material-upper-area", "material-lower-area"];
const TITLES: [&str; 2] = ["material-upper-title", "material-lower-title"];
const TOP_TITLE_ALPHA: Easing = Easing::cubic(0.8, 0.0, 0.8, 0.15);

type MetricsKey = (u64, (u64, u64));

fn metrics_key() -> Option<MetricsKey> {
    let stamp = rune::text::metrics_stamp()?;
    Some((rune::text::font_epoch(), stamp))
}

pub(super) struct BaselineMeasurement {
    metrics: MetricsKey,
    font: TextStyle,
    scale: f32,
    sample: Box<str>,
    below: f32,
}

struct RowLayout {
    height_px: f32,
    shift: f32,
    bottom: f32,
    padding: [f32; 4],
}

impl RowLayout {
    fn measure<S: 'static>(
        cx: &Cx<S>,
        scope: &TopAppBarScope,
        bar: &Bar<'_, S>,
        expanded: bool,
        requested: f32,
    ) -> Self {
        let scale = layout_scale(cx);
        let px = |dp| pixels(dp, scale);
        let padding = bar.padding.map(px);
        let [start_padding, top, end_padding, bottom] = padding;
        let [width, height] = cx
            .layout_size_in(&scope.key, TITLES[usize::from(expanded)])
            .unwrap_or_default();
        let height = px(height);
        let full = px(requested).max(height) + top + bottom;

        // Align within the full inset bar. AppBar.kt bounds the measured
        // width by both paddings, but tests collisions against the unpadded
        // slots and adds start padding on *either* collision. Move the whole
        // title area so its clip follows it without changing its constraints.
        let mut shift = 0.0;
        if bar.alignment != TopAppBarAlignment::Start {
            let available = px(cx
                .layout_with(&scope.key, |rect| rect[2])
                .unwrap_or_default());
            let width = px(width);
            let side = |key, minimum| {
                if expanded {
                    px(minimum)
                } else {
                    px(cx
                        .layout_in_with(&scope.key, key, |rect| rect[2])
                        .unwrap_or(minimum))
                }
            };
            let start = side(NAVIGATION, 12.0);
            let end = side(ACTIONS, 4.0);
            let align = |space: f32| match bar.alignment {
                TopAppBarAlignment::Center => space / 2.0,
                _ => space,
            };
            let aligned = align(available - width).round();
            let title_x = if aligned < start {
                start_padding + start
            } else if aligned + width > available - end {
                start_padding + available - end - width
            } else {
                aligned
            };
            let leading = start_padding + start;
            let slack = (available - leading - end - end_padding - width).max(0.0);
            shift = (title_x - leading - align(slack)) / scale;
        }

        let baseline_padding = match (expanded, bar.kind) {
            (true, Kind::Medium) => px(24.0),
            (true, Kind::Large) => px(28.0),
            _ => 0.0,
        };
        let bottom = if baseline_padding > 0.0 {
            let [title, subtitle] = bar.kind.roles(true);
            let (label, role) = match &bar.subtitle {
                Some(label) => (label, subtitle),
                None => (&bar.title, title),
            };
            (baseline_padding - px(label.below_baseline(cx, scope, role)))
                .max(0.0)
                .min(full - height)
        } else {
            0.0
        };
        Self {
            height_px: full,
            shift,
            bottom: bottom / scale,
            padding: padding.map(|v| v / scale),
        }
    }

    /// Keep the intrinsic title and icons at full size while the viewport
    /// shrinks around their center (upper) or along their top edge (lower).
    fn viewport(&self, content: El, expanded: bool, scale: f32) -> El {
        let [start, top, end, bottom] = self.padding;
        let mut viewport = col()
            .key(VIEWPORTS[usize::from(expanded)])
            .w_full()
            .h(self.height_px / scale)
            .min_h(0.0)
            .shrink_by(0.0)
            .items_stretch()
            .clip_rounded(0.0)
            .a11y_clip();
        viewport = if expanded {
            viewport.justify_end()
        } else {
            viewport.justify_center()
        };
        if self.height_px == 0.0 {
            viewport = viewport.inert().a11y_hidden();
        }
        viewport.child(
            content
                .shrink_by(0.0)
                .pl(start)
                .pr(end)
                .mt(top)
                .mb(bottom + self.bottom),
        )
    }
}

impl<S: 'static> Label<'_, S> {
    fn build(
        &mut self,
        cx: &mut Cx<S>,
        scope: &TextStyleScope,
        role: TypographyRole,
        color: Color,
        expanded: bool,
    ) -> El {
        let style = ThemeValues::current(cx).text_style(role);
        scope.provide_content_color(cx, color, style.as_override(), |cx| match self {
            Self::Text(value) => TextStyleScope::current(cx).apply_to(
                cx,
                text(value.as_str()).truncate().max_w_full(),
                style.font,
                color,
            ),
            Self::Custom(build) => build(cx, expanded),
        })
    }

    fn below_baseline(&self, cx: &Cx<S>, scope: &TopAppBarScope, role: TypographyRole) -> f32 {
        let style = ThemeValues::current(cx).text_style(role);
        let scale = layout_scale(cx);
        let Ok(font) = TextStyleScope::current(cx)
            .merge(style.as_override())
            .resolve_scaled_font(style.font, cx.system_text_scale(), scale)
        else {
            return 0.0;
        };
        // Rune exposes shaped line metrics, but no last-baseline query for
        // an arbitrary element tree. Use a reference line for custom slots.
        let sample = match self {
            Self::Text(value) => value.as_str(),
            Self::Custom(_) => "H",
        };
        let metrics = metrics_key();
        if let Some(cached) = scope.baseline.borrow().as_ref()
            && Some(cached.metrics) == metrics
            && cached.font == font
            && cached.scale == scale
            && cached.sample.as_ref() == sample
        {
            return cached.below;
        }

        let below = rune::text::measure_line_metrics(sample, font, None)
            .first()
            .map_or(0.0, |line| rounded(line.block_max - line.baseline, scale));
        // Shaping can start a fallback load or change the font collection.
        // Only retain measurements made with settled, unchanged fonts.
        if let Some(metrics) = metrics
            && metrics_key() == Some(metrics)
        {
            scope.baseline.replace(Some(BaselineMeasurement {
                metrics,
                font,
                scale,
                sample: sample.into(),
                below,
            }));
        } else {
            scope.baseline.take();
        }
        below
    }
}

impl<S: 'static> Bar<'_, S> {
    #[track_caller]
    pub(super) fn render(mut self, cx: &mut Cx<S>, scope: &TopAppBarScope) -> El {
        let single = self.kind == Kind::Single;
        let expanded = self
            .expanded
            .unwrap_or_else(|| self.kind.expanded_height(self.subtitle.is_some()));
        assert!(
            single || expanded >= self.collapsed,
            "expanded height must be at least the collapsed height"
        );
        let upper_height = if single { expanded } else { self.collapsed };
        let mut upper = RowLayout::measure(cx, scope, &self, false, upper_height);
        let mut lower = (!single)
            .then(|| RowLayout::measure(cx, scope, &self, true, expanded - self.collapsed));
        let scale = layout_scale(cx);
        let fraction = self.scroll.as_ref().map_or(0.0, |state| {
            let row = lower.as_mut().unwrap_or(&mut upper);
            state.sync(cx, row.height_px / scale);
            // Kotlin Float.roundToInt rounds negative ties toward positive infinity.
            let offset_px = (state.height_offset() * scale + 0.5).floor();
            row.height_px = (row.height_px + offset_px).max(0.0);
            state.collapsed_fraction().clamp(0.0, 1.0)
        });
        let colors = self
            .colors
            .unwrap_or_else(|| TopAppBarDefaults::top_app_bar_colors(cx));
        let [top, right, bottom, left] = self
            .insets
            .unwrap_or_else(|| TopAppBarDefaults::window_insets(cx))
            .map(|inset| rounded(inset, scale));
        let mut bar = col()
            .role("toolbar")
            .w_full()
            .shrink_by(0.0)
            .items_stretch()
            // Scroll geometry and the interpolated fill already represent the
            // current frame. Descendant controls can supply their own motion.
            .motion(Spring::NONE)
            .pl(left)
            .pr(right)
            .pt(top)
            .hit()
            // A hit rectangle alone doesn't block primary presses underneath.
            .on_hover_handler(TxHandler::any(|tx| tx.live_only()));
        if let Some(direction) = cx.provided::<LayoutDirection>() {
            bar = bar.dir(match *direction {
                LayoutDirection::Ltr => Direction::Ltr,
                LayoutDirection::Rtl => Direction::Rtl,
            });
        }
        // Preserve physical safe-area edges under inherited RTL. Children
        // still resolve their padding, placement and text direction logically.
        let mut rows = col().key(&scope.key).unmirrored().items_stretch();
        let top_row = self.row(cx, scope, colors, &upper, false, fraction);
        rows = rows.child(upper.viewport(top_row, false, scale));
        if bottom > 0.0 {
            // WindowInsetsPadding applies all four supplied sides to the
            // upper row, and only the horizontal sides to the second row.
            rows = rows.child(rune::el().h(bottom).inert().a11y_hidden());
        }
        if let Some(lower) = lower {
            let lower_row = self.row(cx, scope, colors, &lower, true, fraction);
            rows = rows.child(lower.viewport(lower_row, true, scale));
            scope.fill.take();
            bar = bar.fill(colors.container_color(fraction));
        } else {
            let overlapping = self
                .scroll
                .as_ref()
                .is_some_and(|state| state.overlapped_fraction() > 0.01);
            let target = if overlapping {
                colors.scrolled_container
            } else {
                colors.container
            };
            bar = scope.single_row_fill(cx, bar, target);
        }
        bar = bar.child(rows);
        if single && upper.height_px == 0.0 {
            // Keep any active drag attached through release at the limit.
            bar = bar.a11y_hidden();
        }
        match self.scroll {
            Some(state) => state.bind_drag(bar),
            None => bar,
        }
    }

    fn row(
        &mut self,
        cx: &mut Cx<S>,
        scope: &TopAppBarScope,
        colors: TopAppBarColors,
        layout: &RowLayout,
        expanded: bool,
        fraction: f32,
    ) -> El {
        let scale = layout_scale(cx);
        let dp = |v| rounded(v, scale);
        let side = dp(4.0);
        let mut navigation = row().w_fit().min_w(dp(12.0)).pl(side);
        let mut actions = row().w_fit().pr(side);
        let index = usize::from(expanded);
        let mut clip = BarClip {
            scope: &scope.key,
            origin_width: cx.layout_in_with(&scope.key, VIEWPORTS[index], |[x, y, w, _]| [x, y, w]),
            height_px: layout.height_px,
        };
        if !expanded {
            navigation = navigation.key(NAVIGATION);
            actions = actions.key(ACTIONS);
            if let Some(build) = self.navigation.take() {
                let color = retained_value(&scope.icons[0], ContentColor(colors.navigation_icon));
                let icon = cx.provide(&color, build);
                navigation = navigation.child(clip.slot(cx, NAVIGATION, icon, 0));
            }
            if let Some(build) = self.actions.take() {
                let color = retained_value(&scope.icons[1], ContentColor(colors.action_icon));
                // Measure the stable slot budget, independently of the previous
                // action count. A growing window can then restore hidden items.
                let width = clip.origin_width.map_or(cx.window_width(), |r| r[2]);
                let nav = cx
                    .layout_in_with(&scope.key, NAVIGATION, |r| r[2])
                    .unwrap_or(dp(12.0));
                let available =
                    (width - layout.padding[0] - layout.padding[2] - nav - side).max(0.0);
                let space = retained_value(
                    &scope.action_space,
                    ActionSpace {
                        vertical: false,
                        extent: available,
                        interactive: layout.height_px > 0.0,
                        focusable: true,
                    },
                );
                actions = actions
                    .child(cx.provide(&color, |cx| cx.provide(&space, |cx| build(cx, &clip))));
            }
        }
        // A narrow bar can leave the title area empty even when the row
        // itself is visible. Custom labels may contain focusable controls.
        if (matches!(self.title, Label::Custom(_))
            || matches!(self.subtitle, Some(Label::Custom(_))))
            && let Some([left, _, width]) = &mut clip.origin_width
            && let Some([x, w]) = cx.layout_in_with(&scope.key, AREAS[index], |r| [r[0], r[2]])
        {
            let right = (*left + *width).min(x + w);
            *left = left.max(x);
            *width = (right - *left).max(0.0);
        }
        let [title, subtitle] = self.kind.roles(expanded);
        let scopes = &scope.text[index];
        let mut labels = col().key(TITLES[index]).w_fit().shrink().px(side);
        let mut add_label = |label: &mut Label<'_, S>, i, role, color| {
            let content = label.build(cx, &scopes[i], role, color, expanded);
            if matches!(label, Label::Custom(_)) {
                clip.slot(cx, TITLES[index], content, i)
            } else {
                content
            }
        };
        labels = labels.child(add_label(&mut self.title, 0, title, colors.title));
        if let Some(label) = &mut self.subtitle {
            labels = labels.child(add_label(label, 1, subtitle, colors.subtitle));
        }
        if self.kind != Kind::Single {
            let alpha = if expanded {
                1.0 - fraction
            } else {
                TOP_TITLE_ALPHA.eval(fraction)
            };
            labels = labels.layer_opacity(alpha);
            // Compose switches title semantics at the halfway point, even
            // though the two asymmetric alpha curves cross elsewhere.
            if expanded == (fraction >= 0.5) {
                labels = labels.inert().a11y_hidden();
            }
        }
        let area = row()
            .key(AREAS[index])
            .grow(1.0)
            .min_w(0.0)
            .ml(layout.shift)
            .mr(-layout.shift)
            .clip_rounded(0.0)
            .a11y_clip();
        let area = match self.alignment {
            TopAppBarAlignment::Start => area.justify_start().child(labels.items_start()),
            TopAppBarAlignment::Center => area.justify_center().child(labels.items_center()),
            TopAppBarAlignment::End => area.justify_end().child(labels.items_end()),
        };
        row()
            .items_center()
            .child(navigation)
            .child(area)
            .child(actions)
    }
}
