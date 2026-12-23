# Extended FABs

Pair a floating action button with a short label, with or without a leading icon.

## Example

Choose the `SmallExtendedFloatingActionButton` size and retain one `ButtonInteractions` per action.

```rust
SmallExtendedFloatingActionButton::new("Archive")
    .view_with_interactions(cx, &state.archive, |s| s.archived = true)?
```

Build the icon overload with `view_with_interactions_and_icon`; the icon builder receives the content color and icon side length.

```rust
MediumExtendedFloatingActionButton::new("New note")
    .view_with_interactions_and_icon(
        cx,
        &state.note,
        |tint, size| rune::icon(&EDIT, size).color(tint),
        |s| s.draft = true,
    )?
```

## Sizes

| Type | Minimum height | Icon | Label style | Shape |
| --- | ---: | ---: | --- | --- |
| `SmallExtendedFloatingActionButton` | 56 dp | 24 dp | `TitleMedium` | `CornerLarge` |
| `MediumExtendedFloatingActionButton` | 80 dp | 28 dp | `TitleLarge` | `CornerLargeIncreased` |
| `LargeExtendedFloatingActionButton` | 96 dp | 36 dp | `HeadlineSmall` | `CornerExtraLarge` |

All three default to expanded, `primaryContainer` colors and level 3 resting elevation. Use `colors`, `elevation`, `shape` and `enabled` to override them.

## Content and interaction

The text-only `view` and `view_with_interactions` center the label with size-dependent horizontal padding. The icon variants add the icon before the label with size-dependent spacing. Call `.expanded(false)` on the icon variants to collapse the row to the icon; content changes directly without a width or alpha transition.

`.content()` replaces the built-in icon and label, retaining the default container padding and the label as its accessible name. This raw element is caller-styled; the icon callback is not called when custom content is present.

For inherited foreground, size-specific typography and accumulated tonal elevation, use `view_with_content_builder` or `view_with_interactions_and_content_builder`. Keep one `TextStyleScope` and `SurfaceScope` per action in app state, initialized with `new()`. These builders also retain the default container padding; custom content owns its inner layout and ignores `expanded`.

This helper builds inside the app's theme scope. Pass the retained scopes and interaction state, poll the interaction state from the app hook, and supply the action callback:

```rust
use rune::{Cx, El};
use rune_expressive::{
    ButtonInteractions, RippleError, SmallExtendedFloatingActionButton,
    SurfaceScope, TextStyleScope,
};

fn archive<S: 'static>(
    cx: &mut Cx<S>,
    text_scope: &TextStyleScope,
    surface_scope: &SurfaceScope,
    interactions: &ButtonInteractions,
    on_press: impl Fn(&mut S) + 'static,
) -> Result<El, RippleError> {
    SmallExtendedFloatingActionButton::new("Archive")
        .view_with_interactions_and_content_builder(
            cx,
            text_scope,
            surface_scope,
            interactions,
            |cx| rune_expressive::text(cx, "Archive")
                .expect("theme scope")
                .expect("valid text metrics"),
            on_press,
        )
}
```

The public text adapter reads the scoped color and text style; raw `rune::text` and icons still need explicit styling. Nested surfaces can read the accumulated tonal elevation within the closure.

Poll retained actions with `ButtonInteractions::poll_button(tx)` in the [app poll hook](/get-started/#src-main-rs) and call `clear()` when removing an action. `view` and `view_with_icon` provide activation, hover and focus without press motion.

## Accessibility

Use a verb phrase for the label. Keep the label meaningful when collapsed because it remains the action's accessible name. The 48 dp minimum interactive target wraps every visual size.
