# Switches

Turn a single setting on or off immediately.

## Example

Store `alerts: bool` and `alerts_switch: SwitchState` in app state. Initialize the switch state with `SwitchState::default()`. In a themed view helper, handle `RippleError` and return the element:

```rust
let label = "Trail alerts";
let toggle = Switch::new(state.alerts)
    .label(label)
    .view_with_state(cx, &state.alerts_switch, |s, checked| {
        s.alerts = checked;
    })?;
let caption = text(cx, label).expect("theme").expect("layout");
rune::row()
    .items_center()
    .gap(12.0)
    .child(caption.a11y_hidden())
    .child(toggle)
```

Keep the accessible name stable. The switch exposes its checked state separately. Assign the callback's `checked` value and pass it back to `Switch::new` on the next build. Use `.enabled(false)` when the setting is unavailable.

## Interaction

Click or tap the switch, or focus it with Tab and press Space or Enter. Drag the thumb horizontally to change the setting. A slow drag settles at the nearer end of the track; a quick flick can cross the midpoint. A new horizontal drag can interrupt the thumb as it settles. If the app declines the change, the thumb returns to the value supplied by the app.

In **Map layers** in the [playground](/playground/), toggle **Trails** and **Campsites** independently. The summary below shows how many layers are visible.

## Thumb icon

Supply your own `CHECK` and `CLOSE` icons. Choose the artwork from the same value that drives the switch, and use the supplied tint and size.

```rust
let icon = if state.alerts { &CHECK } else { &CLOSE };
Switch::new(state.alerts)
    .label("Trail alerts")
    .thumb_content(move |tint, size| rune::icon(icon, size).color(tint))
    .view_with_state(cx, &state.alerts_switch, |s, checked| s.alerts = checked)?
```

The track measures 52 × 32 dp. At rest, the thumb is 16 dp when empty and off, or 24 dp when checked or carrying an icon. The default icon size is 16 dp.

## Settings rows

When the entire [list row](/components/lists/#actions-and-accessibility) toggles a setting, use `Switch::new(state.alerts).view(cx, &state.alerts_switch)?` as a passive trailing indicator. Use `SegmentedListItem::toggleable` with `.configure_primary(|row| row.role("switch"))` so the row exposes the setting as a switch. Keep the checked and enabled states in sync on both.

## Retained state

Keep one `SwitchState` per setting, including passive indicators. Return the rebuild flag from the [app poll hook](/get-started/#src-main-rs):

```rust
poll: Some(|state, _, tx| {
    state.alerts_switch.poll(tx).expect("switch update")
}),
```

Call `clear()` when removing the switch or reusing its state for another setting.
