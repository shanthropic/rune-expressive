//! Inspectable stacked columns with an optional, independently scaled lower metric.
//! Enable `extended`, retain a [`StackedBarsState`] per chart and call its
//! [`poll`](StackedBarsState::poll) from the application poll hook.

mod data;
mod defaults;
mod inspection;
mod layout;
mod motion;
mod paint;
mod state;
mod view;

pub use data::StackedBar;
pub use data::StackedBarsError;
pub use data::StackedSeries;
pub use state::StackedBarsState;

use crate::{LayoutDirection, MeasurementToken, ThemeValues};
use data::Data;
use defaults::Style;
use layout::Frame;
use rune::{Color, Cx, El};
use state::Scene;
use view::View;

type Formatter<'a> = Box<dyn Fn(f64) -> String + 'a>;

/// A themed chart with a fixed aggregate headline. The caller owns any
/// period selector and supplies columns for the current period only.
///
/// From the baseline up, series cycle through the active scheme's `primary`,
/// `secondary` and `tertiary`. [`StackedSeries::color`] overrides a single slot.
pub struct StackedBars<'a> {
    series: &'a [StackedSeries],
    bars: &'a [StackedBar],
    title: String,
    unit: String,
    below_label: Option<String>,
    below_color: Option<Color>,
    gap: f32,
    enabled: bool,
    header_action: Option<El>,
    format_value: Formatter<'a>,
    format_below: Option<Formatter<'a>>,
    custom_format: bool,
}

impl<'a> StackedBars<'a> {
    pub fn new(series: &'a [StackedSeries], columns: &'a [StackedBar]) -> Self {
        Self {
            series,
            bars: columns,
            title: "Stacked bars".into(),
            unit: String::new(),
            below_label: None,
            below_color: None,
            gap: MeasurementToken::Space75.dp(),
            enabled: true,
            header_action: None,
            format_value: Box::new(|v| v.to_string()),
            format_below: None,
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

    /// Reserve the lower region, including when every measurement is missing.
    pub fn below_label(mut self, label: impl Into<String>) -> Self {
        self.below_label = Some(label.into());
        self
    }

    /// Override `on_surface_variant` for the lower bars and their inspection swatch.
    pub fn below_color(mut self, color: Color) -> Self {
        self.below_color = Some(color);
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

    /// Format upper values, totals and (by default) lower values.
    pub fn format_value(mut self, format: impl Fn(f64) -> String + 'a) -> Self {
        self.format_value = Box::new(format);
        self.custom_format = true;
        self
    }

    pub fn format_below(mut self, format: impl Fn(f64) -> String + 'a) -> Self {
        self.format_below = Some(Box::new(format));
        self.custom_format = true;
        self
    }

    /// Build inside the application's theme. Invalid data is rejected before
    /// the previous dataset or inspection position is replaced.
    pub fn view_with_state<S: 'static>(
        self,
        cx: &mut Cx<S>,
        state: &StackedBarsState,
    ) -> Result<El, StackedBarsError> {
        self.validate_options()?;
        let theme = ThemeValues::current(cx);
        let colors = &theme.color_scheme;
        let direction = cx
            .provided::<LayoutDirection>()
            .map(|d| *d)
            .unwrap_or(LayoutDirection::Ltr);
        let view = View {
            theme: &theme,
            state,
            direction,
        };
        state.0.card.provide(
            cx,
            colors.surface_container_low,
            Some(colors.on_surface),
            0.,
            |cx, bg| {
                self.synchronize_data(cx, &view, bg)?;
                let cache = state.0.data.borrow();
                let data = cache.as_ref().expect("synchronized chart");
                let mut card = view.card(cx, bg, &data.title, self.header_action);
                if data.bars.is_empty() {
                    card = card.child(view.empty(cx));
                } else {
                    let total = (self.format_value)(data.total);
                    let scene = state.0.scene.borrow();
                    let scene = scene.as_ref().expect("nonempty chart");
                    let detail = view.detail(cx, data, scene);
                    let (plot, inline) = view.plot(data, scene, detail, self.enabled);
                    card = card
                        .child(view.headline(cx, &total, &self.unit))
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

    fn validate_options(&self) -> Result<(), StackedBarsError> {
        if self.title.trim().is_empty()
            || self
                .below_label
                .as_ref()
                .is_some_and(|s| s.trim().is_empty())
        {
            return Err(StackedBarsError::InvalidLabel);
        }
        if !self.gap.is_finite()
            || self.gap < 0.
            || self
                .series
                .iter()
                .filter_map(|s| s.color)
                .chain(self.below_color)
                .any(|c| ![c.r, c.g, c.b, c.a].into_iter().all(f32::is_finite))
        {
            return Err(StackedBarsError::InvalidGeometry);
        }
        Ok(())
    }

    fn synchronize_data<S: 'static>(
        &self,
        cx: &Cx<S>,
        view: &View<'_>,
        bg: Color,
    ) -> Result<(), StackedBarsError> {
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
        if !self.enabled || self.bars.is_empty() {
            inspection = Default::default();
        }
        let data = next
            .as_mut()
            .or(cache.as_mut())
            .expect("current or replacement data");
        data.format(self);
        let mut scene = inner.scene.borrow_mut();
        let mut redraw = false;
        if data.bars.is_empty() {
            *scene = None;
        } else {
            let bounds = view.bounds(cx, data, self.gap)?;
            let style = Style::new(view.theme, self.series, bg, self.below_color);
            let scheme = view.theme.motion_scheme.clone();
            // Keep the numerical frame, selection and in-flight motion on
            // theme changes. Only a new dataset needs normalization.
            if let Some(current) = scene.as_mut() {
                if changed {
                    let target = Frame::new(data);
                    bounds.validate(&target, &style)?;
                    current.update_data(target, compatible, total_changed);
                } else if current.bounds != bounds || current.style.shape != style.shape {
                    bounds.validate(&current.bars.target, &style)?;
                }
                redraw = current.update_style(bounds, style, scheme);
            } else {
                let target = Frame::new(data);
                bounds.validate(&target, &style)?;
                *scene = Some(Scene::new(bounds, target, style, scheme));
            }
            let current = scene.as_mut().expect("initialized scene");
            redraw |= current.select(inspection.index(), cx.is_reduced_motion());
            current.publish(inner);
        }
        if let Some(next) = next {
            *cache = Some(next);
        }
        view.state.inspection().replace(inspection);
        if redraw {
            inner.revision.bump();
        }
        Ok(())
    }
}
