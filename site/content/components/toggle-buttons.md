# Toggle buttons

Use a toggle button for a labeled choice that stays on or off until the user changes it.

## Example

Store `captions: bool` and `press: ButtonInteractions` in app state. The callback receives the requested value. Build the next frame with the value your app accepts.

```rust
use rune_expressive::components::toggle_button::ToggleButton;

ToggleButton::filled_tonal("Captions", state.captions)
    .view_with_interactions(cx, &state.press, |s, checked| {
        s.captions = checked;
    })?
```

## Styles and sizes

`ToggleButton::new` defaults to `filled` and `ButtonSize::Small`. Choose `elevated`, `filled_tonal` or `outlined` for a different emphasis. The outlined style loses its border when checked.

Use `.size(ButtonSize::Medium)` to change the minimum visual height. All [five button sizes](/components/buttons/#styles-and-sizes) adjust the label, padding, icon and corners together. Add a leading icon with `.icon(|tint, dp| rune::icon(&CAPTIONS, dp).color(tint))` using your own artwork.

## Interaction

Retain one `ButtonInteractions` per toggle. Call `state.press.poll_button(tx)` in the [app poll hook](/get-started/#src-main-rs), rebuild on `Ok(true)` and call `clear()` when you remove the toggle. The pressed shape takes precedence while held. On release, the corners move to the shape for the current checked value. `view` supports activation without retained press feedback.

When replacing a toggle, give the returned element a different Rune key with `.key(action_id)`. Keep that key stable while the same action changes state. `clear()` resets feedback alone: Rune can deliver a held press to a replacement handler at the same path.

## Accessibility

Keep the label stable. The checkbox announces its checked state separately. **Space** activates on release; **Escape** cancels a held press. Use `.enabled(false)` to keep the state visible while preventing changes.

For one choice among several options, use a [single-selection button group](/components/button-groups/#example).
