# Rune Expressive

Expressive UI components and theming for [Rune](https://github.com/anomalyco/rune) apps in Rust.

Rune Expressive follows the Material 3 Expressive design system. Components share the active theme’s colors, typography, shapes and motion. Where Material provides an Expressive variant, the library uses it exclusively.

<p align="center">
  <img src="demo/trail.png" width="100%" alt="Pine Loop route planner with a mountain illustration, route and icon buttons, map layer switches in a segmented list, and a connected map style selector.">
</p>

Here’s how to build the **Trails** switch in a themed Rune view:

```rust
use rune::{Cx, El};
use rune_expressive::{RippleError, Switch};

fn trails(s: &State, cx: &Cx<State>) -> Result<El, RippleError> {
    Switch::new(s.show_trails)
        .label("Trails")
        .view_with_state(cx, &s.trails_switch, |s, checked| {
            s.show_trails = checked;
        })
}
```

Your app owns `show_trails: bool`. Keep a `SwitchState` in `trails_switch` for gestures and animation, and call `s.trails_switch.poll(tx)` from Rune’s poll hook. See the [map example](demo/src/map.rs) for the full interaction.

## Add it to your app

```toml
[dependencies]
rune-expressive = { git = "https://github.com/shanthropic/rune-expressive" }
rune = { git = "https://github.com/anomalyco/rune", rev = "6e57ad774e94b3409cd24ba138678b43e7e9ff5a" }
```

Use the same Rune Git URL and revision as [Rune Expressive](Cargo.toml). Run `cargo tree -i rune` to check that your app uses a single copy of Rune.

The [desktop example](site/content/get-started.md#srcmainrs) shows how to wrap your view in `MaterialExpressiveTheme::provide` and connect the poll hook. The default theme is light. Use `ColorScheme::dark()` for dark mode.

## Components

The default build includes the shared foundations and all implemented Material components. Import these directly from `rune_expressive`.

- [Buttons](site/content/components/buttons.md), [icon buttons](site/content/components/icon-buttons.md), [split buttons](site/content/components/split-buttons.md), and [button groups](site/content/components/button-groups.md)
- [Floating action buttons](site/content/components/floating-action-buttons.md), [extended FABs](site/content/components/extended-fabs.md), and [FAB menus](site/content/components/fab-menu.md)
- [Toggle buttons](site/content/components/toggle-buttons.md), [chips](site/content/components/chips.md) and [floating toolbars](site/content/components/floating-toolbars.md)
- [Text fields](site/content/components/text-fields.md), [search](site/content/components/search.md) and [vertical menus](site/content/components/menus.md) with exposed dropdowns
- [Scroll fields](site/content/components/scroll-field.md) and [time pickers](site/content/components/time-pickers.md)
- [Segmented lists](site/content/components/lists.md), [radio buttons](site/content/components/radio-buttons.md), [switches](site/content/components/switches.md), and [dividers](site/content/components/dividers.md)
- [Loading indicators](site/content/components/loading-indicators.md), [wavy progress indicators](site/content/components/wavy-progress.md) and [pull-to-refresh](site/content/components/pull-to-refresh.md)
- [Short navigation bars](site/content/components/navigation-bar.md) and [wide navigation rails](site/content/components/navigation-rail.md)
- [App bars](site/content/components/app-bars.md) and [bottom sheets](site/content/components/bottom-sheets.md)

### Extended components

The optional `extended` Cargo feature exposes `rune_expressive::extended` for original Rune Expressive designs. Enabling it preserves the existing theme and Material defaults.

```toml
rune-expressive = { git = "https://github.com/shanthropic/rune-expressive", features = ["extended"] }
```

Use [column charts](site/content/extended/column-charts.md) to compare values or their contributions, [trend charts](site/content/extended/trend-charts.md) to follow a series, [intensity grids](site/content/extended/intensity-grids.md) to compare two dimensions, and [capacity indicators](site/content/extended/capacity-indicators.md) to show usage against a fixed limit.

[Theming and motion](site/content/foundations.md) · [Component status](COMPONENTS.md) · [Playground source](demo/src/lib.rs) · [Build the docs and playground](site/README.md)

[Apache License 2.0](LICENSE). See [NOTICE](NOTICE) for upstream copyrights and attribution.
