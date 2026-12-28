mod capacity_indicator;
mod column_chart;
mod intensity_grid;
mod trend_chart;

use rune::{Cx, El, col};
use rune_expressive::layout::MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP;
use rune_expressive::{
    ButtonGroup, ButtonGroupDefaults, ButtonGroupItem, ButtonSize, ColorScheme, MeasurementToken,
    MinimumInteractiveComponentSize, ToggleButton,
};

use crate::{State, demo_error, panel_header};

pub(super) use capacity_indicator::{
    CapacityControls, CapacitySelection, view as capacity_indicator,
};
pub(super) use column_chart::{ColumnControls, ColumnSelection, view as column_charts};
pub(super) use intensity_grid::{
    IntensityControls, IntensitySelection, range_menu, view as intensity_grid,
};
pub(super) use trend_chart::{TrendControls, view as trend_chart};

const DAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];
const WEEKS: [&str; 3] = ["Jun 15–21", "Jun 8–14", "Jun 1–7"];
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const PERIODS: [&str; 2] = ["Week", "Month"];

fn june_day(week: usize, weekday: usize) -> usize {
    15 + weekday - week * 7
}

// Each visualization supplies its own themed surface and insets.
fn section(scheme: &ColorScheme, number: &str, title: &str, extra: Option<El>) -> El {
    col()
        .w_full()
        .h_fit()
        .gap(MeasurementToken::Space150.dp())
        .child(panel_header(scheme, number, title, extra).px(MeasurementToken::Space200.dp()))
}

fn periods<const N: usize>(
    s: &State,
    cx: &mut Cx<State>,
    group: &ButtonGroup,
    label: &str,
    choices: [&'static str; N],
    selected: usize,
    select: impl Fn(&mut State, usize) + 'static,
) -> Result<El, String> {
    let available = cx.window_size().0
        - 2.0 * MeasurementToken::Space200.dp()
        - ButtonGroupDefaults::CONNECTED_SPACE_BETWEEN_DP * N.saturating_sub(1) as f32;
    let minimum = MinimumInteractiveComponentSize::current(cx)
        .dp()
        .max(MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP);
    let preferred = if choices.iter().any(|s| s.len() > 5) {
        88.0
    } else {
        76.0
    };
    let member = (preferred * cx.system_text_scale().max(1.0))
        .min(available / N as f32)
        .max(minimum);
    group
        .view_single_select(
            cx,
            label,
            selected,
            &[ButtonGroupItem::new(member); N],
            |i, checked| {
                ToggleButton::filled(choices[i], checked)
                    .size(ButtonSize::ExtraSmall)
                    .enabled(s.enabled)
            },
            select,
        )
        .map_err(demo_error)
}

fn grouped(count: u64) -> String {
    let mut digits = count.to_string();
    let len = digits.len();
    for offset in (3..len).step_by(3) {
        digits.insert(len - offset, ',');
    }
    digits
}

fn dollars(amount: f64) -> String {
    format!("${}", grouped(amount as u64))
}
