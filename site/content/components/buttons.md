# Buttons

Use a button for one action with a visible label.

## Example

In the [starter app](/get-started/#src-main-rs), import `rune_expressive::ButtonSize` and replace the button builder.

```rust
let label = format!("Count {}", state.count);
let button = Button::filled_tonal(label)
    .size(ButtonSize::Medium)
    .view_with_interactions(cx, &state.press, |s| {
        s.count += 1;
    })
    .expect("button layout");
```

## Styles and sizes

`Button::new` defaults to `filled` and `ButtonSize::Small`. Choose `filled_tonal`, `elevated`, `outlined` or `text` to change emphasis.

| Size | Visual height |
| --- | ---: |
| `ExtraSmall` | 32 dp |
| `Small` | 40 dp |
| `Medium` | 56 dp |
| `Large` | 96 dp |
| `ExtraLarge` | 136 dp |

## Interaction

Keep one `ButtonInteractions` per action. Call `state.press.poll_button(tx)` in the app poll hook and `clear()` when removing the action. `view` supports activation, hover and focus without a press ripple or corner motion.

Focus a button with **Tab**. Hold **Space** to press it and release to activate it. Moving focus away or pressing **Escape** before release cancels the action.

## Accessibility

Name the action with a verb. Keep the default 48 dp minimum target for compact sizes. Use `.enabled(false)` to disable activation.
