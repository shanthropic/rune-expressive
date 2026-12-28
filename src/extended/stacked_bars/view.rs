// SPDX-License-Identifier: Apache-2.0

use rune::text::{RichLayoutOptions, measure_with};
use rune::{Color, Cx, Direction, El, LineHeightMode, Spring, col, el, row, text};

use super::data::Data;
use super::defaults::{CARD_INSET, DETAIL_GAP, DETAIL_INSET, ROW_GAP, SWATCH_SIZE};
use super::state::{Bounds, Scene};
use super::{StackedBarsError, StackedBarsState, inspection, layout, paint};
use crate::{
    LayoutDirection, MeasurementToken as Space, ShapeRole, TextStyleScope, ThemeValues,
    TypographyRole as Role,
};

pub(super) struct View<'a> {
    pub theme: &'a ThemeValues,
    pub state: &'a StackedBarsState,
    pub direction: LayoutDirection,
}

impl View<'_> {
    pub fn card<S: 'static>(
        &self,
        cx: &Cx<S>,
        background: Color,
        title: &str,
        action: Option<El>,
    ) -> El {
        let mut header = row()
            .w_full()
            .items_center()
            .justify_between()
            .flex_wrap()
            .gap(Space::Space100.dp())
            .child(self.label(
                cx,
                Role::TitleMedium,
                title,
                self.theme.color_scheme.on_surface,
            ));
        if let Some(action) = action {
            header = header.child(action);
        }
        let card = col()
            .w_full()
            .min_w(0.)
            .motion(Spring::NONE)
            .padding(CARD_INSET)
            .gap(Space::Space100.dp())
            .dir(match self.direction {
                LayoutDirection::Rtl => Direction::Rtl,
                LayoutDirection::Ltr => Direction::Ltr,
            })
            .child(header);
        self.surface(card, ShapeRole::LargeIncreased, background)
    }

    pub fn empty<S: 'static>(&self, cx: &Cx<S>) -> El {
        self.label(
            cx,
            Role::BodySmall,
            "No data",
            self.theme.color_scheme.on_surface_variant,
        )
    }

    pub fn headline<S: 'static>(&self, cx: &Cx<S>, total: &str, unit: &str) -> El {
        let colors = &self.theme.color_scheme;
        let mut headline = row()
            .items_center()
            .gap(Space::Space75.dp())
            .flex_wrap()
            .live_offset(&self.state.0.rise)
            .live_opacity(&self.state.0.fade)
            .label(format!("{total} {unit}").trim_end().to_owned())
            .child(
                self.label(cx, Role::HeadlineMediumEmphasized, total, colors.on_surface)
                    .a11y_hidden(),
            );
        if !unit.is_empty() {
            headline = headline.child(
                self.label(cx, Role::BodySmall, unit, colors.on_surface_variant)
                    .a11y_hidden(),
            );
        }
        headline
    }

    pub fn axis<S: 'static>(&self, cx: &Cx<S>, data: &Data) -> El {
        let mut axis = row()
            .w_full()
            .justify_between()
            .gap(Space::Space100.dp())
            .a11y_hidden();
        for (i, bar) in data.bars.iter().enumerate() {
            if i == 0 || i + 1 == data.bars.len() {
                let endpoint = bar.short.as_deref().unwrap_or(&bar.label);
                axis = axis.child(self.label(
                    cx,
                    Role::LabelSmall,
                    endpoint,
                    self.theme.color_scheme.on_surface_variant,
                ));
            }
        }
        axis
    }

    pub fn plot(&self, data: &Data, scene: &Scene, detail: El, enabled: bool) -> (El, Option<El>) {
        let inner = &self.state.0;
        let retained = self.state.clone();
        let visual = el()
            .w_full()
            .h_full()
            .inert()
            .a11y_hidden()
            .motion(Spring::NONE)
            .shape_with_live(&inner.revision, move |size, _, buffer| {
                match retained.0.scene.borrow().as_ref() {
                    Some(scene) => paint::plot(buffer, size, scene),
                    None => buffer,
                }
            });
        let colors = &self.theme.color_scheme;
        let focus = self.state.inspection().borrow().keyboard();
        let ring = el()
            .absolute(0., 0.)
            .unmirrored()
            .inert()
            .a11y_hidden()
            .motion(Spring::NONE)
            .live_rect(&inner.ring)
            .live_opacity(&inner.opacity)
            .corners(scene.ring_corners())
            .border(
                if focus { 2. } else { 1. },
                if focus {
                    colors.primary
                } else {
                    colors.outline
                },
            );
        let mut plot = el()
            .key(&inner.key)
            .motion(Spring::NONE)
            .w_full()
            .min_w(0.)
            .h(scene.bounds.size[1])
            .child(visual)
            .child(ring);
        let inline = if let Some(height) = scene.bounds.inline_height {
            Some(detail.h(height))
        } else {
            plot = plot.child(detail.absolute(0., 0.).unmirrored());
            None
        };
        (
            inspection::bind(plot, self.state, data, enabled, scene.bounds.rtl),
            inline,
        )
    }

    pub fn detail<S: 'static>(&self, cx: &mut Cx<S>, data: &Data, scene: &Scene) -> El {
        let inner = &self.state.0;
        let colors = &self.theme.color_scheme;
        let bounds = scene.bounds;
        let width = if bounds.inline_height.is_some() {
            bounds.size[0]
        } else {
            bounds.tip_width
        };
        // Keep the last column during the exit fade. The first column also
        // supplies content for the reserved, initially transparent detail area.
        let index = scene.detail.unwrap_or(0);
        inner.detail.provide(
            cx,
            colors.surface_container_high,
            Some(colors.on_surface),
            0.,
            |cx, background| {
                let mut content = col()
                    .w(width)
                    .padding(DETAIL_INSET)
                    .gap(ROW_GAP)
                    .motion(Spring::NONE)
                    .live_offset(&inner.offset)
                    .live_opacity(&inner.opacity)
                    .inert()
                    .a11y_hidden();
                for (lane, line) in &data.details[index] {
                    let mut item = row().gap(DETAIL_GAP).items_center();
                    let role = if let Some(lane) = *lane {
                        item = item.child(paint::swatch(&scene.style, lane, self.direction));
                        Role::LabelMedium
                    } else {
                        Role::LabelMediumEmphasized
                    };
                    content =
                        content.child(item.child(self.label(cx, role, line, colors.on_surface)));
                }
                self.surface(content, ShapeRole::Medium, background)
            },
        )
    }

    fn label<S: 'static>(&self, cx: &Cx<S>, role: Role, value: &str, color: Color) -> El {
        let style = self.theme.text_style(role);
        let mut resolved = TextStyleScope::current(cx).merge(style.as_override());
        resolved.color = Some(color);
        resolved.apply_to(
            cx,
            text(value.to_owned()).wrap_anywhere().shrink(),
            style.font,
            color,
        )
    }

    // Resolve cut corners and caller-defined paths at the final layout size.
    fn surface(&self, element: El, role: ShapeRole, color: Color) -> El {
        let shape = self.theme.shape(role);
        let direction = self.direction;
        element.shape_with(move |[w, h], _| {
            shape
                .try_to_rune([0., 0., w, h], direction, color)
                .unwrap_or_default()
        })
    }

    pub fn bounds<S: 'static>(
        &self,
        cx: &Cx<S>,
        data: &mut Data,
        gap: f32,
    ) -> Result<Bounds, StackedBarsError> {
        let width = cx
            .layout_with(&self.state.0.key, |r| r[2])
            .unwrap_or_else(|| (cx.window_width() - 2. * CARD_INSET).max(0.));
        let height = layout::plot_height(data.lower);
        let (tip_width, tip_height) = self.measure_detail(cx, data, width)?;
        let count = data.bars.len();
        let inline = 2. * (tip_width + Space::Space150.dp()) + width / count as f32 > width
            || tip_height > height;
        Ok(Bounds {
            size: [width, height],
            count,
            gap,
            rtl: self.direction == LayoutDirection::Rtl,
            lower: data.lower,
            tip_width,
            inline_height: inline.then_some(tip_height),
        })
    }

    fn measure_detail<S: 'static>(
        &self,
        cx: &Cx<S>,
        data: &mut Data,
        width: f32,
    ) -> Result<(f32, f32), StackedBarsError> {
        let font_for = |role| {
            let style = self.theme.text_style(role);
            TextStyleScope::current(cx)
                .merge(style.as_override())
                .resolve_scaled_font(style.font, cx.system_text_scale(), cx.env().scale)
                .map_err(|_| StackedBarsError::TextLayout)
        };
        let fonts = [
            font_for(Role::LabelMediumEmphasized)?,
            font_for(Role::LabelMedium)?,
        ];
        if let Some(cache) = &data.measurement
            && cache.fonts == fonts
            && cache.width == width
        {
            return Ok(cache.size);
        }
        let mut size = [0_f32; 2];
        for rows in &data.details {
            let mut height = 2. * DETAIL_INSET;
            for (series, value) in rows {
                let font = fonts[usize::from(series.is_some())];
                let options = RichLayoutOptions::new()
                    .line_height_mode(LineHeightMode::Absolute)
                    .wrap_anywhere();
                let inset = 2. * DETAIL_INSET
                    + if series.is_some() {
                        SWATCH_SIZE + DETAIL_GAP + ROW_GAP
                    } else {
                        Space::Space25.dp()
                    };
                let (w, h) = measure_with(value, &[], font, None, options);
                let limit = (width - inset).max(1.);
                let h = if w > limit {
                    measure_with(value, &[], font, Some(limit), options).1
                } else {
                    h
                };
                if !w.is_finite() || !h.is_finite() {
                    return Err(StackedBarsError::TextLayout);
                }
                size[0] = size[0].max(w.ceil() + inset);
                height += h.ceil().max(Space::Space150.dp()) + ROW_GAP;
            }
            size[1] = size[1].max(height);
        }
        let size = (size[0], size[1]);
        data.measurement = Some(DetailMeasurement { fonts, width, size });
        Ok(size)
    }
}

pub(super) struct DetailMeasurement {
    fonts: [rune::TextStyle; 2],
    width: f32,
    size: (f32, f32),
}
