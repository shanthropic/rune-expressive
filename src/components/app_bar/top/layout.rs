// Copyright 2021, 2024, 2025 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! `TopAppBarMeasurePolicy`, using bounded flex rows and scoped layout reads.

use rune::{Color, Cx, Direction, Easing, El, Spring, TextStyle, TxHandler, col, row, text};

use super::super::rounded;
use super::{
    Bar, Kind, Label, TopAppBarAlignment, TopAppBarColors, TopAppBarDefaults, TopAppBarScope,
};
use crate::theme::{TextStyleScope, ThemeValues, retained_value};
use crate::{ContentColor, LayoutDirection, TypographyRole};

const NAVIGATION: &str = "material-navigation";
const ACTIONS: &str = "material-actions";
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
    height: f32,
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
        let scale = cx.env().scale;
        let dp = |dp| rounded(dp, scale);
        let padding = bar.padding.map(dp);
        let [start, top, end, bottom] = padding;
        let [width, height] = cx
            .layout_size_in(&scope.key, TITLES[usize::from(expanded)])
            .unwrap_or_default();
        let height = dp(height);
        let full = dp(requested).max(height) + top + bottom;

        // Center relative to the full inset bar, then constrain to the free
        // interval. Opposite margins move the title without changing its
        // constraints, keeping the measured width stable across layout passes.
        let mut shift = 0.0;
        if bar.alignment == TopAppBarAlignment::Center {
            let available = cx
                .layout_with(&scope.key, |rect| rect[2])
                .unwrap_or_default();
            let side = |key, minimum| {
                if expanded {
                    minimum
                } else {
                    cx.layout_in_with(&scope.key, key, |rect| rect[2])
                        .unwrap_or(minimum)
                }
            };
            let leading = start + side(NAVIGATION, dp(12.0));
            let trailing = end + side(ACTIONS, dp(4.0));
            let slack = (available - leading - trailing - width).max(0.0);
            shift = (trailing - leading).clamp(-slack, slack) / 2.0;
        }

        let baseline_padding = match (expanded, bar.kind) {
            (true, Kind::Medium) => dp(24.0),
            (true, Kind::Large) => dp(28.0),
            _ => 0.0,
        };
        let bottom = if baseline_padding > 0.0 {
            let [title, subtitle] = bar.kind.roles(true);
            let (label, role) = match &bar.subtitle {
                Some(label) => (label, subtitle),
                None => (&bar.title, title),
            };
            (baseline_padding - label.below_baseline(cx, scope, role))
                .max(0.0)
                .min(full - height)
        } else {
            0.0
        };
        Self {
            height: full,
            shift,
            bottom,
            padding,
        }
    }

    /// Keep the intrinsic title and icons at full size while the viewport
    /// shrinks around their center (upper) or along their top edge (lower).
    fn viewport(&self, content: El, expanded: bool, offset: f32) -> El {
        let [start, top, end, bottom] = self.padding;
        let visible = (self.height + offset).max(0.0);
        let mut viewport = col()
            .w_full()
            .h(visible)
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
        if visible == 0.0 {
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
        let scale = cx.env().scale;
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
        let upper = RowLayout::measure(cx, scope, &self, false, upper_height);
        let lower = (!single)
            .then(|| RowLayout::measure(cx, scope, &self, true, expanded - self.collapsed));
        let range = lower.as_ref().unwrap_or(&upper).height;
        let scale = cx.env().scale;
        let (offset, fraction) = self.scroll.as_ref().map_or((0.0, 0.0), |state| {
            state.sync(cx, range);
            // Kotlin Float.roundToInt rounds negative ties toward positive infinity.
            let offset = (state.height_offset() * scale + 0.5).floor() / scale;
            (
                offset.clamp(-range, 0.0),
                state.collapsed_fraction().clamp(0.0, 1.0),
            )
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
        rows = rows.child(upper.viewport(top_row, false, if single { offset } else { 0.0 }));
        if bottom > 0.0 {
            // WindowInsetsPadding applies all four supplied sides to the
            // upper row, and only the horizontal sides to the second row.
            rows = rows.child(rune::el().h(bottom).inert().a11y_hidden());
        }
        if let Some(lower) = lower {
            let lower_row = self.row(cx, scope, colors, &lower, true, fraction);
            rows = rows.child(lower.viewport(lower_row, true, offset));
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
        if single && upper.height + offset == 0.0 {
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
        let dp = |v| rounded(v, cx.env().scale);
        let side = dp(4.0);
        let mut navigation = row().w_fit().min_w(dp(12.0)).pl(side);
        let mut actions = row().w_fit().pr(side);
        if !expanded {
            navigation = navigation.key(NAVIGATION);
            actions = actions.key(ACTIONS);
            if let Some(build) = self.navigation.take() {
                let color = retained_value(&scope.icons[0], ContentColor(colors.navigation_icon));
                navigation = navigation.child(cx.provide(&color, build));
            }
            if let Some(build) = self.actions.take() {
                let color = retained_value(&scope.icons[1], ContentColor(colors.action_icon));
                actions = actions.child(cx.provide(&color, build));
            }
        }
        let index = usize::from(expanded);
        let [title, subtitle] = self.kind.roles(expanded);
        let scopes = &scope.text[index];
        let mut labels =
            col()
                .key(TITLES[index])
                .w_fit()
                .shrink()
                .px(side)
                .child(
                    self.title
                        .build(cx, &scopes[0], title, colors.title, expanded),
                );
        if let Some(label) = &mut self.subtitle {
            labels = labels.child(label.build(cx, &scopes[1], subtitle, colors.subtitle, expanded));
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
        let area = row().grow(1.0).min_w(0.0).clip_rounded(0.0);
        let area = match self.alignment {
            TopAppBarAlignment::Start => area.justify_start().child(labels.items_start()),
            TopAppBarAlignment::Center => area
                .justify_center()
                .child(labels.items_center().ml(layout.shift).mr(-layout.shift)),
            TopAppBarAlignment::End => area.justify_end().child(labels.items_end()),
        };
        row()
            .items_center()
            .child(navigation)
            .child(area)
            .child(actions)
    }
}
