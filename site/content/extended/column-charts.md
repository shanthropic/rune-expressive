# Column charts

Compare values across intervals or split each column into the categories that contribute to its total.

## Enable the extension

In the [starter manifest](/get-started/#cargo-toml), enable `extended` on the Rune Expressive dependency:

```toml
rune-expressive = { git = "https://github.com/shanthropic/rune-expressive", features = ["extended"] }
```

## Daily values

Retain `chart: ColumnChartState` in your app state, initialized with `ColumnChartState::new()`. Build the chart inside the theme scope. For one value per interval, pass ordered points to `ColumnChart::new`:

```rust
use rune_expressive::extended::{ChartPoint, ColumnChart, ColumnChartState};

let minutes = [
    ChartPoint::new("mon", "Monday", 24.0).short_label("M"),
    ChartPoint::new("tue", "Tuesday", 42.0).short_label("T"),
    ChartPoint::missing("wed", "Wednesday").short_label("W"),
    ChartPoint::new("thu", "Thursday", 51.0).short_label("T"),
    ChartPoint::new("fri", "Friday", 0.0).short_label("F"),
    ChartPoint::new("sat", "Saturday", 60.0).short_label("S"),
    ChartPoint::new("sun", "Sunday", 39.0).short_label("S"),
];

let chart = ColumnChart::new(&minutes)
    .title("Trail time")
    .unit("min")
    .current_key("thu")
    .view_with_state(cx, &state.chart)?;
```

The readout starts at **Thursday, 51 min**. Without a current key, the chart shows the last measured point. Wednesday leaves a gap. Friday has an empty track because the measured value was zero. The full names remain available on inspection, even when weekday initials repeat.

## Monthly scale

The tallest measurement normally fills the 120 dp plot. To compare periods on a common scale, pass a positive `maximum` that covers every measurement. List ticks in increasing order between zero and that maximum. The playground’s **Permit sales** chart uses the same scale for each year:

```rust
let months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun",
              "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
let sales = [2400, 3100, 3700, 4920, 5400, 7200,
             7820, 6980, 4300, 3200, 2100, 2950];
let year = 2026;
let revenue: Vec<_> = months.into_iter().zip(sales).enumerate()
    .map(|(i, (month, value))| {
        let key = format!("{year}-{:02}", i + 1);
        ChartPoint::new(key, format!("{month} {year}"), f64::from(value)).short_label(month)
    })
    .collect();

let chart = ColumnChart::new(&revenue)
    .title("Permit sales")
    .maximum(8_000.0)
    .value_ticks(&[0.0, 2_000.0, 4_000.0, 6_000.0, 8_000.0])
    .format_tick(|v| if v == 0.0 { "$0".into() } else { format!("${:.0}k", v / 1_000.0) })
    .format_value(|v| format!("${v:.2}"))
    .view_with_state(cx, &state.chart)?;
```

Use `color` to change the fill or `plot_height` to adjust the drawing area. To highlight the path between these same measurements, pass the points to a [trend chart](/extended/trend-charts/).

## Segmented columns

Define the series once and pass values in that order for each interval. This example counts two kinds of visits and tracks cancellations separately:

```rust
use rune_expressive::extended::{ColumnChart, ColumnSeries, SegmentedColumn};

let series = [
    ColumnSeries::new("guided", "Guided"),
    ColumnSeries::new("solo", "Self-guided"),
];
let days = [
    SegmentedColumn::new("fri", "Friday", [18.0, 12.0]).short_label("Fri").below(3.0),
    SegmentedColumn::new("sat", "Saturday", [28.0, 22.0]).short_label("Sat").below(0.0),
    SegmentedColumn::new("sun", "Sunday", [24.0, 16.0]).short_label("Sun"),
];

let chart = ColumnChart::segmented(&series, &days)
    .title("Trail visits")
    .unit("visits")
    .below_label("Cancellations")
    .format_value(|v| format!("{v:.0}"))
    .view_with_state(cx, &state.chart)?;
```

The headline stays at **120 visits** while you inspect each day. Saturday sets the upper scale at 50 visits. Friday’s three cancellations fill the lower scale because it has its own maximum. Compare heights only on the same side of the baseline. Saturday recorded zero cancellations; Sunday has no report.

## Prepare the data

Give each interval and each series a stable, unique key. Measurements must be finite and nonnegative. In segmented columns, supply one value per series in every column. The first series sits against the baseline. Keep totals finite too. `view_with_state` returns a `ColumnChartError` for invalid data.

Pass an empty slice for an empty state. In a segmented column, zero values draw no marks. To omit the lower region, leave out both `below` and `below_label`. If any column supplies `below`, name the metric with `below_label`.

Use `format_value` for the headline, details and accessible values. Set `format_below` separately when the lower metric needs different formatting. The preferred column gap is 6 dp. Use `gap` to adjust it; the chart can narrow gaps to fit.

## Series colors

From the baseline up, series use the active theme’s `primary`, `secondary` and `tertiary` colors. The sequence repeats, so the fourth series shares the first series’ color. The lower metric uses `on_surface_variant`.

Use `ColumnSeries::color` to distinguish a series or `ColumnChart::below_color` to override the lower metric. Each override applies to the mark and its detail swatch. Other series keep their positions in the sequence. For an override that follows theme changes, read the role from `ThemeValues::current(cx).color_scheme` on each build.

## Inspect a column

Hover or drag horizontally to inspect a column. With one value per interval, the readout follows the inspected point. A touch selection stays visible until you tap the same point again, dismiss it or change the resting interval.

A segmented chart keeps its headline total visible and shows the column’s full label, total, two largest positive contributions and any reported lower value. Ties follow series order. The accessible description includes the full breakdown. For cut or custom segment shapes, Rune outlines the rectangular bounds of the column.

Use **Tab** to focus the plot, the arrow keys to move between columns, and **Home** or **End** to jump to an endpoint. Press **Escape** to dismiss inspection. A single column has no adjustable range. Use `enabled(false)` to disable inspection.

## Change the period

Keep one `ColumnChartState` per chart and window. Call `state.chart.poll(tx)?` from the app’s poll hook and rebuild when it returns `true`. Reuse the state to animate updates to the same observations. Call `state.chart.clear()` when removing the chart.

When paging between weeks or years, key each point by its date (`2026-06-15`) or year and month (`2026-06`). This clears a held selection when its observation leaves the chart, even if the new period uses the same labels.

For a date pager, combine a date label with two [icon buttons](/components/icon-buttons/). For a period selector, retain a [connected button group](/components/button-groups/#example). Pass the resulting element to `header_action` and supply the columns for the selected period. Poll and clear the controls independently. The segmented playground example starts on **Week** with 20 columns.
