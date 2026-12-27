# Navigation rail

Place a column of destinations beside your content and expand it to show labels next to the icons.

## Example

Keep `rail: WideNavigationRailState`, `toggle: ButtonInteractions` and `destination: usize` in `State`. Initialize each with `Default::default()`. Supply static `rune::Icon` values for the header and destinations. Build the rail inside the [theme](/foundations/#theme) and place it next to the page in a row.

```rust
use rune::{Cx, El, icon};
use rune_expressive::{
    ButtonInteractions, IconButton, RippleError, WideNavigationRail,
    WideNavigationRailItem, WideNavigationRailState,
};

fn navigation(state: &State, cx: &mut Cx<State>) -> Result<El, RippleError> {
    let expanded = state.rail.is_expanded();
    let action = if expanded { "Collapse rail" } else { "Expand rail" };
    let header = IconButton::new(action)
        .view_with_interactions(
            cx,
            &state.toggle,
            |tint, size| icon(&MENU, size).color(tint),
            |s| s.rail.toggle(),
        )?
        .expanded(expanded);
    let items = [
        WideNavigationRailItem::new("Trails", state.destination == 0),
        WideNavigationRailItem::new("Camps", state.destination == 1),
        WideNavigationRailItem::new("Saved", state.destination == 2),
    ];
    let icons = [&TRAILS, &CAMP, &HEART];
    WideNavigationRail::new().header(header).view(
        cx,
        &state.rail,
        &items,
        |i, tint, size| icon(icons[i], size).color(tint),
        |s, i| s.destination = i,
    )
}
```

## Expansion and padding

`WideNavigationRailState::default()` starts collapsed. Use `expand()`, `collapse()` or `toggle()` to change the target. `is_expanded()` reports the requested state, so the header can update as soon as the user activates it. The selected destination stays in your app state.

Give the row a bounded height. The rail starts at 96 dp wide and expands to between 220 and 360 dp, depending on the labels and header. Rune measures the header after layout. Use `item.intrinsic_height(cx, expanded, available_width)` to account for text scaling and wrapping. If the inline rail would clip destinations, switch to a [navigation bar](/components/navigation-bar/).

By default the icon moves from above the label to its logical start on expansion. Use `.icon_position(NavigationItemIconPosition::Top)` on an item to keep its icon above the label. `WideNavigationRailItem::icon_only("Saved", selected)` keeps a spoken name and uses a circular indicator.

Use `.content_padding(NavigationPadding::symmetric(0.0, 12.0))` on the rail for 12 dp above and below its contents. On a labeled item, `.indicator_padding(NavigationPadding::symmetric(16.0, 12.0))` sets the space inside the indicator in both states. `.indicator_paddings(collapsed, expanded)` interpolates as the icon moves. A fixed top icon always uses `collapsed`, and a fixed start icon always uses `expanded`.

## Modal rail

Use [ModalWideNavigationRail](/api/rune_expressive/components/navigation/struct.ModalWideNavigationRail.html) when the expanded rail should overlay the page. Its `view` takes the same arguments as the inline rail. Keep a separate `WideNavigationRailState` if both presentations are mounted.

By default, the collapsed rail reserves its width and focus returns to the header's selected or first focusable control. For an external opener, use `.hide_on_collapse(true)` and call `expand()` from the button. Pass the button's key to `.focus_return(...)` and provide a close action in the header. Use an explicit key for a header with multiple actions, too.

Escape, Android Back and a press on the scrim dismiss the rail by default. With `.hide_on_collapse(true)`, users can also swipe it away. Scrim and swipe dismissal let the rail slide out before changing the shared target. To dismiss after selection, call `collapse()` in the selection callback.

Use `.scrollable_content(true)` to stack the modal header and destinations at the top and let them scroll together when space runs out. Set `.accessibility_labels("Navegación", "Cerrar navegación")` to supply localized names for the dialog and scrim action.

If a scrolling or clipped parent would cut off the dialog, mount an `El::overlay_target` across the window after the page content and pass its name to the rail's `.overlay_target(...)`.

In the [playground](/playground/), choose **Open rail**, then **Camps**. The rail and bar share the selected destination. **Alerts** stays disabled with `.enabled(false)`.

## Interaction

Up and Down move focus between available destinations. Press Enter or release Space to activate the focused item. Keep icon content decorative so each destination has one focus target.

Poll the rail and its [header button](/components/icon-buttons/) in the [app poll hook](/get-started/#src-main-rs). Poll both even when one already requested a rebuild.

```rust
poll: Some(|state, _, tx| {
    let mut rebuild = state.rail.poll(tx).expect("navigation rail");
    rebuild |= state.toggle.poll_button(tx).expect("rail toggle");
    rebuild
}),
```

Call `state.rail.clear()` before removing the rail or replacing or reordering destinations. It clears interactions by index and keeps the requested expansion state. Clear the button's interactions when you remove it too.
