# Navigation bar

Keep primary destinations within reach in a short bar along the bottom of the window.

## Example

Store `bar: ShortNavigationBar` and `destination: usize` in `State`. Initialize them with `ShortNavigationBar::new()` and `0`. Supply three static `rune::Icon` values and build the bar inside the [theme](/foundations/#theme).

```rust
use rune::{Cx, El, icon};
use rune_expressive::{RippleError, ShortNavigationBar, ShortNavigationBarItem};

fn navigation(state: &State, cx: &mut Cx<State>) -> Result<El, RippleError> {
    let items = [
        ShortNavigationBarItem::new("Trails", state.destination == 0),
        ShortNavigationBarItem::new("Camps", state.destination == 1),
        ShortNavigationBarItem::new("Saved", state.destination == 2),
    ];
    let icons = [&TRAILS, &CAMP, &HEART];
    state.bar.view(
        cx,
        &items,
        |i, tint, size| icon(icons[i], size).color(tint),
        |s, i| s.destination = i,
    )
}
```

Use `destination` to choose the page above the bar. The callback reports the item's index in the slice, including in right-to-left layouts. Keep the same selection when you switch to a [navigation rail](/components/navigation-rail/) on a wider screen.

## Arrangement and icons

`ShortNavigationBarArrangement::EqualWeight` gives each destination the same width. Start with three to five items on a small screen. Each icon sits above its label, with the selected icon inside a 56 × 32 dp indicator.

For more room at the ends, initialize the bar with `ShortNavigationBar::new().arrangement(ShortNavigationBarArrangement::Centered)`. Items can grow to fit their content. Set `.icon_position(NavigationItemIconPosition::Start)` on each item to place its icon beside its label. Check `item.intrinsic_width(cx)` against each item's share of the available width before switching.

Try **Centered** in the [playground](/playground/). The example keeps the icons above their labels when space is tight. **Alerts** uses `.enabled(false)` while offline.

## Sizing and insets

The bar fills the available width and starts at 64 dp tall, before safe areas. Use `.width(dp)` in an unbounded parent. Rune measures the actual inner width during layout. Long labels can increase the height of the whole bar. Allow at least 48 dp per item because the touch target can't extend past its allocated width.

The default insets cover the horizontal edges and bottom. If the parent already reserves that space, use `.window_insets(NavigationPadding::default())` to avoid applying it twice.

## Interaction

Return `state.bar.poll(tx).expect("navigation bar")` from the [app poll hook](/get-started/#src-main-rs), combining it with any other rebuild flags. Call `state.bar.clear()` before removing the bar or replacing or reordering destinations. The bar tracks interactions by index.

Keep the icon decorative. The item owns the focus target and label. Use `ShortNavigationBarItem::icon_only("Saved", selected)` when you need to hide the visible label and keep its accessible name. Left and Right move focus; Enter or Space activates the focused destination.
