# App bars

Give a screen a title at the top and keep its actions within reach at the bottom.

## Top app bar

Place `TopAppBar` first in a bounded column, above the [scroll viewport](/foundations/#scrolling). Retain one [`TopAppBarScope`](/api/rune_expressive/components/app_bar/struct.TopAppBarScope.html) per bar. Here `state.top` is initialized with `TopAppBarScope::new()`.

```rust
use rune_expressive::{TopAppBar, TopAppBarAlignment};

TopAppBar::new("Fox ridge")
    .subtitle("4 km · 1 hour")
    .title_horizontal_alignment(TopAppBarAlignment::Center)
    .view(cx, &state.top)
```

The title and subtitle align to the logical start by default. Add a leading control with `.navigation_icon(...)` and return an array of trailing controls from `.actions(...)`. Give each [icon button](/components/icon-buttons/) its own accessible name and retained interactions. Call `state.top.poll(tx)` in the [app poll hook](/get-started/#src-main-rs) to animate the single row's background. Its live color updates need no rebuild.

## Adaptive actions

Use [`AppBarRow`](/api/rune_expressive/components/app_bar/struct.AppBarRow.html) as the only child of the actions slot. Put the most useful actions first. When space runs out, **More options** opens a [vertical menu](/components/menus/) with the remaining actions in order. `max_item_count` includes the menu button. Without a cap, only the available width limits the row.

Retain `actions: AppBarMenuState` alongside `top: TopAppBarScope`. Set `.overlay_target(AppBarMenuState::OVERLAY_TARGET)` once on the window root, outside scrolling content. Here `heart`, `map` and `share` are your icon builders, each taking a tint and a size in dp.

```rust
use rune_expressive::components::app_bar::{AppBarMenuState, AppBarRow, TopAppBar};

TopAppBar::new("Fox ridge")
    .actions(|cx| {
        let actions = AppBarRow::new()
            .max_item_count(2)
            .toggleable_item("Save", state.saved, heart, |s: &mut State, value| {
                s.saved = value;
            })
            .clickable_item("Map", map, |s| s.map_open = true)
            .clickable_item("Share", share, |s| s.share_route())
            .item_enabled(state.can_share);
        [actions.view(cx, &state.actions).expect("valid action sizes")]
    })
    .view(cx, &state.top)
```

Return the rebuild flag from `state.actions.poll(tx)` alongside your other poll results. Call `state.actions.clear()` before removing, reordering or replacing actions. This closes the menu and gives the next row fresh keys so releasing a held press cannot activate its replacement. Keep the same keys when changing a toggle's checked state.

Built-in actions close the menu after activation. For a custom pair, pass `custom_item` the full inline width, an inline builder and a menu builder. Call `dismiss()` on the supplied menu state when the custom action should close it.

Use `available_extent(dp)` to leave extra room for a title. In a [floating toolbar](/components/floating-toolbars/), use one adaptive strip as the sole child of the leading, center or trailing group. The strip receives the space left after padding, the other groups and any companion button. For vertical placement use `view_vertical` and specify custom heights instead of widths.

## Flexible titles

Use [`MediumFlexibleTopAppBar`](/api/rune_expressive/components/app_bar/struct.MediumFlexibleTopAppBar.html) or [`LargeFlexibleTopAppBar`](/api/rune_expressive/components/app_bar/struct.LargeFlexibleTopAppBar.html) for a title below the actions. Both collapse to a 64 dp row. A subtitle increases the expanded height from 112 to 136 dp for medium and from 120 to 152 dp for large.

Use [`TwoRowsTopAppBar`](/api/rune_expressive/components/app_bar/struct.TwoRowsTopAppBar.html) when the collapsed title needs different content. `with_title` builds both rows. Use `text` in the supplied context so each row gets its own typography.

```rust
use rune_expressive::{TwoRowsTopAppBar, text};

TwoRowsTopAppBar::with_title(|cx, expanded| {
    let title = if expanded { "Trail guide" } else { "Fox ridge" };
    text(cx, title).expect("theme").expect("layout")
})
.scroll_behavior(&state.scroll)
.view(cx, &state.top)
```

## Scrolling

Initialize `state.scroll` with [`TopAppBarState::exit_until_collapsed()`](/api/rune_expressive/components/app_bar/struct.TopAppBarState.html) to shrink the title as the page scrolls and expand it at the start. Attach that same state to the bar and the scrolling content:

```rust
use rune_expressive::MediumFlexibleTopAppBar;

let bar = MediumFlexibleTopAppBar::new("Fox ridge")
    .scroll_behavior(&state.scroll)
    .view(cx, &state.top);
let feed = state.viewport.view(cx, content)
    .w_full()
    .grow(1.0)
    .min_h(0.0)
    .role("region")
    .label("Trail guide")
    .focusable(true)
    .keyboard_focus_only();
rune::col().w_full().h_full()
    .child(bar)
    .child(state.scroll.bind_viewport(feed))
```

Return the rebuild flag from `state.scroll.poll(tx)` in the app poll hook. Call `state.scroll.clear()` when removing the bar. Use `enter_always()` to expand as soon as scrolling reverses, or `pinned()` to keep the height fixed while tracking overlap.

`bind_viewport` picks up the current scroll position when you replace or clear the controller. To reset the page too, reset the viewport's scroll position. For two bars, call each controller's `on_viewport` from one stateful observer and use the top bar's `bind_wheel` on the viewport. If you replace a controller, pass it the last position from that observer.

Small wheel steps add up until the bar collapses. Rune reports touch and keyboard scrolling after the viewport moves, so the bar can move with the content. To pause the bar's response to scrolling, call `state.scroll.set_can_scroll(false)` and rebuild the viewport. You can still drag the bar directly.

The bar reopens when scrolling returns to the start or the content fits the viewport. If collapsing the bar removes the last bit of overflow, it stays open until there is enough content to scroll past it. At the start of the page, Tab to **Trail guide** and press Home, Page Up or Up to reveal hidden actions. These shortcuts work while the viewport itself has focus.

In the [playground](/playground/), choose **Two rows** and scroll the guide. You can also drag the bar or focus **Collapse top app bar** and press Space. The bottom controls stay visible.

## Bottom actions

Place [`FlexibleBottomAppBar`](/api/rune_expressive/components/app_bar/struct.FlexibleBottomAppBar.html) last in the column. Retain `bottom: SurfaceScope` in app state and build the actions inside `view` so they inherit the bar's content color. Here, **Details** opens a [modal bottom sheet](/components/bottom-sheets/#modal-sheet).

```rust
use rune_expressive::{Button, FlexibleBottomAppBar};

FlexibleBottomAppBar::new().view(cx, &state.bottom, |cx| {
    [
        Button::text("Details").view(cx, |s| s.details_open = true)
            .key("open-details")
            .has_popup(rune::HasPopup::Dialog)
            .expanded(state.details_open),
        Button::filled("Save").view(cx, |s| s.saved = true),
    ]
})
```

The 64 dp row places spare space between actions. To center them with a fixed gap, pass `BottomAppBarDefaults::FLEXIBLE_FIXED_ARRANGEMENT` to `.horizontal_arrangement(...)`. The bar adds the bottom and side safe areas. Set `.window_insets([0.0; 4])` if the parent already includes them.

For a bar that moves offscreen with the content, attach [`BottomAppBarState::exit_always()`](/api/rune_expressive/components/app_bar/struct.BottomAppBarState.html) with `.scroll_behavior(...)`, bind the viewport and poll as above. Keep the controls visible for screen reader users when your host cannot report screen reader activity.
