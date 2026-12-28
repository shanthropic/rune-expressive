# Menus

Open a vertical menu beside a button to run a command, toggle a setting or choose one option.

## Route options

Keep `popup: DropdownMenuPopup` and `press: ButtonInteractions` in `State`. Initialize each with `new()`. Start `expanded`, `reversed`, `round_trip` and `miles` at `false`. Build the window content inside the [theme](/foundations/#theme), using your own `CHECK` icon.

```rust
use rune::{Cx, El, el};
use rune_expressive::{
    Button, CheckableDropdownMenuItem, DropdownMenuGroup, DropdownMenuItem,
    RippleError, SelectableDropdownMenuItem,
};

fn route_options(state: &State, cx: &mut Cx<State>) -> Result<El, RippleError> {
    let anchor = "route-options";
    let button = Button::filled_tonal("Route options")
        .view_with_interactions(cx, &state.press, |s| s.expanded = true)?;
    let trigger = state.popup.trigger(button, anchor, state.expanded);

    let reverse = DropdownMenuItem::new("Reverse route", |s: &mut State| {
        s.reversed = !s.reversed;
        s.expanded = false;
    });
    let trip = CheckableDropdownMenuItem::new(
        "Round trip", state.round_trip, |s: &mut State, checked| s.round_trip = checked,
    )
    .supporting_text("Include the walk back")
    .checked_leading_icon(&CHECK);
    let actions = DropdownMenuGroup::new().item(reverse).item(trip);

    let mut units = DropdownMenuGroup::new().vibrant(true);
    for (name, miles) in [("Kilometers", false), ("Miles", true)] {
        let unit = SelectableDropdownMenuItem::new(
            name, state.miles == miles, move |s: &mut State| s.miles = miles,
        );
        units = units.item(unit.selected_leading_icon(&CHECK));
    }

    let mut root = el().w_full().h_full().center().child(trigger);
    if let Some(menu) = state.popup.view(
        cx, state.expanded, anchor, vec![actions, units], |s| s.expanded = false,
    )? {
        root = root.child(menu);
    }
    Ok(root)
}
```

## Actions and choices

In **Vertical menus** in the [playground](/playground/), open **Route options**. **Reverse route** swaps the endpoints and closes the popup. **Round trip** changes the distance and leaves the menu open. Choose **Miles** to change the unit without changing the trip. Both unit rows read the same value, so only one can be selected.

Callbacks decide when to close the menu. A checkable item passes the new boolean to its callback. A selectable item calls its handler even when it already represents the current choice. Use `.enabled(false)` to keep an unavailable action such as **Share route** visible while skipping it during keyboard navigation.

Use `.leading_icon(&ICON)` for a regular icon. Set `.checked_leading_icon(&CHECK)` on a checkable row or `.selected_leading_icon(&CHECK)` on a selectable row. Without a regular icon, the row makes room for the check as it appears. Add a second line with `.supporting_text(...)` or a short suffix with `.trailing_text("km")`.

## Groups and placement

Groups share the width of the widest group and sit 2 dp apart. Add a heading and separator with `.label("Distance units").divider()`. Use `.vibrant(true)` to emphasize a group with the theme’s tertiary colors.

The popup calls `MenuDefaults::group_shape(cx, index, count)` across groups and `MenuDefaults::item_shape(cx, index, count)` within each group. A single group has large corners. A single item uses the same extra-small corners as a middle item. Checked and selected items have medium corners. If you override these defaults with `.shape(...)` on actions or `.shapes(...)` on choices and groups, use rounded corners that Rune can clip.

For an overflow menu, give the [icon button](/components/icon-buttons/) a descriptive name and a unique key. Pass that same key to `view`. The popup prefers the space below the trigger and can open above it. Attach the returned element to the window root outside any [scroll viewport](/foundations/#scrolling). Tall menus scroll as one column within the visible area, clear of device insets and the software keyboard. Rune tracks the trigger’s layout position, so avoid paint transforms such as zoom on its ancestors.

## Exposed dropdowns

Retain an `ExposedDropdownMenuBox` per [text field](/components/text-fields/). Give it the editor's key and mark the surrounding field with `bounds`. By default, the menu matches the field width, including its icons, up to the full usable width of the window. Call `match_anchor_width(false)` to size it from the rows instead.

For a fixed list, connect the editor or trigger with `menu_anchor`. For filtering, keep the user's open request in `state.open_requested`. Build the filtered `groups` first, then pass the same request and groups to `filtered_menu_anchor` on each anchor and to `view`.

```rust
let requested = state.open_requested;
let field = TextField::new(&state.route)
    .single_line()
    .label("Meeting point")
    .configure_container(|field| state.routes.bounds(field))
    .configure_input(|editor| {
        state.routes.filtered_menu_anchor(
            editor, ExposedDropdownMenuAnchorType::PrimaryEditable,
            requested, &groups, true, |s: &mut State, open| s.open_requested = open,
        )
    })
    .view(cx, |s: &mut State| &mut s.route)?;
root = root.child(field);
if let Some(menu) = state.routes.view(cx, requested, groups, |s| s.open_requested = false)? {
    root = root.child(menu);
}
```

When no rows match, the anchors report collapsed and `view` immediately returns `None`. The request stays open so the menu can reappear when matches return. Press **Escape** on a focused, enabled anchor to cancel that request. For a trailing arrow, use `state.routes.effective_expanded(requested, &groups)` before moving the groups into `view`. Disabled rows still count as visible choices; headings and dividers alone do not.

Use `PrimaryNotEditable` on a read-only trigger to move focus into the menu. With `PrimaryEditable`, pressing a row keeps focus in the editor so you can keep typing. **Enter** toggles the menu and **Space** inserts a space. **Up**, **Down** or **Tab** moves into the open menu when it has an enabled choice.

Use `SecondaryEditable` on a trailing button with its own accessible label. While the popup is open, **Escape** requests dismissal even when only the trailing button can open the menu.

Mount the popup outside the scroll area and call `poll` through the closing animation. Clear the controller before replacing the choices at existing positions.

## Submenus

Open **Route options → Map style** in the playground. Choosing **Satellite map** updates the radio buttons in the map panel and leaves both menus open.

Retain a second popup with `.position_provider(DropdownMenuPopupPositionProvider::new(MenuAnchorPosition::End))`. Connect its parent action with `.submenu(&child, "route-map-style", child_open)` and build the child after the parent using `"route-map-style"` as its anchor. Poll both popups and close the child when closing the parent.

Set `.focusable(false)` on the child to keep the parent interactive. Presses on a heading, separator or padding stay inside the child. Pressing another parent item can dismiss the child and activate that item. **Escape** and Android **Back** stay with the parent.

## Focus and dismissal

`trigger` exposes the expansion state and links the button to the open popup. Use **Up** and **Down** to move focus without changing the selection. Press **Enter** or release **Space** to activate the focused item. In a button-triggered menu, clicking a row also moves focus there, so you can continue with the keyboard.

**Escape**, Android **Back** or a press outside the menu requests dismissal. Set `expanded` to `false` in the dismissal callback so focus can return to the trigger. A canceled Back swipe leaves the menu open. A second Back gesture during exit stays with the popup. Closing during the opening animation removes the popup immediately.

## Retained state

Keep one popup per trigger. Continue calling `view` with the groups during the exit animation. Poll both the trigger and popup in the [app poll hook](/get-started/#src-main-rs):

```rust
poll: Some(|state, _, tx| {
    let button = state.press.poll_button(tx).expect("button update");
    let menu = state.popup.poll(tx).expect("menu update");
    button || menu
}),
```

The popup tracks groups and items by position. Call `state.popup.clear()` before replacing, reordering or removing them. Clear the button interactions when removing the trigger.
