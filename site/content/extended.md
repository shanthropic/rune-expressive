# Extended components

Extended brings original Rune Expressive components to your app. They use the same theme and motion settings as Material components.

## Cargo feature

The `extended` feature exposes `rune_expressive::extended` and leaves Material defaults unchanged. To enable it, update the dependency in your [app manifest](/get-started/#cargo-toml).

```toml
rune-expressive = { git = "https://github.com/shanthropic/rune-expressive", features = ["extended"] }
```

See [Stacked bars](/extended/stacked-bars/) for a chart with interactive column details. [Extended FABs](/components/extended-fabs/) are part of Material and work with the default build.
