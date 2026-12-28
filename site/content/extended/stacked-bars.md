# Stacked bars

Compare how categories contribute to each total and track a separate metric below the baseline.

## Enable the extension

In the [starter manifest](/get-started/#cargo-toml), enable `extended` on the Rune Expressive dependency:

```toml
rune-expressive = { git = "https://github.com/shanthropic/rune-expressive", features = ["extended"] }
```

## Example

Retain `chart: StackedBarsState` in your app state, initialized with `StackedBarsState::new()`. Build the chart inside the theme scope:

```rust
use rune_expressive::extended::{StackedBar, StackedBars, StackedBarsState, StackedSeries};

let series = [
    StackedSeries::new("guided", "Guided"),
    StackedSeries::new("solo", "Self-guided"),
];
let days = [
    StackedBar::new("fri", "Friday", [18.0, 12.0]).short_label("Fri").below(3.0),
    StackedBar::new("sat", "Saturday", [28.0, 22.0]).short_label("Sat").below(0.0),
    StackedBar::new("sun", "Sunday", [24.0, 16.0]).short_label("Sun"),
];

let chart = StackedBars::new(&series, &days)
    .title("Trail visits")
    .unit("visits")
    .below_label("Cancellations")
    .format_value(|v| format!("{v:.0}"))
    .view_with_state(cx, &state.chart)?;
```

The headline stays at **120 visits** while you inspect each day. Saturday sets the upper scale at 50 visits. Friday’s three cancellations fill the lower scale because it has its own maximum. Compare heights only on the same side of the baseline. Saturday recorded zero cancellations; Sunday has no report.

## Prepare the data

Give each series and each column a stable, unique key. Supply one finite, nonnegative value per series in every column. The first series sits against the baseline. Keep totals finite too. `view_with_state` returns a `StackedBarsError` for invalid data.

Pass an empty column slice for an empty state. Zero values draw no marks. To omit the lower region, leave out both `below` and `below_label`. If any column supplies `below`, name the metric with `below_label`.

Use `format_value` for the headline, details and accessible values. Set `format_below` separately when the lower metric needs different formatting. The preferred column gap is 6 dp. Use `gap` to adjust it; the chart can narrow gaps to fit.

## Series colors

From the baseline up, series use the active theme’s `primary`, `secondary` and `tertiary` colors. The sequence repeats, so the fourth series shares the first series’ color. The lower metric uses `on_surface_variant`.

Use `StackedSeries::color` to distinguish a particular series or `StackedBars::below_color` to override the lower metric. Each override applies to the bar and its detail swatch. Other series keep their positions in the sequence. For an override that follows theme changes, read the role from `ThemeValues::current(cx).color_scheme` on each build.

## Inspect a column

Hover or drag horizontally to see a column’s full label, total, two largest positive contributions and any reported lower value. Ties follow series order. The accessible description includes the full breakdown.

Use **Tab** to focus the plot, the arrow keys to move between columns, and **Home** or **End** to jump to an endpoint. A single column has no adjustable range. Use `enabled(false)` to disable inspection.

## Change the period

Keep one `StackedBarsState` per chart and window. Call `state.chart.poll(tx)?` from the app’s poll hook and rebuild when it returns `true`. Reuse the state as values change so the chart can animate between datasets. Keep a column key only when it still identifies the same observation. Call `state.chart.clear()` when removing the chart.

For a period selector, retain a separate [connected button group](/components/button-groups/#example). Pass the element from `view_single_select` to `header_action` and supply the columns for the selected period. Poll and clear the group independently. The playground starts on **Week** and shows 20 columns.
