// SPDX-License-Identifier: Apache-2.0

use rune::text::{RichLayoutOptions, measure_with};
use rune::{Cx, El, LineHeightMode, Shape, Spring, col, el, row};

use super::data::{Data, Formatted};
use super::defaults::{DETAIL_GAP, DETAIL_INSET, ROW_GAP, SWATCH_SIZE};
use super::state::{Bounds, Scene};
use super::{ColumnChartError, SegmentedState, inspection, layout};
use crate::extended::visualization::{View, paint};
use crate::{
    LayoutDirection, MeasurementToken as Space, ShapeRole, TextStyleScope, TypographyRole as Role,
};

pub(super) struct SegmentedView<'a> {
    pub frame: View<'a>,
    pub state: &'a SegmentedState,
}

fn paint_plot(mut buffer: Shape, size: [f32; 2], scene: &Scene) -> Shape {
    let layout = scene.bounds.layout(size);
    if layout.baseline[2] <= 0. || layout.baseline[3] <= 0. {
        return buffer;
    }
    let style = &scene.style;
    buffer = buffer.rect(layout.baseline, style.baseline);
    layout.segments(&scene.bars.current, |column, lane, rect| {
        let color = style.color(lane, scene.emphasis.current[column]);
        buffer = paint::mark(
            std::mem::take(&mut buffer),
            &style.shape,
            rect,
            layout.direction,
            color,
        );
    });
    buffer
}

impl SegmentedView<'_> {
    pub fn axis<S: 'static>(&self, cx: &Cx<S>, data: &Data) -> El {
        let mut axis = row()
            .w_full()
            .justify_between()
            .gap(Space::Space100.dp())
            .a11y_hidden();
        for (i, bar) in data.bars.iter().enumerate() {
            if i == 0 || i + 1 == data.bars.len() {
                axis = axis.child(self.frame.label(
                    cx,
                    Role::LabelSmall,
                    bar.interval.display(),
                    self.frame.theme.color_scheme.on_surface_variant,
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
            .shape_with_live(&inner.host.revision, move |size, _, buffer| match retained
                .0
                .scene
                .borrow()
                .as_ref()
            {
                Some(scene) => paint_plot(buffer, size, scene),
                None => buffer,
            });
        let colors = &self.frame.theme.color_scheme;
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
            .key(&inner.host.key)
            .motion(Spring::NONE)
            .w_full()
            .min_w(self.frame.minimum)
            .min_h(self.frame.minimum)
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
        let colors = &self.frame.theme.color_scheme;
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
                for (lane, line) in &data.text.details[index] {
                    let mut item = row().gap(DETAIL_GAP).items_center();
                    let role = if let Some(lane) = *lane {
                        item = item.child(paint::swatch(
                            &scene.style.shape,
                            self.frame.direction,
                            scene.style.color(lane, 0.),
                            SWATCH_SIZE,
                        ));
                        Role::LabelMedium
                    } else {
                        Role::LabelMediumEmphasized
                    };
                    content = content.child(item.child(self.frame.label(
                        cx,
                        role,
                        line,
                        colors.on_surface,
                    )));
                }
                self.frame.surface(content, ShapeRole::Medium, background)
            },
        )
    }

    pub fn bounds<S: 'static>(
        &self,
        cx: &Cx<S>,
        text: &mut Formatted,
        gap: f32,
        lower: bool,
    ) -> Result<Bounds, ColumnChartError> {
        let width = self.frame.width(cx);
        let height = layout::plot_height(lower).max(self.frame.minimum);
        let (tip_width, tip_height) = self.measure_detail(cx, text, width)?;
        let count = text.details.len();
        let inline = 2. * (tip_width + Space::Space150.dp()) + width / count as f32 > width
            || tip_height > height;
        Ok(Bounds {
            size: [width, height],
            count,
            gap,
            rtl: self.frame.direction == LayoutDirection::Rtl,
            lower,
            tip_width,
            inline_height: inline.then_some(tip_height),
        })
    }

    fn measure_detail<S: 'static>(
        &self,
        cx: &Cx<S>,
        text: &mut Formatted,
        width: f32,
    ) -> Result<(f32, f32), ColumnChartError> {
        let font_for = |role| {
            let style = self.frame.theme.text_style(role);
            TextStyleScope::current(cx)
                .merge(style.as_override())
                .resolve_scaled_font(style.font, cx.system_text_scale(), cx.env().scale)
                .map_err(|_| ColumnChartError::TextLayout)
        };
        let fonts = [
            font_for(Role::LabelMediumEmphasized)?,
            font_for(Role::LabelMedium)?,
        ];
        if let Some(cache) = &text.measurement
            && cache.fonts == fonts
            && cache.width == width
        {
            return Ok(cache.size);
        }
        let mut size = [0_f32; 2];
        for rows in &text.details {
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
                    return Err(ColumnChartError::TextLayout);
                }
                size[0] = size[0].max(w.ceil() + inset);
                height += h.ceil().max(Space::Space150.dp()) + ROW_GAP;
            }
            size[1] = size[1].max(height);
        }
        let size = (size[0], size[1]);
        text.measurement = Some(DetailMeasurement { fonts, width, size });
        Ok(size)
    }
}

#[derive(Clone, Copy)]
pub(super) struct DetailMeasurement {
    fonts: [rune::TextStyle; 2],
    width: f32,
    size: (f32, f32),
}
