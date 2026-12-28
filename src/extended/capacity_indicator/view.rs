// SPDX-License-Identifier: Apache-2.0

use super::geometry::{Frame, Style};
use super::state::{Inspection, LegendChip};
use super::{
    CapacityIndicator, CapacityIndicatorDefaults as Defaults, CapacityIndicatorError as Error,
    CapacityIndicatorLayout as Layout, CapacityIndicatorState,
};
use crate::extended::visualization::View;
use crate::{
    FilterChip, FilterChipDefaults, MeasurementToken as Space, TextStyleScope, ThemeValues,
    TypographyRole as Role,
};
use rune::text::{RichLayoutOptions, measure_with};
use rune::{Cx, El, LineHeightMode, LiveRegion, Spring, el, row};
use std::collections::HashMap;

struct Labels {
    usage: String,
    spoken: String,
    categories: Vec<(String, String)>,
}

impl CapacityIndicator<'_> {
    fn labels(&self, used: u64) -> Result<Labels, Error> {
        let with_unit = |phrase: String| -> Result<String, Error> {
            if phrase.trim().is_empty() {
                return Err(Error::InvalidLabel);
            }
            Ok(format!("{phrase} {}", self.unit).trim_end().to_owned())
        };
        let number = |n| {
            let label = (self.format_value)(n);
            if label.trim().is_empty() {
                Err(Error::InvalidLabel)
            } else {
                Ok(label)
            }
        };
        let usage = match &self.usage {
            Some(format) => format(used, self.capacity),
            None => format!("{} of {}", number(used)?, number(self.capacity)?),
        };
        if usage.trim().is_empty() {
            return Err(Error::InvalidLabel);
        }
        let spoken = with_unit((self.accessible_usage)(used, self.capacity))?;
        let mut categories = Vec::with_capacity(self.segments.len());
        for segment in self.segments {
            let label = match &self.category {
                Some(format) => format(&segment.label, segment.count),
                None => format!("{}: {}", segment.label, number(segment.count)?),
            };
            if label.trim().is_empty() {
                return Err(Error::InvalidLabel);
            }
            categories.push((
                label,
                with_unit((self.accessible_category)(&segment.label, segment.count))?,
            ));
        }
        Ok(Labels {
            usage,
            spoken,
            categories,
        })
    }

    /// Build inside the application's theme. Invalid inputs are rejected before
    /// replacing the retained plot, selection or keyed legend.
    pub fn view_with_state<S: 'static>(
        self,
        cx: &mut Cx<S>,
        state: &CapacityIndicatorState,
    ) -> Result<El, Error> {
        let ends = self.boundaries()?;
        let used = ends.last().copied().unwrap_or_default();
        let labels = self.labels(used)?;
        let theme = ThemeValues::current(cx);
        let colors = &theme.color_scheme;
        let host = &state.0.host;
        let view = View::new(cx, &theme, host);
        let scheme = *theme.motion_scheme;
        scheme.default_spatial.validate()?;
        scheme.fast_spatial.validate()?;
        scheme.fast_effects.validate()?;
        host.card.provide(
            cx,
            colors.surface_container_low,
            Some(colors.on_surface),
            0.,
            |cx, bg| {
                let minimum = view.minimum;
                let width = view.width(cx);
                let height = match self.layout {
                    Layout::Linear => minimum,
                    Layout::Grid => (width * Defaults::GRID_ROWS as f32
                        / Defaults::GRID_COLUMNS as f32)
                        .max(minimum),
                };
                let style = Style::new(&self, &view, bg, cx.env().scale);
                let target = Frame::new(self.layout, &ends, self.capacity);
                style.validate([width, height], &target)?;
                let reduced = cx.is_reduced_motion();
                let inspection =
                    state.inspection(self.segments, self.enabled, &style, &target, reduced);
                let readout = self
                    .segments
                    .iter()
                    .position(|s| Some(s.key.as_str()) == inspection.selected())
                    .map_or(&labels.usage, |i| &labels.categories[i].0);
                let reserved = labels.height(cx, &view, width, &self.unit)?;
                let legend = self.legend(cx, state, &style, &inspection, &labels, &view)?;
                let pending =
                    state.synchronize(self.segments, style, target, inspection, scheme, reduced);
                host.readout(readout, reduced);
                let headline = view
                    .headline(cx, readout, &self.unit)
                    .min_h(reserved)
                    .a11y_hidden();
                let retained = state.clone();
                let visual = el()
                    .w_full()
                    .h_full()
                    .motion(Spring::NONE)
                    .inert()
                    .a11y_hidden()
                    .shape_with_live(&host.revision, move |size, scale, buffer| {
                        match retained.0.scene.borrow().as_ref() {
                            Some(scene) => scene.draw(buffer, size, scale),
                            None => buffer,
                        }
                    });
                let mut plot = el()
                    .key(&host.key)
                    .motion(Spring::NONE)
                    .w_full()
                    .min_w(minimum)
                    .min_h(minimum)
                    // Rune's web mirror treats an interactive meter as a button
                    // and drops the range. Its progressbar preserves both values.
                    .role(if cfg!(target_arch = "wasm32") {
                        "progressbar"
                    } else {
                        "meter"
                    })
                    .read_only(true)
                    .focusable(false)
                    .label(self.title.clone())
                    .range_value(used as f64, 0., self.capacity as f64)
                    .a11y_value(labels.spoken)
                    .live_region(LiveRegion::Polite)
                    .child(visual);
                plot = match self.layout {
                    Layout::Linear => plot.h(height),
                    Layout::Grid => plot
                        .aspect_ratio(Defaults::GRID_COLUMNS as f32 / Defaults::GRID_ROWS as f32),
                };
                if self.enabled && used > 0 {
                    plot = state.bind_plot(plot);
                }
                let card = view
                    .card(cx, bg, &self.title, self.header_action)
                    .child(headline)
                    .child(plot)
                    .children(legend);
                let mounted = state.clone();
                Ok(host.attach(card, pending || host.pending(), move || mounted.clear()))
            },
        )
    }

    fn legend<S: 'static>(
        &self,
        cx: &mut Cx<S>,
        state: &CapacityIndicatorState,
        style: &Style,
        inspection: &Inspection,
        labels: &Labels,
        view: &View<'_>,
    ) -> Result<Option<El>, Error> {
        let mut row = row().w_full().flex_wrap().gap(Defaults::CHIP_GAP_DP);
        let palette = FilterChipDefaults::tonal_filter_chip_colors(&view.theme.color_scheme);
        let mut next = HashMap::with_capacity(self.segments.len());
        let mut chips = state.0.chips.borrow_mut();
        let mut start = 0;
        for (i, (segment, (label, semantic))) in
            self.segments.iter().zip(&labels.categories).enumerate()
        {
            let key = segment.key.clone();
            let chip = chips.get(&key).map(|c| c.state.clone()).unwrap_or_default();
            let activation = state.clone();
            let selected = inspection.pin.as_ref() == Some(&key);
            let first = segment.count > 0 && start == 0;
            start += segment.count; // The cumulative sum was checked before building.
            let last = segment.count > 0 && start == self.capacity;
            let tint = palette.resolve(self.enabled, selected).label;
            let target = FilterChip::new(label, selected)
                .enabled(self.enabled)
                .semantic_label(semantic)
                .leading_content(|_, side| style.swatch(i, first, last, side))
                .view_with_label_builder(
                    cx,
                    &chip,
                    |cx| view.label(cx, Role::LabelMedium, label, tint),
                    move |_| activation.toggle(&key),
                )?;
            let target_key = target
                .key_ref()
                .expect("FilterChip has a keyed target")
                .to_owned();
            row = row.child(if self.enabled {
                state.bind_chip(target, &segment.key)
            } else {
                target
            });
            next.insert(
                segment.key.clone(),
                LegendChip {
                    state: chip,
                    target: target_key,
                },
            );
        }
        for (key, chip) in chips.iter() {
            if !next.contains_key(key) {
                chip.state.clear();
            }
        }
        *chips = next;
        if self.enabled && !self.segments.is_empty() {
            row = state.bind_legend(row);
        }
        Ok((!self.segments.is_empty()).then_some(row))
    }
}

impl Labels {
    // Measure every possible headline with the same scaled fonts and line
    // heights used in View::headline. A wrapped preview cannot move its target.
    fn height<S: 'static>(
        &self,
        cx: &Cx<S>,
        view: &View<'_>,
        width: f32,
        unit: &str,
    ) -> Result<f32, Error> {
        let font = |role| {
            let style = view.theme.text_style(role);
            TextStyleScope::current(cx)
                .merge(style.as_override())
                .resolve_scaled_font(style.font, cx.system_text_scale(), cx.env().scale)
                .map_err(|_| Error::TextLayout)
        };
        let measure = |label: &str, font| {
            let options = RichLayoutOptions::new()
                .line_height_mode(LineHeightMode::Absolute)
                .wrap_anywhere();
            let (w, h) = measure_with(label, &[], font, None, options);
            let h = if w > width {
                measure_with(label, &[], font, Some(width), options).1
            } else {
                h
            };
            if w.is_finite() && h.is_finite() {
                Ok((w.ceil(), h.ceil()))
            } else {
                Err(Error::TextLayout)
            }
        };
        let value_font = font(Role::HeadlineMediumEmphasized)?;
        let (uw, uh) = if unit.is_empty() {
            (0., 0.)
        } else {
            measure(unit, font(Role::BodySmall)?)?
        };
        let gap = Space::Space75.dp();
        let mut height = 0_f32;
        for value in std::iter::once(&self.usage).chain(self.categories.iter().map(|c| &c.0)) {
            let (w, h) = measure(value, value_font)?;
            height = height.max(if !unit.is_empty() && w + gap + uw > width {
                h + gap + uh
            } else {
                h.max(uh)
            });
        }
        Ok(height)
    }
}
