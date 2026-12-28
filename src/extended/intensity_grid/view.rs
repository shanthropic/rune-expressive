// SPDX-License-Identifier: Apache-2.0

use rune::{Color, Cx, El, LiveRegion, Spring, col, el, row};

use super::layout::{LABEL_GAP, Measurement, SWATCH};
use super::state::Scene;
use super::{
    IntensityGrid, IntensityGridCellLayout, IntensityGridDefaults as Defaults,
    IntensityGridError as Error, IntensityGridState, Style,
};
use crate::extended::visualization::{View, paint};
use crate::{MeasurementToken as Space, ShapeRole, TypographyRole as Role};

impl IntensityGrid<'_> {
    pub(super) fn build<S: 'static>(
        mut self,
        cx: &mut Cx<S>,
        state: &IntensityGridState,
        view: &View<'_>,
        background: Color,
        maximum: f64,
    ) -> Result<El, Error> {
        let inner = &state.0;
        let host = &inner.host;
        let colors = &view.theme.color_scheme;
        let style = Style::new(view.theme, self.color)?;
        let mut card = view.card(cx, background, &self.title, self.header_action.take());
        let mounted = state.clone();
        if self.values.is_empty() || self.mask.is_some_and(|m| !m.contains(&true)) {
            inner.scene.take();
            host.readout("", true);
            card = card.child(view.label(
                cx,
                Role::BodySmall,
                &self.empty_text,
                colors.on_surface_variant,
            ));
            return Ok(host.attach(card, false, move || mounted.clear()));
        }

        let measurement = Measurement::new(cx, view, &self, &style)?;
        let legend = self
            .show_legend
            .then(|| self.legend(cx, view, &style, maximum))
            .transpose()?;
        let reduced = cx.is_reduced_motion();
        Scene::sync(
            inner,
            &self,
            &measurement,
            style,
            self.levels(maximum),
            view.theme.motion_scheme.clone(),
            reduced,
        );
        host.readout(
            self.summary.as_deref().unwrap_or_default(),
            reduced || self.summary.is_none(),
        );
        if self.summary.is_some() || self.supporting_text.is_some() {
            let mut headline = row()
                .w_full()
                .items_center()
                .flex_wrap()
                .gap(Space::Space100.dp());
            if let Some(summary) = &self.summary {
                headline = headline.child(
                    view.headline(cx, summary, &self.unit)
                        .live_region(LiveRegion::Polite),
                );
            }
            if let Some(change) = &self.supporting_text {
                let badge = inner.change.provide(
                    cx,
                    colors.secondary_container,
                    Some(colors.on_secondary_container),
                    0.,
                    |cx, bg| {
                        let content = row()
                            .px(Space::Space100.dp())
                            .py(Space::Space25.dp())
                            .child(view.label(
                                cx,
                                Role::LabelMedium,
                                change,
                                colors.on_secondary_container,
                            ));
                        view.surface(content, ShapeRole::Full, bg)
                    },
                );
                headline = headline.child(badge);
            }
            card = card.child(headline);
        }
        let slot = inner.scene.borrow();
        let scene = slot.as_ref().expect("nonempty grid");
        let plot = self.plot(cx, state, view, &measurement, scene);
        let mut labels = None;
        if !measurement.column_labels.is_empty() {
            let mut axis = el()
                .w_full()
                .h(measurement.axis_height)
                .inert()
                .a11y_hidden();
            for (label, x, width) in &measurement.column_labels {
                axis = axis.child(
                    view.label(cx, Role::LabelSmall, label, colors.on_surface_variant)
                        .absolute(*x, 0.)
                        .w(*width)
                        .motion(Spring::NONE),
                );
            }
            labels = Some(axis);
        }
        if self.layout == IntensityGridCellLayout::Square {
            // Measure the viewport, never its overflowing child. Keep the axis
            // and cells in a single native scroller so they cannot drift apart.
            let width = measurement.bounds.size[0];
            let content = col()
                .w(width)
                .min_w(width)
                .h_fit()
                .motion(Spring::NONE)
                .gap(Space::Space100.dp())
                .child(plot)
                .children(labels);
            card = card.child(
                inner
                    .viewport
                    .view_x(cx, content)
                    .key(&host.key)
                    .w_full()
                    .min_w(view.minimum)
                    .h_fit()
                    .focusable(false)
                    .scroll_margin(Defaults::GAP_DP)
                    .scroll_mouse_drag(width > measurement.bounds.viewport),
            );
        } else {
            card = card.child(plot).children(labels);
        }
        if self.enabled {
            // Keep the outgoing label for the fade. The semantic cells already
            // expose every value, so this visual preview stays out of live regions.
            let (r, c) = scene.detail.unwrap_or(scene.inspection.cursor);
            let text = &measurement.details[r * self.columns.len() + c].text;
            card = card.child(
                view.label(cx, Role::LabelMediumEmphasized, text, colors.on_surface)
                    .w_full()
                    .h(measurement.detail_height)
                    .min_h(measurement.detail_height)
                    .inert()
                    .a11y_hidden()
                    .motion(Spring::NONE)
                    .live_opacity(&inner.opacity),
            );
        }
        Ok(host.attach(
            card.children(legend),
            scene.pending() || host.pending(),
            move || mounted.clear(),
        ))
    }

    fn legend<S: 'static>(
        &self,
        cx: &Cx<S>,
        view: &View<'_>,
        style: &Style,
        maximum: f64,
    ) -> Result<El, Error> {
        let color = view.theme.color_scheme.on_surface_variant;
        let (zero, upper) = self
            .legend_labels
            .clone()
            .unwrap_or_else(|| ((self.format_value)(0.), (self.format_value)(maximum)));
        if zero.trim().is_empty() || upper.trim().is_empty() {
            return Err(Error::InvalidLabel);
        }
        let mut scale = row()
            .gap(Defaults::GAP_DP)
            .flex_wrap()
            .justify_end()
            .a11y_hidden();
        let last = if maximum == 0. { 0 } else { 4 };
        for level in 0..=last {
            scale = scale.child(paint::swatch(
                &style.shape,
                view.direction,
                style.color(level as f32),
                SWATCH,
            ));
        }
        let mut legend = row()
            .w_full()
            .justify_end()
            .items_center()
            .flex_wrap()
            .gap(LABEL_GAP)
            .child(view.label(cx, Role::LabelMedium, &zero, color))
            .child(scale);
        if last != 0 {
            legend = legend.child(view.label(cx, Role::LabelMedium, &upper, color));
        }
        Ok(legend)
    }

    fn plot<S: 'static>(
        &self,
        cx: &Cx<S>,
        state: &IntensityGridState,
        view: &View<'_>,
        measurement: &Measurement,
        scene: &Scene,
    ) -> El {
        let inner = &state.0;
        let colors = &view.theme.color_scheme;
        let retained = state.clone();
        let visual = el()
            .w_full()
            .h_full()
            .inert()
            .a11y_hidden()
            .motion(Spring::NONE)
            .shape_with_live(
                &inner.host.revision,
                move |size, scale, buffer| match retained.0.scene.borrow().as_ref() {
                    Some(scene) => scene.paint(buffer, size, scale),
                    None => buffer,
                },
            );
        let bounds = measurement.bounds;
        let owner = match self.layout {
            IntensityGridCellLayout::Fill => el().key(&inner.host.key),
            IntensityGridCellLayout::Square => el().key(format!("{}:grid", inner.host.key)),
        };
        let mut owner = owner
            .role("grid")
            .label(&self.title)
            .row_count(bounds.rows)
            .column_count(bounds.columns)
            .disabled(!self.enabled)
            .focusable(self.enabled)
            .motion(Spring::NONE)
            .w_full()
            .min_w(view.minimum)
            .h(bounds.size[1])
            .min_h(bounds.size[1])
            .child(visual);

        for (r, label) in self.rows.iter().enumerate() {
            // Length-prefix the row key so punctuation in a key cannot alias a
            // different pair. The same keys survive reordering and translation.
            let key = scene.row_key(&inner.host.key, r);
            let [_, y, _, height] = measurement.layout.rect((r, 0));
            let mut line = row()
                .key(&key)
                .role("row")
                .row_index(r + 1)
                .focusable(false)
                .absolute(0., y)
                .w_full()
                .h(height)
                .items_center()
                .motion(Spring::NONE);
            if bounds.gutter > 0. {
                line = line.child(
                    view.label(
                        cx,
                        Role::LabelSmall,
                        label.display(),
                        colors.on_surface_variant,
                    )
                    .w(bounds.gutter - LABEL_GAP)
                    .a11y_hidden()
                    .inert(),
                );
            }
            for c in 0..bounds.columns {
                let index = r * bounds.columns + c;
                if self.mask.is_some_and(|mask| !mask[index]) {
                    continue;
                }
                let cell_key = scene.cell_key(&key, c);
                if self.enabled && scene.inspection.cursor == (r, c) {
                    owner = owner.active_descendant(&cell_key);
                }
                let [x, _, width, _] = measurement.layout.rect((r, c));
                let detail = &measurement.details[index];
                line = line.child(
                    el().key(cell_key)
                        .role("gridcell")
                        .row_index(r + 1)
                        .column_index(c + 1)
                        .label(detail.accessible.as_ref().unwrap_or(&detail.text))
                        .focusable(false)
                        .motion(Spring::NONE)
                        .absolute(x, 0.)
                        .unmirrored()
                        .size(width, height),
                );
            }
            owner = owner.child(line);
        }
        if !self.enabled {
            return owner;
        }
        let [_, _, w, h] = measurement.layout.rect((0, 0));
        let corners = scene
            .style
            .shape
            .rune_element_corners([w, h])
            .unwrap_or_default();
        let keyboard = scene.inspection.keyboard();
        let ring = el()
            .absolute(0., 0.)
            .unmirrored()
            .motion(Spring::NONE)
            .inert()
            .a11y_hidden()
            .live_rect(&inner.ring)
            .live_opacity(&inner.opacity)
            .corners(corners)
            .outline(
                if keyboard { 2. } else { 1. },
                1.,
                if keyboard {
                    colors.primary
                } else {
                    colors.outline
                },
            );
        state.bind(owner.child(ring))
    }
}
