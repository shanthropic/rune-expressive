// SPDX-License-Identifier: Apache-2.0

//! Compare individual measurements with [`ColumnChart::new`] or contributions
//! to a total with [`ColumnChart::segmented`]. Retain a [`ColumnChartState`] per
//! chart and call its [`poll`](ColumnChartState::poll) from the app poll hook.
//! For custom and cut segment shapes, Rune's native inspection border follows
//! the rectangular bounds of the column.

mod data;
mod defaults;
mod inspection;
mod layout;
mod state;
mod view;

pub use data::ColumnChartError;
pub use data::ColumnSeries;
pub use data::SegmentedColumn;
pub use defaults::ColumnChartDefaults;
pub use state::ColumnChartState;

use crate::extended::ChartPoint;
use crate::extended::visualization::{View, cartesian::PointChart};
use crate::{ThemeValues, TypographyRole};
use data::Data;
use defaults::Style;
use layout::Frame;
use rune::{Color, Cx, El};
use state::{Scene, SegmentedState};
use view::SegmentedView;

type Formatter<'a> = Box<dyn Fn(f64) -> String + 'a>;
type Breakdown<'a> = Box<dyn Fn(&str, &[f64], Option<f64>) -> String + 'a>;
type SegmentedChart<'a> = ColumnChart<'a, Segmented<'a>>;

/// A themed chart of ordered intervals. The caller owns any period selector
/// and supplies the observations for the current period only.
///
/// Choose [`new`](Self::new) for a current interval and value or
/// [`segmented`](Self::segmented) for a fixed aggregate headline.
pub struct ColumnChart<'a, Mode = Single<'a>> {
    mode: Mode,
    title: String,
    unit: String,
    empty_text: Option<String>,
    gap: f32,
    enabled: bool,
    header_action: Option<El>,
    format_value: Formatter<'a>,
    custom_format: bool,
}

/// Single-value options selected by [`ColumnChart::new`].
pub struct Single<'a>(PointChart<'a>);

/// Series and lower metric options selected by [`ColumnChart::segmented`].
pub struct Segmented<'a> {
    series: &'a [ColumnSeries],
    bars: &'a [SegmentedColumn],
    below_label: Option<String>,
    below_color: Option<Color>,
    format_below: Option<Formatter<'a>>,
    format_total: Option<Formatter<'a>>,
    format_accessible: Option<Breakdown<'a>>,
}

impl<'a, Mode> ColumnChart<'a, Mode> {
    fn with_mode(mode: Mode) -> Self {
        Self {
            mode,
            title: "Column chart".into(),
            unit: String::new(),
            empty_text: None,
            gap: ColumnChartDefaults::GAP,
            enabled: true,
            header_action: None,
            format_value: Box::new(|v| v.to_string()),
            custom_format: false,
        }
    }

    /// Visible heading and accessible name.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = unit.into();
        self
    }

    /// Localize the message shown for an empty slice.
    pub fn empty_text(mut self, text: impl Into<String>) -> Self {
        self.empty_text = Some(text.into());
        self
    }

    /// Preferred space between columns in logical points.
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    /// Enable inspection. The caller controls the header action independently.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn header_action(mut self, action: El) -> Self {
        self.header_action = Some(action);
        self
    }

    /// Format measurements, totals and (by default) lower values.
    pub fn format_value(mut self, format: impl Fn(f64) -> String + 'a) -> Self {
        self.format_value = Box::new(format);
        self.custom_format = true;
        self
    }
}

impl<'a> ColumnChart<'a> {
    /// Show one value per interval. Missing intervals keep their place.
    /// A completed touch inspection persists until a repeat tap, Escape,
    /// removal of the inspected key or a change of resting interval.
    pub fn new(points: &'a [ChartPoint]) -> Self {
        Self::with_mode(Single(PointChart::new(points)))
    }

    /// Show contributions from the baseline up in series order. Colors cycle
    /// through `primary`, `secondary` and `tertiary` unless overridden with
    /// [`ColumnSeries::color`]. The headline sums all upper contributions.
    /// Inspection shows the two largest positive contributions and reports
    /// every series to accessibility. Touch inspection ends on release.
    pub fn segmented(
        series: &'a [ColumnSeries],
        columns: &'a [SegmentedColumn],
    ) -> ColumnChart<'a, Segmented<'a>> {
        ColumnChart::with_mode(Segmented {
            series,
            bars: columns,
            below_label: None,
            below_color: None,
            format_below: None,
            format_total: None,
            format_accessible: None,
        })
    }

    /// Rest on this key, falling back to the last measurement if absent.
    pub fn current_key(mut self, key: impl Into<String>) -> Self {
        self.mode.0.current_key = Some(key.into());
        self
    }

    /// Use a fixed positive upper bound covering every measurement.
    pub fn maximum(mut self, maximum: f64) -> Self {
        self.mode.0.maximum = Some(maximum);
        self
    }

    /// Label the value axis at increasing values within the plot scale.
    pub fn value_ticks(mut self, ticks: &'a [f64]) -> Self {
        self.mode.0.value_ticks = ticks;
        self
    }

    /// Format axis labels independently of the headline.
    pub fn format_tick(mut self, format: impl Fn(f64) -> String + 'a) -> Self {
        self.mode.0.format_tick = Some(Box::new(format));
        self
    }

    /// Localize the readout for an interval without a measurement.
    pub fn missing_text(mut self, text: impl Into<String>) -> Self {
        self.mode.0.missing_text = text.into();
        self
    }

    /// Format a full accessible phrase from the interval label and raw value.
    pub fn format_accessible(mut self, format: impl Fn(&str, Option<f64>) -> String + 'a) -> Self {
        self.mode.0.format_accessible = Some(Box::new(format));
        self
    }

    /// Override the foreground fill for every measured interval.
    pub fn color(mut self, color: Color) -> Self {
        self.mode.0.color = Some(color);
        self
    }

    /// Set the track height in logical points.
    pub fn plot_height(mut self, height: f32) -> Self {
        self.mode.0.plot_height = height;
        self
    }

    /// Build a single-value chart, retaining the last valid state on error.
    pub fn view_with_state<S: 'static>(
        self,
        cx: &mut Cx<S>,
        state: &ColumnChartState,
    ) -> Result<El, ColumnChartError> {
        let mut chart = self.mode.0;
        chart.title = self.title;
        chart.unit = self.unit;
        if let Some(text) = self.empty_text {
            chart.empty_text = text;
        }
        chart.enabled = self.enabled;
        chart.gap = self.gap;
        chart.header_action = self.header_action;
        chart.format_value = self.format_value;
        state.single(|inner| chart.view(cx, inner, false).map_err(Into::into))
    }
}

impl<'a> ColumnChart<'a, Segmented<'a>> {
    /// Reserve the independent lower region, even if every measurement is missing.
    pub fn below_label(mut self, label: impl Into<String>) -> Self {
        self.mode.below_label = Some(label.into());
        self
    }

    /// Override `on_surface_variant` for the lower bars and their inspection swatch.
    pub fn below_color(mut self, color: Color) -> Self {
        self.mode.below_color = Some(color);
        self
    }

    /// Format the lower metric separately from the upper series.
    pub fn format_below(mut self, format: impl Fn(f64) -> String + 'a) -> Self {
        self.mode.format_below = Some(Box::new(format));
        self.custom_format = true;
        self
    }

    /// Format the aggregate headline separately. The chart appends the unit.
    pub fn format_total(mut self, format: impl Fn(f64) -> String + 'a) -> Self {
        self.mode.format_total = Some(Box::new(format));
        self.custom_format = true;
        self
    }

    /// Localize the full accessible breakdown. Include the interval, total,
    /// every series in input order and the lower metric when present.
    pub fn format_accessible(
        mut self,
        format: impl Fn(&str, &[f64], Option<f64>) -> String + 'a,
    ) -> Self {
        self.mode.format_accessible = Some(Box::new(format));
        self.custom_format = true;
        self
    }

    /// Build inside the application's theme. Invalid data is rejected before
    /// the previous dataset or inspection position is replaced.
    pub fn view_with_state<S: 'static>(
        self,
        cx: &mut Cx<S>,
        state: &ColumnChartState,
    ) -> Result<El, ColumnChartError> {
        self.validate_options()?;
        state.segmented(|inner| self.view(cx, inner))
    }

    fn view<S: 'static>(
        self,
        cx: &mut Cx<S>,
        state: &SegmentedState,
    ) -> Result<El, ColumnChartError> {
        let theme = ThemeValues::current(cx);
        let colors = &theme.color_scheme;
        let view = SegmentedView {
            frame: View::new(cx, &theme, &state.0.host),
            state,
        };
        state.0.host.card.provide(
            cx,
            colors.surface_container_low,
            Some(colors.on_surface),
            0.,
            |cx, bg| {
                self.synchronize_data(cx, &view, bg)?;
                let cache = state.0.data.borrow();
                let data = cache.as_ref().expect("synchronized chart");
                let mut card = view.frame.card(cx, bg, &data.title, self.header_action);
                if data.bars.is_empty() {
                    card = card.child(match self.empty_text {
                        Some(message) => view.frame.label(
                            cx,
                            TypographyRole::BodySmall,
                            &message,
                            colors.on_surface_variant,
                        ),
                        None => view.frame.empty(cx),
                    });
                } else {
                    let scene = state.0.scene.borrow();
                    let scene = scene.as_ref().expect("nonempty chart");
                    let detail = view.detail(cx, data, scene);
                    let (plot, inline) = view.plot(data, scene, detail, self.enabled);
                    card = card
                        .child(view.frame.headline(cx, &data.text.headline, &self.unit))
                        .child(plot)
                        .child(view.axis(cx, data));
                    if let Some(detail) = inline {
                        card = card.child(detail);
                    }
                }
                Ok(state.attach(card))
            },
        )
    }

    fn validate_options(&self) -> Result<(), ColumnChartError> {
        if self.title.trim().is_empty()
            || self
                .empty_text
                .as_ref()
                .is_some_and(|s| s.trim().is_empty())
            || self
                .mode
                .below_label
                .as_ref()
                .is_some_and(|s| s.trim().is_empty())
        {
            return Err(ColumnChartError::InvalidLabel);
        }
        if !self.gap.is_finite()
            || self.gap < 0.
            || self
                .mode
                .series
                .iter()
                .filter_map(|s| s.color)
                .chain(self.mode.below_color)
                .any(|c| {
                    ![c.r, c.g, c.b, c.a].into_iter().all(f32::is_finite)
                        || !(0.0..=1.).contains(&c.a)
                })
        {
            return Err(ColumnChartError::InvalidGeometry);
        }
        Ok(())
    }

    fn synchronize_data<S: 'static>(
        &self,
        cx: &Cx<S>,
        view: &SegmentedView<'_>,
        bg: Color,
    ) -> Result<(), ColumnChartError> {
        let inner = &view.state.0;
        let mut cache = inner.data.borrow_mut();
        let mut inspection = *view.state.inspection().borrow();
        let changed = cache.as_ref().is_none_or(|old| !old.matches(self));
        let mut next = changed.then(|| Data::new(self)).transpose()?;
        let mut compatible = true;
        let mut total_changed = false;
        if let (Some(old), Some(new)) = (cache.as_ref(), next.as_ref()) {
            inspection.remap(old, new);
            compatible = old.same_order(self);
            total_changed = old.total != new.total;
        }
        if !self.enabled || self.mode.bars.is_empty() {
            inspection = Default::default();
        }
        let data = next
            .as_mut()
            .or(cache.as_mut())
            .expect("current or replacement data");
        let mut formatted = data.format(self)?;
        let mut scene = inner.scene.borrow_mut();
        let mut redraw = false;
        if data.bars.is_empty() {
            *scene = None;
        } else {
            let text = formatted.as_mut().unwrap_or(&mut data.text);
            let bounds = view.bounds(cx, text, self.gap, data.lower)?;
            let style = Style::new(
                view.frame.theme,
                self.mode.series,
                bg,
                self.mode.below_color,
            );
            let scheme = view.frame.theme.motion_scheme.clone();
            // Keep the numerical frame, selection and in-flight motion on
            // theme changes. Only a new dataset needs normalization.
            if let Some(current) = scene.as_mut() {
                if changed {
                    let target = Frame::new(data);
                    bounds.validate(&target, &style)?;
                    current.update_data(target, compatible, total_changed);
                    redraw = !compatible;
                } else if current.bounds != bounds || current.style.shape != style.shape {
                    bounds.validate(&current.bars.target, &style)?;
                }
                redraw |= current.update_style(bounds, style, scheme);
            } else {
                let target = Frame::new(data);
                bounds.validate(&target, &style)?;
                *scene = Some(Scene::new(bounds, target, style, scheme));
            }
            let current = scene.as_mut().expect("initialized scene");
            redraw |= current.select(inspection.index(), cx.is_reduced_motion());
            current.publish(inner);
        }
        data.title.clone_from(&self.title);
        if let Some(text) = formatted {
            data.text = text;
        }
        if let Some(next) = next {
            *cache = Some(next);
        }
        view.state.inspection().replace(inspection);
        if redraw {
            inner.host.revision.bump();
        }
        Ok(())
    }
}
