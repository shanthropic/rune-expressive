// SPDX-License-Identifier: Apache-2.0

//! The shared scale, input owner and presentation for one value per interval.

mod axes;
mod inspection;
mod scene;

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::fmt;
use std::rc::Rc;

use rune::{Color, Cx, El, Live, Spring, Tx, el};

use super::{ChartPoint, Host, View};
use crate::extended::ColumnChartDefaults as Column;
use crate::layout::MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP as MIN_TARGET;
use crate::{MeasurementToken as Space, MotionError, ThemeValues, TypographyRole as Role};
use axes::Axes;
use inspection::Inspection;
use scene::{Scene, Style, Target};

pub(in crate::extended) use axes::Bounds;

/// Rune's web mirror drops value text on a group. Preserve the observations
/// in its description for disabled plots and plots with a single interval.
pub(in crate::extended) fn static_plot(owner: El, values: &[String], note: Option<&str>) -> El {
    let owner = owner.role("group");
    let text = values.join("; ");
    if cfg!(target_arch = "wasm32") {
        owner.description(match note {
            Some(note) => format!("{note} {text}"),
            None => text,
        })
    } else {
        let owner = owner.a11y_value(text);
        match note {
            Some(note) => owner.description(note),
            None => owner,
        }
    }
}

type Format<'a> = Box<dyn Fn(f64) -> String + 'a>;
type Accessible<'a> = Box<dyn Fn(&str, Option<f64>) -> String + 'a>;

/// Invalid input or a presentation error in a point series.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrendChartError {
    InvalidLabel,
    DuplicateKey,
    InvalidValue,
    InvalidMaximum,
    InvalidTicks,
    InvalidGeometry,
    TextLayout,
    Motion(MotionError),
}

impl fmt::Display for TrendChartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidLabel => "chart labels, keys and formatted values must be nonempty",
            Self::DuplicateKey => "interval keys must be unique",
            Self::InvalidValue => "measurements must be finite and nonnegative",
            Self::InvalidMaximum => "maximum must be finite, positive and cover all measurements",
            Self::InvalidTicks => "scale ticks must increase strictly within the chart domain",
            Self::InvalidGeometry => "invalid plot dimensions, shape or color",
            Self::TextLayout => "could not measure chart text",
            Self::Motion(error) => return error.fmt(f),
        })
    }
}

impl From<MotionError> for TrendChartError {
    fn from(error: MotionError) -> Self {
        Self::Motion(error)
    }
}

impl std::error::Error for TrendChartError {}

pub struct PointChart<'a> {
    points: &'a [ChartPoint],
    pub title: String,
    pub unit: String,
    pub current_key: Option<String>,
    pub maximum: Option<f64>,
    pub value_ticks: &'a [f64],
    pub format_tick: Option<Format<'a>>,
    pub format_value: Format<'a>,
    pub format_accessible: Option<Accessible<'a>>,
    pub missing_text: String,
    pub empty_text: String,
    pub color: Option<Color>,
    pub plot_height: f32,
    pub gap: f32,
    pub enabled: bool,
    pub header_action: Option<El>,
}

impl<'a> PointChart<'a> {
    pub fn new(points: &'a [ChartPoint]) -> Self {
        Self {
            points,
            title: "Column chart".into(),
            unit: String::new(),
            current_key: None,
            maximum: None,
            value_ticks: &[],
            format_tick: None,
            format_value: Box::new(|v| v.to_string()),
            format_accessible: None,
            missing_text: "No measurement".into(),
            empty_text: "No data".into(),
            color: None,
            plot_height: Column::PLOT_HEIGHT,
            gap: Column::GAP,
            enabled: true,
            header_action: None,
        }
    }

    fn validate(&self) -> Result<f64, TrendChartError> {
        use TrendChartError::*;
        if self.title.trim().is_empty()
            || self.missing_text.trim().is_empty()
            || self.empty_text.trim().is_empty()
            || self
                .current_key
                .as_ref()
                .is_some_and(|s| s.trim().is_empty())
        {
            return Err(InvalidLabel);
        }
        if !self.plot_height.is_finite()
            || self.plot_height <= 0.
            || !self.gap.is_finite()
            || self.gap < 0.
            || self.color.is_some_and(|color| !valid_color(color))
        {
            return Err(InvalidGeometry);
        }
        let mut keys = HashSet::with_capacity(self.points.len());
        let mut largest = 0_f64;
        for point in self.points {
            if !point.label.valid() {
                return Err(InvalidLabel);
            }
            if !keys.insert(&point.label.key) {
                return Err(DuplicateKey);
            }
            if let Some(value) = point.value {
                if !value.is_finite() || value < 0. {
                    return Err(InvalidValue);
                }
                largest = largest.max(value);
            }
        }
        if self
            .maximum
            .is_some_and(|m| !m.is_finite() || m <= 0. || m < largest)
        {
            return Err(InvalidMaximum);
        }
        let maximum = self.maximum.unwrap_or(largest);
        let mut previous = -1.;
        for &tick in self.value_ticks {
            if !(0.0..=maximum).contains(&tick) || tick <= previous {
                return Err(InvalidTicks);
            }
            previous = tick;
        }
        Ok(maximum)
    }

    fn resting(&self) -> usize {
        self.points
            .iter()
            .position(|p| Some(&p.label.key) == self.current_key.as_ref())
            .or_else(|| self.points.iter().rposition(|p| p.value.is_some()))
            .unwrap_or(self.points.len() - 1)
    }

    pub fn view<S: 'static>(
        mut self,
        cx: &mut Cx<S>,
        state: &PointState,
        trend: bool,
    ) -> Result<El, TrendChartError> {
        let maximum = self.validate()?;
        let theme = ThemeValues::current(cx);
        let colors = &theme.color_scheme;
        let host = &state.0.host;
        let view = View::new(cx, &theme, host);
        host.card.provide(
            cx,
            colors.surface_container_low,
            Some(colors.on_surface),
            0.,
            |cx, bg| {
                let mut card = view.card(cx, bg, &self.title, self.header_action.take());
                let mut pending = false;
                if self.points.is_empty() {
                    state.0.scene.take();
                    state.0.inspection.take();
                    host.readout("", true);
                    card = card.child(if self.empty_text == "No data" {
                        view.empty(cx)
                    } else {
                        view.label(
                            cx,
                            Role::BodySmall,
                            &self.empty_text,
                            colors.on_surface_variant,
                        )
                    });
                } else {
                    let mut axes = Axes::new(cx, &view, &self, maximum, trend)?;
                    let style = Style::new(&view, bg, self.color, trend);
                    let target: Vec<_> = self
                        .points
                        .iter()
                        .map(|point| point.value.map(|v| fraction(v, maximum)))
                        .collect();
                    axes.layout.validate(&target, &style)?;

                    // Replace retained geometry only after every label, formatter and
                    // final shape in the proposed view has validated successfully.
                    let mut retained = state.0.scene.borrow_mut();
                    let resting = self.resting();
                    let mut inspection = state.0.inspection.get();
                    if !self.enabled || retained.is_none() {
                        inspection = Inspection::default();
                    } else if let Some(old) = retained.as_ref() {
                        inspection.remap(&old.keys, self.points, old.resting, resting);
                    }
                    let selected = inspection.index().unwrap_or(resting);
                    let reduced = cx.is_reduced_motion();
                    let target = Target {
                        layout: axes.layout,
                        scheme: theme.motion_scheme.clone(),
                        values: target,
                        style,
                        inspection,
                        resting,
                        selected,
                    };
                    let redraw = Scene::synchronize(&mut retained, self.points, target, reduced);
                    let scene = retained.as_ref().expect("nonempty chart");
                    state.0.inspection.set(inspection);
                    scene.publish(&state.0);
                    if redraw {
                        host.revision.bump();
                    }
                    host.readout(&axes.values[selected], reduced);
                    pending = scene.pending() || host.pending();
                    let plot = state
                        .plot(scene, view.minimum)
                        .children(axes.ticks.drain(..));
                    card = card.child(axes.readout(cx, &view, &self, selected)).child(
                        inspection::bind(
                            plot,
                            state,
                            &self,
                            axes.layout.rtl,
                            axes.accessible,
                            selected,
                        ),
                    );
                    if let Some(labels) = axes.labels {
                        card = card.child(labels);
                    }
                }
                let mounted = state.clone();
                Ok(host.attach(card, pending, move || mounted.clear()))
            },
        )
    }
}

fn valid_color(color: Color) -> bool {
    [color.r, color.g, color.b].into_iter().all(f32::is_finite) && (0.0..=1.).contains(&color.a)
}

fn fraction(value: f64, maximum: f64) -> f32 {
    if maximum > 0. {
        (value / maximum) as f32
    } else {
        0.
    }
}

#[derive(Clone)]
pub struct PointState(Rc<Inner>);

struct Inner {
    host: Host,
    scene: RefCell<Option<Scene>>,
    inspection: Cell<Inspection>,
    ring: Live<[f32; 4]>,
}

impl Default for PointState {
    fn default() -> Self {
        Self(Rc::new(Inner {
            host: Host::default(),
            scene: RefCell::default(),
            inspection: Cell::default(),
            ring: Live::new([0.; 4]),
        }))
    }
}

impl PointState {
    pub fn clear(&self) {
        self.0.scene.take();
        self.0.inspection.take();
        self.0.host.clear();
    }

    pub fn poll(&self, tx: &mut Tx) -> Result<bool, TrendChartError> {
        if self.0.host.visible(tx)
            && let Some(scene) = self.0.scene.borrow_mut().as_mut()
        {
            scene.poll(&self.0, tx)?;
        }
        Ok(false)
    }

    fn plot(&self, scene: &Scene, minimum: f32) -> El {
        let state = self.clone();
        let visual = el()
            .w_full()
            .h_full()
            .inert()
            .a11y_hidden()
            .motion(Spring::NONE)
            .shape_with_live(&self.0.host.revision, move |size, _, buffer| {
                match state.0.scene.borrow().as_ref() {
                    Some(scene) => scene.paint(buffer, size),
                    None => buffer,
                }
            });
        let mut plot = el()
            .key(&self.0.host.key)
            .w_full()
            .min_w(minimum)
            .min_h(minimum)
            .h(scene.layout.height)
            .motion(Spring::NONE)
            .child(visual);
        if let Some(ring) = scene.ring(&self.0) {
            plot = plot.child(ring);
        }
        plot
    }
}
