# Button groups

Group related actions or let people choose from a small set.

## Example

Retain `group: ButtonGroup` initialized with `ButtonGroup::connected()` and `period: usize` in app state. Use `view_single_select` to present a named set of radio choices.

```rust
use rune_expressive::components::toggle_button::ToggleButton;

let labels = ["Day", "Week", "Month"];
state.group.view_single_select(
    cx, "Period", state.period, &[ButtonGroupItem::new(88.0); 3],
    |i, checked| ToggleButton::filled(labels[i], checked),
    |s, i| s.period = i,
)?
```

## Layout

`ButtonGroup::new()` uses 12 dp gaps. Connected groups use 2 dp gaps and shape each slot by position. The pressed button expands by 15% by default, taking available space from its neighbors.

With `view_with_overflow`, use `slot.index` to find the first hidden action. Connect the overflow button to a [vertical menu](/components/menus/) and build one item for each hidden action.

## Vertical choices

Retain a `rune_expressive::components::button_group::VerticalButtonGroup` initialized with `VerticalButtonGroup::new()`. It stacks [toggle buttons](/components/toggle-buttons/) with rounded outer ends. The selected choice is fully rounded. Use a common width to align labels of different lengths.

```rust
let labels = ["Day", "Week", "Month"];
state.column.view(
    cx, "Period", state.period, labels.len(),
    |i, checked| ToggleButton::filled(labels[i], checked).width(112.0),
    |s, i| s.period = i,
)?
```

Small buttons start 42 dp apart. Each 40 dp face has 1 dp of padding above it and 7 dp below it. The 48 dp targets overlap, and the next target starts halfway through the 2 dp gap. Labels can wrap and increase the height. Pressing a choice keeps its width steady.

## Interaction

Call `poll(tx)` once per retained row or column and rebuild when it returns `Ok(true)`. The group tracks choices by index. Call the **group’s** `clear()` before replacing, reordering or removing actions so the next build assigns fresh Rune keys. Clearing only a member’s `ButtonInteractions` leaves the same key in place, so releasing a held press can activate the replacement.

`slot.button` animates an outlined choice’s border as selection changes. For enabled, unchecked choices, `slot.icon_button` uses `on_surface_variant` for standard and outlined icons and `outline_variant` for the border.

## Accessibility

Use **Tab** to enter a single-selection group and the arrow keys to select a different choice. Activating the current choice keeps it selected. For independent choices, use `group.view` with `slot.toggle_button` and a separate checked value for each option. Use `slot.button` without `checked` for commands like **Previous** and **Next**.

Give each slot enough resting width for its label. **Space** activates on release. Press **Escape** or move focus before releasing Space to cancel.
