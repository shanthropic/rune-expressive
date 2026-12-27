# Icon buttons

Use a familiar icon for a compact action with an accessible name.

## Example

Supply your own `BOOKMARK` icon. Store `bookmark: ButtonInteractions` and `saved: bool` in app state. Return the element from a view helper that handles `RippleError`.

```rust
IconButton::filled("Bookmark")
    .width(IconButtonWidthOption::Wide)
    .view_with_interactions(
        cx,
        &state.bookmark,
        |tint, size| rune::icon(&BOOKMARK, size).color(tint),
        |s| s.saved = !s.saved,
    )?
    .checked(state.saved)
```

## Styles and widths

`IconButton::new` defaults to `standard`, `ButtonSize::Small` and `Uniform` width. Other styles are `filled`, `filled_tonal` and `outlined`. Choose `Narrow` or `Wide` to change the width while keeping the icon size.

## Interaction

Call `state.bookmark.poll_button(tx)` in the [app poll hook](/get-started/#src-main-rs). Choose the icon artwork from the same `saved` value that drives `.checked()`.

## Accessibility

Give the outer action a name even when the icon is recognizable. Keep the name stable for a toggle and expose its checked state.

For an overflow action, give the button a name such as **Route options** and connect it to a [vertical menu](/components/menus/#focus-and-dismissal).
