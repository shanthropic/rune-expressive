# Extended components

Explore data with interactive charts, grids and indicators that share your app’s Material theme and motion settings.

## Cargo feature

The `extended` feature exposes `rune_expressive::extended` and leaves Material defaults unchanged. To enable it, update the dependency in your [app manifest](/get-started/#cargo-toml).

```toml
rune-expressive = { git = "https://github.com/shanthropic/rune-expressive", features = ["extended"] }
```

[Extended FABs](/components/extended-fabs/) are part of Material and work with the default build.

## Choose a view

| Data | Component |
| --- | --- |
| One value per interval | [Column charts](/extended/column-charts/) compare heights. [Trend charts](/extended/trend-charts/) show changes between intervals. Both take the same `ChartPoint` slice. |
| Several contributions per interval | [Segmented columns](/extended/column-charts/#segmented-columns) show how the parts add up. |
| A measurement for each pair of labels | [Intensity grids](/extended/intensity-grids/) compare regions, time bands or daily contributions in a [calendar](/extended/intensity-grids/#build-a-contribution-calendar). |
| Categories sharing a fixed limit | [Capacity indicators](/extended/capacity-indicators/) show exact usage and remaining space in a line or a grid. |

Import builders and state from `rune_expressive::extended`. Retain a separate state for each mounted view and window. Build inside the [theme scope](/foundations/#theme), poll each state on every app poll, and call `clear()` on removal. Your app owns the data, formatting and any actions in the header.
