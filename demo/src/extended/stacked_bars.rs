use rune::{Cx, El, Tx};
use rune_expressive::extended::{StackedBar, StackedBars, StackedBarsState, StackedSeries};
use rune_expressive::{
    ButtonGroup, ButtonGroupDefaults, ButtonGroupItem, ButtonSize, ColorScheme, MeasurementToken,
    ToggleButton,
};

use crate::{State, demo_error, panel};

const PERIODS: [&str; 2] = ["Week", "Month"];

#[derive(Default)]
pub(crate) struct Selection {
    period: usize,
}

pub(crate) struct Controls {
    chart: StackedBarsState,
    periods: ButtonGroup,
    series: [StackedSeries; 3],
    columns: [Vec<StackedBar>; 2],
}

impl Controls {
    pub(crate) fn new() -> Self {
        Self {
            chart: StackedBarsState::new(),
            periods: ButtonGroup::connected(),
            series: [
                StackedSeries::new("walk", "Walking"),
                StackedSeries::new("bike", "Cycling"),
                StackedSeries::new("run", "Running"),
            ],
            columns: columns(),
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

fn columns() -> [Vec<StackedBar>; 2] {
    // Each trailhead reports walks, rides, runs and cancellations for both periods.
    let reports = [
        ("Alder", [32, 18, 7, 2], [164, 62, 53, 8]),
        ("Birch", [47, 22, 16, 4], [125, 72, 55, 17]),
        ("Cove", [29, 14, 11, 1], [172, 61, 47, 6]),
        ("Drift", [21, 37, 9, 3], [79, 154, 48, 11]),
        ("Elm", [63, 24, 18, 5], [191, 97, 59, 16]),
        ("Fern", [38, 0, 15, 0], [136, 0, 96, 3]),
        ("Glen", [17, 14, 9, 2], [93, 73, 52, 8]),
        ("Heron", [53, 32, 25, 4], [209, 111, 81, 14]),
        ("Ivy", [37, 23, 12, 3], [211, 130, 63, 12]),
        ("Juniper", [28, 15, 18, 1], [106, 56, 97, 9]),
        ("Kite", [24, 29, 8, 2], [102, 154, 32, 6]),
        ("Larch", [51, 26, 15, 6], [146, 82, 56, 19]),
        ("Moss", [42, 19, 22, 2], [205, 65, 109, 13]),
        ("Narrows", [22, 0, 13, 1], [131, 0, 61, 4]),
        ("Otter", [38, 28, 9, 3], [127, 99, 31, 10]),
        ("Pine", [56, 38, 26, 5], [187, 136, 83, 15]),
        ("Quarry", [19, 32, 14, 2], [101, 183, 64, 11]),
        ("Reed", [36, 18, 22, 0], [125, 59, 81, 5]),
        ("Spruce", [47, 17, 19, 4], [229, 87, 115, 16]),
        ("Tor", [27, 13, 8, 1], [118, 85, 49, 7]),
    ];
    std::array::from_fn(|period| {
        reports
            .iter()
            .map(|&(name, week, month)| {
                let [walk, bike, run, cancelled] = [week, month][period].map(f64::from);
                StackedBar::new(name, format!("{name} trailhead"), [walk, bike, run])
                    .short_label(name)
                    .below(cancelled)
            })
            .collect()
    })
}

pub(crate) fn view(
    s: &State,
    cx: &mut Cx<State>,
    scheme: &ColorScheme,
    width: f32,
) -> Result<El, String> {
    let controls = &s.visits;
    let selected = &s.demo.visits;
    let header_width = width - 2.0 * (crate::PANEL_INSET + MeasurementToken::Space200.dp());
    let available = header_width - ButtonGroupDefaults::CONNECTED_SPACE_BETWEEN_DP;
    let member = (76.0 * cx.system_text_scale().max(1.0)).min((available / 2.0).max(48.0));
    let periods = controls
        .periods
        .view_single_select(
            cx,
            "Trail visit period",
            selected.period,
            &[ButtonGroupItem::new(member); 2],
            |i, checked| {
                ToggleButton::filled(PERIODS[i], checked)
                    .size(ButtonSize::ExtraSmall)
                    .enabled(s.enabled)
            },
            |state, i| {
                state.demo.visits.period = i;
                state.demo.record(format!("Trail visits · {}", PERIODS[i]));
            },
        )
        .map_err(demo_error)?;
    let chart = StackedBars::new(&controls.series, &controls.columns[selected.period])
        .title("Trail visits")
        .unit("visits")
        .below_label("Cancellations")
        .enabled(s.enabled)
        .header_action(periods)
        .view_with_state(cx, &controls.chart)
        .map_err(demo_error)?;
    Ok(panel(scheme, "26", "Stacked bars", width, None).child(chart))
}
