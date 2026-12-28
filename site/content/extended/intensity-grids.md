# Intensity grids

Find patterns across two dimensions, such as days of the week and times of day, and inspect the value behind each color.

## Enable the extension

Update the Rune Expressive dependency in the [starter manifest](/get-started/#cargo-toml):

```toml
rune-expressive = { git = "https://github.com/shanthropic/rune-expressive", features = ["extended"] }
```

## Example

Retain `activity: IntensityGridState` initialized with `IntensityGridState::new()`. This example shows how many people listened in each time band:

```rust
use rune_expressive::extended::{ChartLabel, IntensityGrid, IntensityGridState};

let days = [
    ChartLabel::new("sat", "Saturday").short_label("Sat"),
    ChartLabel::new("sun", "Sunday").short_label("Sun"),
];
let times = [
    ChartLabel::new("am", "Morning"),
    ChartLabel::new("pm", "Afternoon"),
    ChartLabel::new("eve", "Evening"),
];
let counts = [
    Some(12.0), Some(31.0), Some(0.0),
    Some(18.0), None,       Some(25.0),
];

let grid = IntensityGrid::new(&days, &times, &counts)
    .title("Weekend audience")
    .summary("58")
    .unit("listeners")
    .supporting_text("+4%")
    .maximum(40.0)
    .view_with_state(cx, &state.activity)?;
```

Saturday evening has a visible zero. Sunday afternoon has a blank cell because the report is missing. A listener can appear in several time bands, so the app supplies the unique audience of **58 listeners** and the change from the previous weekend. Both stay visible during inspection.

## Arrange the cells

Supply one `Option<f64>` per row and column pair, in row order. The index is `row * columns.len() + column`. The [playground’s](/playground/) **Trail activity** grid has seven days and twelve time bands, so it needs 84 entries. Rows run from top to bottom. Supply the same order in right-to-left layouts; the first column appears on the right.

Use stable keys, unique within each axis. Keep full labels for inspection and provide `short_label` for compact axes. `IntensityGridError` reports invalid dimensions, duplicate keys and invalid measurements. An empty axis shows the message set by `empty_text`.

## Read the scale

Zero uses `surface_container_highest`. Positive values fall into four bands, each adding a quarter of the accent’s opacity. With a maximum of 40, the bands end at 10, 20, 30 and 40. A count of 30 uses the third band and 31 uses the strongest color. The legend uses the same five levels. Set `color` to change the accent for both.

Supply finite, nonnegative measurements. The largest measurement normally sets the scale. An all-zero grid then shows just the zero level. Set a finite, positive `maximum` covering all measurements to keep colors comparable across periods. Use `legend_labels` to name the endpoints.

## Inspect a cell

Hover or tap a cell to see its full row label, column label and value. Press **Tab** to enter the grid once and use the arrow keys to move in two dimensions. **Home** and **End** stay in the current row. **Escape** dismisses inspection. The focused cell’s accessible name includes the same details. Use `format_value` for numbers, `missing_text` for gaps and `format_cell` to localize the whole phrase.

Arrow keys skip padding and include missing observations. **Up** and **Down** stay in the same column unless the next nonempty row shares no available columns with the current row. In that case, they move to the nearest cell in that row.

Rows start at 24 dp with 4 dp gaps. Narrow layouts can compress gaps. For custom shapes Rune cannot outline, the focus border follows the rectangular cell bounds.

## Compare regions across months

Choose a half year in the playground’s date menu to switch to four regions and six months. The chart still uses the same grid and row order. For a total of 24 cells, each group of six measurements describes one region from January through June. Give the shorter matrix more height with `row_height`; larger text can still increase it.

```rust
let grid = IntensityGrid::new(&regions, &months, &revenue)
    .title("Revenue by region")
    .row_height(rune_expressive::MeasurementToken::Space600.dp())
    .format_value(|v| format!("${v:.0}"))
    .legend_labels("Lower", "Higher")
    .view_with_state(cx, &state.activity)?;
```

## Build a contribution calendar

In the [playground](/playground/), **Field notes** shows the same daily counts over a week, a month or all of 2026. Weekly and Monthly use seven columns, Monday through Sunday, with one row per week. Yearly puts weekdays in rows and weeks in columns. January 1 falls on Thursday, so the first three positions in the first column are padding. The 53 columns hold 365 dates and six padding positions.

For a Monday-first calendar, add the weekday offset to the zero-based day of the year. Divide by seven to get the week column and take the remainder for the weekday row. Store each value, date label and mask flag at `row * weeks.len() + column`.

```rust
use rune_expressive::extended::{GridColumnGroup, IntensityGridCellLayout};

let months: Vec<_> = ["Jan", "Feb", "Mar", "Apr", "May", "Jun",
                     "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]
    .into_iter()
    .zip([0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334])
    .map(|(name, first)| GridColumnGroup::new((first + 3) / 7, name))
    .collect();

let grid = IntensityGrid::new(&weekdays, &weeks, &counts)
    .title("Field notes · 2026")
    .cell_layout(IntensityGridCellLayout::Square)
    .row_height(rune_expressive::MeasurementToken::Space500.dp())
    .column_groups(&months)
    .cell_mask(&in_year)
    .show_row_labels(false)
    .show_legend(false)
    .maximum(16.0)
    .format_cell_at(|r, c, value| format!("{}: {value}", dates[r * weeks.len() + c]))
    .header_action(period_selector)
    .view_with_state(cx, &state.calendar)?;
```

Use `false` in `cell_mask` with `None` for padding. Those positions have no accessible cell and are skipped by pointer and keyboard inspection. Inside the period, `true` with `None` means a missing observation, and `Some(0.0)` shows a measured zero. `format_cell_at` receives zero-based indices and the formatted value. Its result also names the accessible cell by default.

Each `GridColumnGroup` starts at a zero-based column. Supply strictly increasing starts within the grid. The axis drops labels that would overlap. `show_column_labels(false)` hides the whole axis. Both axes and the legend are visible by default.

`Fill` keeps the rectangular layout. `Square` fits equal sides up to the preferred `row_height`, normally shrinking to 12 dp before scrolling. A smaller explicit height allows smaller cells. Visible row labels can increase the size. Pan horizontally to see later weeks; the month labels move with the cells. Keyboard navigation reveals the active date. The app chooses the first weekday, localizes dates and supplies its own [period selector](/components/button-groups/).

## Change the date range

Pass a [menu trigger](/components/menus/) to `header_action` and mount the popup at the window root. Your app supplies the selected range’s measurements, summary and signed change. `enabled(false)` disables inspection independently of the menu.

Keep one state per grid and window. Call `state.activity.poll(tx)?` from the app’s poll hook, rebuild on `true`, and call `state.activity.clear()` on removal. Poll and clear the header controls separately.
