# Button groups

Group related actions or let people choose from a small set.

## Example

Retain `group: ButtonGroup` initialized with `ButtonGroup::connected()` and `period: usize` in app state. Build the row with a mutable Rune context.

```rust
let labels = ["Day", "Week", "Month"];
let items = std::array::from_fn::<_, 3, _>(|i| {
    ButtonGroupItem::new(88.0).checked(state.period == i)
});
state.group.view(cx, &items, |cx, slot| {
    let i = slot.index;
    slot.button(cx, Button::filled(labels[i]), move |s| s.period = i)
})?
```

## Layout

`ButtonGroup::new()` uses 12 dp gaps. Connected groups use 2 dp gaps and shape each slot by position. The pressed button expands by 15% by default, taking available space from its neighbors.

With `view_with_overflow`, use `slot.index` to find the first hidden action. Connect the overflow button to a [vertical menu](/components/menus/) and build one item for each hidden action.

## Interaction

Call `state.group.poll(tx)` once per row and rebuild when it returns `Ok(true)`. Call `clear()` before replacing, reordering or removing actions. The group tracks them by index.

`slot.button` animates an outlined choice’s border as selection changes. For enabled, unchecked choices, `slot.icon_button` uses `on_surface_variant` for standard and outlined icons and `outline_variant` for the border.

## Accessibility

Use `checked` for choices. Omit it for commands like **Previous** and **Next**. Give each slot enough resting width for its label. Space activates on release. Press Escape or move focus before releasing Space to cancel.
