use rune::{Cx, El, Tx};
use rune_expressive::extended::{ChartPoint, TrendChart, TrendChartState};
use rune_expressive::{ButtonGroup, ColorScheme};

use super::{PERIODS, periods, section};
use crate::{State, demo_error};

pub(crate) struct TrendControls {
    chart: TrendChartState,
    periods: ButtonGroup,
    distances: Vec<ChartPoint>,
}

impl TrendControls {
    pub(crate) fn new() -> Self {
        let mut distances = Vec::new();
        for (i, km) in [
            2.7, 4.2, 3.8, 6.4, 5.7, 8.1, 7.2, 3.6, 0.0, 2.4, 4.0, 4.0, 6.7, 9.1, 4.8, 2.7, 3.2,
            5.3, 5.0, 7.4, 9.7, 2.6, 3.4, 3.8, 6.2, 5.1, 7.8, 8.9, 4.6,
        ]
        .into_iter()
        .enumerate()
        {
            // The tracker was offline on June 10. Keep its gap distinct from a rest day.
            if i == 9 {
                distances.push(ChartPoint::missing("10", "June 10").short_label("10"));
            }
            let day = (distances.len() + 1).to_string();
            distances
                .push(ChartPoint::new(day.as_str(), format!("June {day}"), km).short_label(day));
        }
        Self {
            chart: TrendChartState::new(),
            periods: ButtonGroup::connected(),
            distances,
        }
    }

    pub(crate) fn poll(&self, tx: &mut Tx) -> Result<bool, String> {
        let mut changed = self.chart.poll(tx).map_err(demo_error)?;
        changed |= self.periods.poll(tx).map_err(demo_error)?;
        Ok(changed)
    }

    pub(crate) fn clear(&self) {
        self.chart.clear();
        self.periods.clear();
    }
}

pub(crate) fn view(s: &State, cx: &mut Cx<State>, scheme: &ColorScheme) -> Result<El, String> {
    let controls = &s.trend;
    let period = s.demo.trend_period;
    let selector = periods(
        s,
        cx,
        &controls.periods,
        "Walking distance period",
        PERIODS,
        period,
        |s, i| {
            s.demo.trend_period = i;
            s.demo.record(format!("Walking distance · {}", PERIODS[i]));
        },
    )?;
    let points = &controls.distances;
    let start = if period == 0 { points.len() - 7 } else { 0 };
    let chart = TrendChart::new(&points[start..])
        .title("Walking distance")
        .unit("km")
        .maximum(10.0)
        .value_ticks(&[0.0, 5.0, 10.0])
        .format_value(|km| format!("{km:.1}"))
        .enabled(s.enabled)
        .header_action(selector)
        .view_with_state(cx, &controls.chart)
        .map_err(demo_error)?;
    Ok(section(scheme, "27", "Trend chart", None).child(chart))
}
