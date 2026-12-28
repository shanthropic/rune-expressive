mod calendar;

use rune::{Cx, El, Tx, icon, row};
use rune_expressive::extended::{ChartLabel, IntensityGrid, IntensityGridState};
use rune_expressive::{
    Button, ButtonInteractions, ButtonSize, ColorScheme, ContentColor, DropdownMenuGroup,
    DropdownMenuPopup, MeasurementToken, RippleError, SelectableDropdownMenuItem, TextStyleScope,
    text,
};

use super::{DAYS, MONTHS, WEEKS, dollars, grouped, june_day, section};
use crate::{State, demo_error, glyphs};

const RANGE_ANCHOR: &str = "intensity-report-period";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Report {
    Visitors(usize),
    Revenue,
}

impl Report {
    fn period(self) -> &'static str {
        match self {
            Self::Visitors(week) => WEEKS[week],
            Self::Revenue => "Jan–Jun 2026",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Visitors(_) => "Trail activity",
            Self::Revenue => "Regional revenue",
        }
    }
}

pub(crate) struct IntensitySelection {
    report: Report,
    open: bool,
    calendar_period: usize,
}

impl Default for IntensitySelection {
    fn default() -> Self {
        Self {
            report: Report::Visitors(0),
            open: false,
            calendar_period: 2,
        }
    }
}

pub(crate) struct IntensityControls {
    grid: IntensityGridState,
    calendar: calendar::Calendar,
    trigger: ButtonInteractions,
    date_style: TextStyleScope,
    menu: DropdownMenuPopup,
    days: [[ChartLabel; DAYS.len()]; WEEKS.len()],
    hours: [ChartLabel; 12],
    visitors: [Vec<Option<f64>>; WEEKS.len()],
    regions: [ChartLabel; 4],
    months: [ChartLabel; 6],
    revenue: Vec<Option<f64>>,
}

impl IntensityControls {
    pub(crate) fn new() -> Self {
        Self {
            grid: IntensityGridState::new(),
            calendar: calendar::Calendar::new(),
            trigger: ButtonInteractions::new(),
            date_style: TextStyleScope::new(),
            menu: DropdownMenuPopup::new(),
            days: std::array::from_fn(|week| {
                std::array::from_fn(|i| {
                    let day = DAYS[i];
                    ChartLabel::new(format!("2026-06-{:02}", june_day(week, i)), day)
                        .short_label(&day[..3])
                })
            }),
            hours: std::array::from_fn(|i| {
                let hour = i * 2;
                let label = format!("{hour:02}:00–{:02}:00", hour + 2);
                ChartLabel::new(hour.to_string(), label).short_label(format!("{hour:02}"))
            }),
            visitors: visitors(),
            regions: ["Coast", "Foothills", "Plateau", "Estuary"]
                .map(|name| ChartLabel::new(name, name)),
            months: std::array::from_fn(|i| {
                let month = MONTHS[i];
                ChartLabel::new(month, month).short_label(&month[..3])
            }),
            revenue: [
                [4520, 5830, 7240, 6850, 9770, 11820],
                [8150, 9620, 6910, 4970, 5330, 7780],
                [2360, 1750, 3240, 6270, 7910, 9650],
                [6510, 4620, 1890, 3480, 6450, 8320],
            ]
            .into_iter()
            .flatten()
            .map(|n| Some(f64::from(n)))
            .collect(),
        }
    }

    pub(crate) fn poll(&self, tx: &mut Tx) -> Result<bool, String> {
        let mut changed = self.grid.poll(tx).map_err(demo_error)?;
        changed |= self.calendar.poll(tx)?;
        changed |= self.trigger.poll_button(tx).map_err(demo_error)?;
        changed |= self.menu.poll(tx).map_err(demo_error)?;
        Ok(changed)
    }

    pub(crate) fn clear(&self, selection: &mut IntensitySelection) {
        selection.open = false;
        self.grid.clear();
        self.calendar.clear();
        self.trigger.clear();
        self.menu.clear();
    }
}

fn visitors() -> [Vec<Option<f64>>; 3] {
    let mut weeks = [
        [
            [0, 0, 5, 33, 48, 20, 17, 24, 41, 54, 12, 0],
            [0, 0, 9, 41, 60, 36, 22, 19, 38, 65, 17, 3],
            [0, 0, 2, 26, 37, 24, 27, 29, 58, 78, 26, 4],
            [0, 0, 8, 61, 53, 38, 21, 25, 45, 69, 30, 2],
            [0, 0, 6, 29, 40, 45, 39, 61, 74, 83, 42, 7],
            [2, 0, 12, 48, 85, 94, 73, 79, 65, 46, 28, 3],
            [0, 0, 11, 39, 71, 92, 81, 62, 52, 24, 12, 0],
        ],
        [
            [0, 0, 4, 24, 31, 25, 14, 29, 63, 71, 40, 3],
            [0, 0, 8, 29, 60, 44, 39, 21, 50, 45, 26, 0],
            [0, 0, 6, 44, 29, 18, 0, 31, 74, 56, 14, 1],
            [0, 0, 7, 47, 71, 25, 22, 37, 49, 48, 17, 0],
            [0, 0, 5, 28, 33, 29, 35, 65, 79, 63, 28, 1],
            [0, 0, 9, 33, 77, 88, 90, 62, 47, 39, 11, 2],
            [0, 0, 9, 25, 67, 82, 73, 56, 31, 17, 8, 0],
        ],
        [
            [0, 0, 9, 55, 62, 37, 28, 36, 53, 41, 13, 0],
            [0, 0, 5, 34, 53, 40, 30, 27, 64, 67, 24, 1],
            [0, 0, 7, 56, 62, 42, 25, 28, 57, 43, 18, 0],
            [0, 0, 8, 49, 60, 31, 38, 46, 59, 62, 14, 0],
            [0, 0, 5, 37, 43, 65, 60, 42, 67, 51, 26, 0],
            [0, 0, 14, 61, 95, 78, 65, 55, 31, 40, 20, 3],
            [1, 0, 12, 57, 86, 65, 54, 45, 32, 25, 4, 0],
        ],
    ]
    .map(|week| {
        week.into_iter()
            .flatten()
            .map(|n| Some(f64::from(n)))
            .collect::<Vec<_>>()
    });
    // No reading at noon on June 10.
    weeks[1][2 * 12 + 6] = None;
    weeks
}

pub(crate) fn view(s: &State, cx: &mut Cx<State>, scheme: &ColorScheme) -> Result<El, String> {
    let controls = &s.activity;
    let selection = &s.demo.activity;
    let report = selection.report;
    let size = ButtonSize::Small;
    let trigger = Button::filled_tonal(report.period())
        .semantic_label(Some(format!("Report period: {}", report.period())))
        .size(size)
        .enabled(s.enabled)
        .view_with_interactions_and_content_builder(
            cx,
            &controls.date_style,
            &controls.trigger,
            |cx| {
                let label = text(cx, report.period())
                    .expect("gallery theme")
                    .expect("valid report period");
                let glyph = if selection.open {
                    &glyphs::COLLAPSE
                } else {
                    &glyphs::EXPAND
                };
                row()
                    .items_center()
                    .gap(size.icon_spacing_dp())
                    .child(label)
                    .child(icon(glyph, size.icon_size_dp()).color(ContentColor::current(cx)))
            },
            |s| s.demo.activity.open = true,
        )
        .map_err(demo_error)?;
    let grid = match report {
        Report::Visitors(week) => {
            // Weekly reports count a visitor once even when they appear in multiple time bands.
            let (unique, change) = [(1248, "+4%"), (1200, "−4%"), (1250, "+5%")][week];
            IntensityGrid::new(
                &controls.days[week],
                &controls.hours,
                &controls.visitors[week],
            )
            .summary(grouped(unique))
            .unit("visitors")
            .supporting_text(change)
            .maximum(96.0)
        }
        Report::Revenue => {
            let total: f64 = controls.revenue.iter().flatten().sum();
            let previous_half = 136_000.0;
            let change = 100.0 * (total / previous_half - 1.0);
            IntensityGrid::new(&controls.regions, &controls.months, &controls.revenue)
                .summary(dollars(total))
                .supporting_text(format!("{change:+.1}%"))
                .format_value(dollars)
                .legend_labels("Low", "High")
                .row_height(MeasurementToken::Space600.dp())
        }
    }
    .title(report.title())
    .header_action(controls.menu.trigger(trigger, RANGE_ANCHOR, selection.open))
    .enabled(s.enabled)
    .view_with_state(cx, &controls.grid)
    .map_err(demo_error)?;
    Ok(section(scheme, "28", "Intensity grids", None)
        .child(grid)
        .child(controls.calendar.view(s, cx)?))
}

pub(crate) fn range_menu(s: &State, cx: &mut Cx<State>) -> Result<Option<El>, RippleError> {
    let selection = &s.demo.activity;
    let menu = &s.activity.menu;
    if !selection.open && !menu.is_mounted() {
        return Ok(None);
    }
    let mut reports = DropdownMenuGroup::new().label("Report period");
    for report in (0..WEEKS.len())
        .map(Report::Visitors)
        .chain([Report::Revenue])
    {
        reports = reports.item(
            SelectableDropdownMenuItem::new(
                report.period(),
                report == selection.report,
                move |s: &mut State| {
                    s.demo.activity.report = report;
                    s.demo.activity.open = false;
                    s.demo
                        .record(format!("{} · {}", report.title(), report.period()));
                },
            )
            .supporting_text(report.title())
            .enabled(s.enabled)
            .selected_leading_icon(&glyphs::CHECK),
        );
    }
    menu.view(cx, selection.open, RANGE_ANCHOR, vec![reports], |s| {
        s.demo.activity.open = false
    })
}
