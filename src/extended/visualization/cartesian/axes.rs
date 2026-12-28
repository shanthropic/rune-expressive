// SPDX-License-Identifier: Apache-2.0

use rune::text::{RichLayoutOptions, measure_with};
use rune::{Cx, Direction, El, LineHeightMode, Spring, col, el};

use super::{
    Column, MIN_TARGET, PointChart, Role, Space, TrendChartError as Error, View, fraction,
};
use crate::extended::trend_chart::TrendChartDefaults as Trend;
use crate::extended::visualization::Bands;
use crate::{LayoutDirection, TextStyleScope};

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Layout {
    pub width: f32,
    pub height: f32,
    data_height: f32,
    gutter: f32,
    inset: f32,
    gap: f32,
    count: usize,
    pub rtl: bool,
}

impl Layout {
    pub fn bounds(self, [width, height]: [f32; 2]) -> Bounds {
        let gutter = self.gutter.min((width - MIN_TARGET).max(0.));
        let data = self.data_height.min(height);
        Bounds {
            bands: Bands::new(width - gutter, self.inset, self.count, self.gap, self.rtl),
            origin: if self.rtl { 0. } else { gutter },
            top: (height - data) * 0.5,
            bottom: (height + data) * 0.5,
        }
    }

    pub fn measured(self) -> Bounds {
        self.bounds([self.width, self.height])
    }
}

pub(in crate::extended) struct Bounds {
    pub bands: Bands,
    pub origin: f32,
    pub top: f32,
    pub bottom: f32,
}

impl Bounds {
    pub fn center(&self, index: usize) -> f32 {
        self.origin + self.bands.center(index)
    }

    pub fn y(&self, fraction: f32) -> f32 {
        self.bottom - (self.bottom - self.top) * fraction
    }
}

pub(super) struct Axes {
    pub layout: Layout,
    pub labels: Option<El>,
    pub ticks: Vec<El>,
    pub values: Vec<String>,
    pub accessible: Vec<String>,
    label_height: f32,
    value_height: f32,
}

struct Tick {
    text: String,
    size: [f32; 2],
    fraction: f32,
}

impl Axes {
    pub fn new<S: 'static>(
        cx: &Cx<S>,
        view: &View<'_>,
        chart: &PointChart<'_>,
        maximum: f64,
        trend: bool,
    ) -> Result<Self, Error> {
        let width = view.width(cx);
        let scale_factor = cx.env().scale;
        if !width.is_finite() || !scale_factor.is_finite() || scale_factor <= 0. {
            return Err(Error::InvalidGeometry);
        }
        let rtl = view.direction == LayoutDirection::Rtl;
        let options = RichLayoutOptions::new()
            .line_height_mode(LineHeightMode::Absolute)
            .direction(if rtl { Direction::Rtl } else { Direction::Ltr })
            .wrap_anywhere();
        let measure = |font, text: &str, limit| {
            let (w, h) = measure_with(text, &[], font, limit, options);
            if !w.is_finite() || !h.is_finite() {
                return Err(Error::TextLayout);
            }
            Ok([w.ceil(), h.ceil()])
        };
        let font = |role| {
            let style = view.theme.text_style(role);
            TextStyleScope::current(cx)
                .merge(style.as_override())
                .resolve_scaled_font(style.font, cx.system_text_scale(), scale_factor)
                .map_err(|_| Error::TextLayout)
        };
        let axis = font(Role::LabelSmall)?;
        let label = font(Role::LabelMediumEmphasized)?;
        let value = font(Role::HeadlineMediumEmphasized)?;
        let unit = measure(font(Role::BodySmall)?, &chart.unit, Some(width))?;
        let mut label_height = 0_f32;
        let mut value_height = 0_f32;
        let mut values = Vec::with_capacity(chart.points.len());
        let mut accessible = Vec::with_capacity(chart.points.len());
        for point in chart.points {
            let name = &point.label.label;
            let text = point
                .value
                .map_or_else(|| chart.missing_text.clone(), &chart.format_value);
            let phrase = match &chart.format_accessible {
                Some(format) => format(name, point.value),
                None if point.value.is_some() => format!("{name}: {text} {}", chart.unit)
                    .trim_end()
                    .to_owned(),
                None => format!("{name}: {text}"),
            };
            if text.trim().is_empty() || phrase.trim().is_empty() {
                return Err(Error::InvalidLabel);
            }
            label_height = label_height.max(measure(label, name, Some(width))?[1]);
            let [w, mut h] = measure(value, &text, None)?;
            if w > width {
                h = measure(value, &text, Some(width))?[1];
            }
            if point.value.is_some() && !chart.unit.is_empty() {
                let gap = Space::Space75.dp();
                h = if w + gap + unit[0] > width {
                    h + gap + unit[1]
                } else {
                    h.max(unit[1])
                };
            }
            value_height = value_height.max(h);
            values.push(text);
            accessible.push(phrase);
        }

        let inset = if trend {
            Trend::MARKER_SIZE * 0.5 + Trend::LINE_WIDTH
        } else {
            Column::PLOT_INSET
        };
        let mut clearance = inset;
        let mut gutter = 0_f32;
        let format = chart.format_tick.as_ref().unwrap_or(&chart.format_value);
        let mut scale = Vec::with_capacity(chart.value_ticks.len());
        for &tick in chart.value_ticks {
            let text = format(tick);
            if text.trim().is_empty() {
                return Err(Error::InvalidLabel);
            }
            let size = measure(axis, &text, None)?;
            gutter = gutter.max(size[0] + Space::Space100.dp());
            clearance = clearance.max(size[1] * 0.5);
            scale.push(Tick {
                text,
                size,
                fraction: fraction(tick, maximum),
            });
        }
        if width - gutter < MIN_TARGET {
            scale.clear();
            gutter = 0.;
            clearance = inset;
        }
        let layout = Layout {
            width,
            height: (chart.plot_height + clearance * 2.).max(view.minimum),
            data_height: chart.plot_height,
            gutter,
            inset,
            gap: if trend { 0. } else { chart.gap },
            count: chart.points.len(),
            rtl,
        };
        if !layout.height.is_finite() || !(layout.height * scale_factor).is_finite() {
            return Err(Error::InvalidGeometry);
        }
        let bounds = layout.measured();
        let axis_label = |text: &str, x, y, w| {
            view.label(
                cx,
                Role::LabelSmall,
                text,
                view.theme.color_scheme.on_surface_variant,
            )
            .w(w)
            .absolute(x, y)
            .unmirrored()
            .motion(Spring::NONE)
            .inert()
            .a11y_hidden()
        };
        let mut ticks = Vec::new();
        let mut edge = 0.;
        let first = scale
            .first()
            .map(|t| bounds.y(t.fraction) - t.size[1] * 0.5);
        for (i, tick) in scale.iter().enumerate().rev() {
            let [w, h] = tick.size;
            let y = bounds.y(tick.fraction) - h * 0.5;
            if y < edge || (i != 0 && i + 1 != scale.len() && first.is_some_and(|top| y + h > top))
            {
                continue;
            }
            let start = gutter - Space::Space100.dp();
            let x = if layout.rtl { width - start } else { start - w };
            ticks.push(axis_label(&tick.text, x, y, w));
            edge = y + h;
        }

        // Work in logical order. Clamp the endpoints to the plot before
        // choosing a regular stride; reserve the last label whenever it fits.
        let available = width - gutter;
        let mut sizes = Vec::with_capacity(chart.points.len());
        let mut widest = 0_f32;
        for point in chart.points {
            let size = measure(axis, point.label.display(), None)?;
            widest = widest.max(size[0]);
            sizes.push(size);
        }
        let spacing = Space::Space50.dp();
        let stride = (((widest + spacing) / bounds.bands.pitch).ceil() as usize).max(1);
        let left = |i: usize| {
            let x = bounds.bands.center(i);
            let center = if layout.rtl { available - x } else { x };
            (center - sizes[i][0] * 0.5).clamp(0., (available - sizes[i][0]).max(0.))
        };
        let last = sizes.len() - 1;
        let mut axis_height = 0_f32;
        let mut axis_row = el().w_full().inert().a11y_hidden().motion(Spring::NONE);
        let mut end = 0.;
        for (i, &[w, h]) in sizes.iter().enumerate() {
            if w > available || (i != last && i % stride != 0) {
                continue;
            }
            let start = left(i);
            if start < end
                || (i != 0
                    && i != last
                    && sizes[last][0] <= available
                    && start + w + spacing > left(last))
            {
                continue;
            }
            let x = if layout.rtl {
                available - start - w
            } else {
                gutter + start
            };
            axis_row = axis_row.child(axis_label(chart.points[i].label.display(), x, 0., w));
            axis_height = axis_height.max(h);
            end = start + w + spacing;
        }
        let labels = (axis_height > 0.).then(|| axis_row.h(axis_height));
        Ok(Self {
            layout,
            labels,
            ticks,
            values,
            accessible,
            label_height,
            value_height,
        })
    }

    pub fn readout<S: 'static>(
        &self,
        cx: &Cx<S>,
        view: &View<'_>,
        chart: &PointChart<'_>,
        i: usize,
    ) -> El {
        let point = &chart.points[i];
        let unit = if point.value.is_some() {
            chart.unit.as_str()
        } else {
            ""
        };
        col()
            .w_full()
            .motion(Spring::NONE)
            .a11y_hidden()
            .child(
                view.label(
                    cx,
                    Role::LabelMediumEmphasized,
                    &point.label.label,
                    view.theme.color_scheme.on_surface_variant,
                )
                .min_h(self.label_height),
            )
            .child(
                view.headline(cx, &self.values[i], unit)
                    .min_h(self.value_height),
            )
    }
}
