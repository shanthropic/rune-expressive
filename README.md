# Rune Expressive

Expressive UI components and theming for [Rune](https://github.com/anomalyco/rune) apps in Rust.

Rune Expressive follows the Material 3 Expressive design system. Alongside standard Material components, we plan to add custom variants and original controls that share the same colors, typography, shapes, and motion.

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

- [Buttons](site/content/components/buttons.md), [icon buttons](site/content/components/icon-buttons.md), [split buttons](site/content/components/split-buttons.md), and [button groups](site/content/components/button-groups.md)
- [Floating action buttons](site/content/components/floating-action-buttons.md), [extended FABs](site/content/components/extended-fabs.md), and [FAB menus](site/content/components/fab-menu.md)
- [Vertical menus](site/content/components/menus.md) with actions, independent checks, and single selection
- [Segmented lists](site/content/components/lists.md), [radio buttons](site/content/components/radio-buttons.md), [switches](site/content/components/switches.md), and [dividers](site/content/components/dividers.md)
- [Loading indicators](site/content/components/loading-indicators.md) and [wavy progress indicators](site/content/components/wavy-progress.md)
- [Short navigation bars](site/content/components/navigation-bar.md) and [wide navigation rails](site/content/components/navigation-rail.md)
- [App bars](site/content/components/app-bars.md) and [bottom sheets](site/content/components/bottom-sheets.md)

[Theming and motion](site/content/foundations.md) · [Component status](COMPONENTS.md) · [Playground source](demo/src/lib.rs) · [Build the docs and playground](site/README.md)

[Apache License 2.0](LICENSE). See [NOTICE](NOTICE) for upstream copyrights and attribution.
