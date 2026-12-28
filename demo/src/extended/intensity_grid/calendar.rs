use rune::{Cx, El, Tx};
use rune_expressive::extended::{
    ChartLabel, GridColumnGroup, IntensityGrid, IntensityGridCellLayout, IntensityGridState,
};
use rune_expressive::{ButtonGroup, MeasurementToken};

use super::super::{DAYS, MONTHS, periods};
use crate::{State, demo_error};

const PERIODS: [&str; 3] = ["Weekly", "Monthly", "Yearly"];
// Zero-based day numbers for the start of each month in the sample year.
const STARTS: [usize; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
const OFFSET: usize = 3; // January 1, 2026 is Thursday in a Monday-first grid.

fn date(day: usize) -> String {
    let month = STARTS.partition_point(|&first| first <= day) - 1;
    format!("{} {}, 2026", MONTHS[month], day - STARTS[month] + 1)
}

struct Period {
    title: &'static str,
    rows: Vec<ChartLabel>,
    columns: Vec<ChartLabel>,
    groups: Vec<GridColumnGroup>,
    values: Vec<Option<f64>>,
    mask: Vec<bool>,
    dates: Vec<String>,
}

impl Period {
    fn new(title: &'static str, days: std::ops::Range<usize>) -> Self {
        let first = days.start + OFFSET;
        let start = first / 7 * 7;
        let weeks = (days.end + OFFSET - start).div_ceil(7);
        let yearly = days.len() == 365;
        let weekdays: Vec<_> = DAYS
            .iter()
            .map(|&day| ChartLabel::new(day, day).short_label(&day[..3]))
            .collect();
        let weeks: Vec<_> = (0..weeks)
            .map(|week| {
                let day = (start + week * 7).max(first) - OFFSET;
                ChartLabel::new(
                    format!("week-{}", start / 7 + week),
                    format!("Week of {}", date(day)),
                )
            })
            .collect();
        // A year reads across weeks. Short ranges use familiar Monday–Sunday rows.
        let (rows, columns) = if yearly {
            (weekdays, weeks)
        } else {
            (weeks, weekdays)
        };
        let mut groups = Vec::new();
        if yearly {
            for (i, day) in STARTS.iter().enumerate() {
                groups.push(GridColumnGroup::new((day + OFFSET) / 7, &MONTHS[i][..3]));
            }
        }
        let mut values = Vec::new();
        let mut mask = Vec::new();
        let mut dates = Vec::new();
        for r in 0..rows.len() {
            for c in 0..columns.len() {
                let slot = start + if yearly { c * 7 + r } else { r * 7 + c };
                let day = slot.checked_sub(OFFSET).filter(|d| days.contains(d));
                mask.push(day.is_some());
                dates.push(day.map(date).unwrap_or_default());
                // The same day always has the same sample count in every range.
                values.push(
                    day.map(|d| ((d * 17 + d * d * 3 + d / 7 * 11) % 23).saturating_sub(6) as f64),
                );
            }
        }
        Self {
            title,
            rows,
            columns,
            groups,
            values,
            mask,
            dates,
        }
    }
}

pub(super) struct Calendar {
    grid: IntensityGridState,
    ranges: [Period; 3],
    selector: ButtonGroup,
}

impl Calendar {
    pub fn new() -> Self {
        let june = STARTS[5];
        Self {
            grid: IntensityGridState::new(),
            ranges: [
                Period::new("Field notes · Jun 22–28", june + 21..june + 28),
                Period::new("Field notes · June", june..STARTS[6]),
                Period::new("Field notes · 2026", 0..365),
            ],
            selector: ButtonGroup::connected(),
        }
    }

    pub fn poll(&self, tx: &mut Tx) -> Result<bool, String> {
        let mut changed = self.grid.poll(tx).map_err(demo_error)?;
        changed |= self.selector.poll(tx).map_err(demo_error)?;
        Ok(changed)
    }

    pub fn clear(&self) {
        self.grid.clear();
        self.selector.clear();
    }

    pub fn view(&self, s: &State, cx: &mut Cx<State>) -> Result<El, String> {
        let index = s.demo.activity.calendar_period;
        let range = &self.ranges[index];
        let selector = periods(
            s,
            cx,
            &self.selector,
            "Field notes period",
            PERIODS,
            index,
            |s, i| {
                s.demo.activity.calendar_period = i;
                s.demo.record(format!("Field notes · {}", PERIODS[i]));
            },
        )?;
        IntensityGrid::new(&range.rows, &range.columns, &range.values)
            .title(range.title)
            .header_action(selector)
            .cell_layout(IntensityGridCellLayout::Square)
            .row_height(MeasurementToken::Space500.dp())
            .cell_mask(&range.mask)
            .column_groups(&range.groups)
            .show_row_labels(false)
            .show_legend(false)
            .maximum(16.)
            .format_cell_at(|row, column, count| {
                let date = &range.dates[row * range.columns.len() + column];
                let unit = if count == "1" { "note" } else { "notes" };
                format!("{date} · {count} {unit}")
            })
            .enabled(s.enabled)
            .view_with_state(cx, &self.grid)
            .map_err(demo_error)
    }
}
