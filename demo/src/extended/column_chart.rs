use std::f32::consts::FRAC_PI_2;

use rune::{Cx, El, Tx, icon, row};
use rune_expressive::extended::{
    ChartPoint, ColumnChart, ColumnChartState, ColumnSeries, SegmentedColumn,
};
use rune_expressive::{
    ButtonGroup, ButtonInteractions, ColorScheme, IconButton, IconButtonDefaults, IconButtonStyle,
    LayoutDirection, ThemeValues, text_with_style,
};

use super::{DAYS, MONTHS, PERIODS, WEEKS, dollars, june_day, periods, section};
use crate::{State, demo_error, glyphs};

const YEARS: [&str; 2] = ["2025", "2026"];

#[derive(Default)]
pub(crate) struct ColumnSelection {
    week: usize,
    year: usize,
    visits: usize,
}

pub(crate) struct ColumnControls {
    daily: ColumnChartState,
    pager: [ButtonInteractions; 2],
    minutes: [Vec<ChartPoint>; WEEKS.len()],
    monthly: ColumnChartState,
    years: ButtonGroup,
    sales: [Vec<ChartPoint>; YEARS.len()],
    visits: ColumnChartState,
    visit_periods: ButtonGroup,
    series: [ColumnSeries; 3],
    columns: [Vec<SegmentedColumn>; PERIODS.len()],
}

impl ColumnControls {
    pub(crate) fn new() -> Self {
        let minutes = [
            [48, 72, 36, 85, 60, 112, 91],
            [35, 0, 42, 67, 28, 96, 81],
            [56, 32, 75, 64, 47, 108, 68],
        ];
        let sales = [
            [
                1680, 1240, 3120, 4620, 5190, 6810, 7460, 7040, 5280, 4340, 2140, 2760,
            ],
            [
                2050, 1980, 2510, 5230, 6120, 7410, 7060, 7920, 6130, 5470, 3450, 3220,
            ],
        ];
        Self {
            daily: ColumnChartState::new(),
            pager: Default::default(),
            minutes: std::array::from_fn(|week| {
                DAYS.into_iter()
                    .zip(minutes[week])
                    .enumerate()
                    .map(|(i, (day, value))| {
                        let date = june_day(week, i);
                        ChartPoint::new(
                            format!("2026-06-{date:02}"),
                            format!("{day}, Jun {date}"),
                            f64::from(value),
                        )
                        .short_label(&day[..3])
                    })
                    .collect()
            }),
            monthly: ColumnChartState::new(),
            years: ButtonGroup::connected(),
            sales: std::array::from_fn(|year| {
                MONTHS
                    .into_iter()
                    .zip(sales[year])
                    .enumerate()
                    .map(|(i, (month, value))| {
                        ChartPoint::new(
                            format!("{}-{:02}", YEARS[year], i + 1),
                            format!("{month} {}", YEARS[year]),
                            f64::from(value),
                        )
                        .short_label(&month[..3])
                    })
                    .collect()
            }),
            visits: ColumnChartState::new(),
            visit_periods: ButtonGroup::connected(),
            series: [
                ColumnSeries::new("walk", "Walking"),
                ColumnSeries::new("bike", "Cycling"),
                ColumnSeries::new("run", "Running"),
            ],
            columns: columns(),
        }
    }

    pub(crate) fn poll(&self, tx: &mut Tx) -> Result<bool, String> {
        let mut changed = ButtonInteractions::poll_all(&self.pager, tx).map_err(demo_error)?;
        for chart in [&self.daily, &self.monthly, &self.visits] {
            changed |= chart.poll(tx).map_err(demo_error)?;
        }
        changed |= self.years.poll(tx).map_err(demo_error)?;
        changed |= self.visit_periods.poll(tx).map_err(demo_error)?;
        Ok(changed)
    }

    pub(crate) fn clear(&self) {
        for button in &self.pager {
            button.clear();
        }
        self.daily.clear();
        self.monthly.clear();
        self.visits.clear();
        self.years.clear();
        self.visit_periods.clear();
    }
}

fn columns() -> [Vec<SegmentedColumn>; 2] {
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
                SegmentedColumn::new(name, format!("{name} trailhead"), [walk, bike, run])
                    .short_label(name)
                    .below(cancelled)
            })
            .collect()
    })
}

fn pager(s: &State, cx: &Cx<State>) -> Result<El, String> {
    let week = s.demo.columns.week;
    let theme = ThemeValues::current(cx);
    let date = text_with_style(
        cx,
        WEEKS[week],
        theme.typography.label_large,
        Default::default(),
    )
    .expect("gallery theme")
    .expect("valid date label")
    .color(theme.color_scheme.on_surface)
    .shrink()
    .inert();
    let rtl = cx
        .provided::<LayoutDirection>()
        .is_some_and(|dir| *dir == LayoutDirection::Rtl);
    // Header actions are built before the chart installs its surface content color.
    let colors = IconButtonDefaults::colors(
        IconButtonStyle::Standard,
        &theme.color_scheme,
        theme.color_scheme.on_surface_variant,
    );
    let step = |i: usize, label: &str, target: usize| {
        let angle = if (i == 0) ^ rtl {
            FRAC_PI_2
        } else {
            -FRAC_PI_2
        };
        IconButton::new(label)
            .colors(colors)
            .enabled(s.enabled && target != week)
            .view_with_interactions(
                cx,
                &s.columns.pager[i],
                |color, size| icon(&glyphs::EXPAND, size).color(color).rotate(angle),
                move |s| {
                    s.demo.columns.week = target;
                    s.demo.record(format!("Trail time · {}", WEEKS[target]));
                },
            )
            .map_err(demo_error)
    };
    Ok(row()
        .items_center()
        .child(step(0, "Previous week", (week + 1).min(WEEKS.len() - 1))?)
        .child(date)
        .child(step(1, "Next week", week.saturating_sub(1))?))
}

pub(crate) fn view(s: &State, cx: &mut Cx<State>, scheme: &ColorScheme) -> Result<El, String> {
    let controls = &s.columns;
    let selected = &s.demo.columns;
    let daily = ColumnChart::new(&controls.minutes[selected.week])
        .title("Trail time")
        .unit("min")
        .maximum(120.0)
        .enabled(s.enabled)
        .header_action(pager(s, cx)?)
        .view_with_state(cx, &controls.daily)
        .map_err(demo_error)?;

    let years = periods(
        s,
        cx,
        &controls.years,
        "Permit sales year",
        YEARS,
        selected.year,
        |s, i| {
            s.demo.columns.year = i;
            s.demo.record(format!("Permit sales · {}", YEARS[i]));
        },
    )?;
    let monthly = ColumnChart::new(&controls.sales[selected.year])
        .title("Permit sales")
        .maximum(8000.0)
        .value_ticks(&[0.0, 2000.0, 4000.0, 6000.0, 8000.0])
        .format_tick(|v| {
            if v == 0.0 {
                "$0".into()
            } else {
                format!("${:.0}k", v / 1000.0)
            }
        })
        .format_value(dollars)
        .enabled(s.enabled)
        .header_action(years)
        .view_with_state(cx, &controls.monthly)
        .map_err(demo_error)?;

    let visits = periods(
        s,
        cx,
        &controls.visit_periods,
        "Trail visit period",
        PERIODS,
        selected.visits,
        |s, i| {
            s.demo.columns.visits = i;
            s.demo.record(format!("Trail visits · {}", PERIODS[i]));
        },
    )?;
    let segmented = ColumnChart::segmented(&controls.series, &controls.columns[selected.visits])
        .title("Trail visits")
        .unit("visits")
        .below_label("Cancellations")
        .enabled(s.enabled)
        .header_action(visits)
        .view_with_state(cx, &controls.visits)
        .map_err(demo_error)?;
    Ok(section(scheme, "26", "Column charts", None)
        .child(daily)
        .child(monthly)
        .child(segmented))
}
