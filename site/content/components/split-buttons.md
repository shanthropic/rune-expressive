# Split buttons

Pair a primary action with a separate, related action.

## Example

Keep `actions: [ButtonInteractions; 2]` and two booleans in app state. Each half gets its own callback.

```rust
SplitButtonLayout::new("Play", "Shuffle")
    .trailing_checked(state.shuffle)
    .view_with_interactions(
        cx,
        &state.actions[0],
        &state.actions[1],
        |s| s.playing = true,
        |s| s.shuffle = !s.shuffle,
    )?
```

## Defaults

`SplitButtonLayout::new` starts filled and small. The trailing action becomes a toggle when you supply `trailing_checked`. Your app owns its value and any additional content it opens.

## Interaction

Poll both actions with `ButtonInteractions::poll_all(&state.actions, tx)`. Use the returned boolean to request a rebuild.

## Accessibility

Label both actions independently. `SplitButtonAction::new("Shuffle").content(icon)` keeps the accessible label when an icon replaces the text.
