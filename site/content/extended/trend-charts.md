# Trend charts

Follow a measurement over time with a smooth line, a shaded area and a marker at the current interval.

## Enable the extension

Update the Rune Expressive dependency in the [starter manifest](/get-started/#cargo-toml):

```toml
rune-expressive = { git = "https://github.com/shanthropic/rune-expressive", features = ["extended"] }
```

## Example

Retain `trend: TrendChartState` initialized with `TrendChartState::new()`. This week of listening data has a missing report on Thursday:

```rust
use rune_expressive::extended::{ChartPoint, TrendChart, TrendChartState};

let minutes = [
    ChartPoint::new("mon", "Monday", 30.0).short_label("Mon"),
    ChartPoint::new("tue", "Tuesday", 72.0).short_label("Tue"),
    ChartPoint::new("wed", "Wednesday", 48.0).short_label("Wed"),
    ChartPoint::missing("thu", "Thursday").short_label("Thu"),
    ChartPoint::new("fri", "Friday", 0.0).short_label("Fri"),
    ChartPoint::new("sat", "Saturday", 90.0).short_label("Sat"),
    ChartPoint::new("sun", "Sunday", 60.0).short_label("Sun"),
];

let trend = TrendChart::new(&minutes)
    .title("Listening time")
    .unit("min")
    .maximum(120.0)
    .value_ticks(&[0.0, 30.0, 60.0, 90.0, 120.0])
    .view_with_state(cx, &state.trend)?;
```

The first line ends on Wednesday. Both the line and the fill break at Thursday. Friday’s measured zero starts the next line at the baseline. A single isolated measurement appears as a dot, and two adjacent points form a straight segment. Longer runs curve between observations without overshooting them.

In the [playground](/playground/), switch **Walking distance** to the longer period and inspect the gap on June 10.

## Set the scale

Points occupy equally spaced intervals in the order supplied. Give each a unique, stable key and a finite, nonnegative value or an explicit gap. The same slice works with [column charts](/extended/column-charts/#daily-values).

The scale starts at zero and normally ends at the largest measurement. A fixed `maximum` must be finite, positive and cover the data. Supply `value_ticks` in strictly increasing order within the scale. The chart positions each tick by value, so intervals can vary. Invalid input returns `TrendChartError`.

Use `format_value` for the readout and `format_tick` for shorter axis labels. `format_accessible` receives the full interval label and an optional value. Include the unit or missing status in your phrase. `missing_text` describes a gap and `empty_text` describes an empty slice.

## Inspect the line

The readout starts at the last measurement, **Sunday, 60 min**. Set `current_key("tue")` to start at Tuesday instead. A dashed guide follows the inspected interval. The marker disappears at a gap while the readout reports the missing measurement.

Hover or drag horizontally to inspect the nearest interval. A touch selection stays visible after release. Tap the same interval again or press **Escape** to dismiss it. For multiple points, **Tab** focuses one adjustable control. Use the arrow keys to step through intervals and **Home** or **End** to reach either end. Inspection leaves your `current_key` unchanged.

## Update the series

The 120 dp plot shows its first measurements immediately. Reuse the state as values change to animate the line. `plot_height` adjusts the drawing area; `color` changes the 2 dp stroke and marker. The fill fades from `primary_container` toward the baseline.

Poll `state.trend.poll(tx)?` from the app’s poll hook and rebuild when it returns `true`. Keep one state per chart and window. Call `state.trend.clear()` on removal. For a period selector, pass a [connected button group](/components/button-groups/#example) to `header_action`. Poll and clear it separately. `enabled(false)` disables chart inspection independently of the selector.
