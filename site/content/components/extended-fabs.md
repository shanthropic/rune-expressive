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

The text-only `view` and `view_with_interactions` center the label with size-dependent horizontal padding. The icon variants add the icon before the label with size-dependent spacing. Use `.expanded(false)` for an immediate change to the icon alone, or `animate_expansion` for a transition.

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

If another action can replace the FAB while a pointer or Space is held, apply `.key(action_id)` to the outer `El` returned by the view. Keep the key stable through expansion and collapse. Give the replacement a distinct key so releasing the press cannot activate it.

## Animated expansion

Try **Compact** in the playground to collapse **New note** and **Archive**. Retain a separate [`ExtendedFloatingActionButtonExpansion`](/api/rune_expressive/components/fab/struct.ExtendedFloatingActionButtonExpansion.html) for each action, initialized with `new()`. Pass the expansion decision on each build. For example, show the label while the first list item is visible:

```rust
MediumExtendedFloatingActionButton::new("New note")
    .animate_expansion(&state.expansion, state.first_visible_item == 0)
    .view_with_interactions_and_icon(
        cx,
        &state.note,
        |tint, size| rune::icon(&EDIT, size).color(tint),
        |s| s.draft = true,
    )?
```

Poll both retained values, and call `clear()` on each when removing the action:

```rust
let mut changed = state.expansion.poll(tx)?;
changed |= state.note.poll_button(tx)?;
```

The first build and reduced-motion changes use the requested size immediately. Otherwise `FastSpatial` animates between the minimum square and the measured row width. `FastEffects` fades the label independently. The label stays in layout until both motions finish collapsing. Reversing the transition starts from the current animation. All three sizes support this behavior, including `view_with_icon` without a press ripple.

The reveal starts at the physical left edge. The row keeps its reading direction and a stable width throughout the transition. For a narrow slot, pass `.available_width_dp(slot_width)` on each build, including the icon and padding in `slot_width`. Rune cannot read the parent's width constraint during construction. Without that limit, the row uses its intrinsic width and a narrow parent can clip the label.

To hide the entire action, add [animated visibility](/components/floating-action-buttons/#animated-visibility) with its own retained state. Keep building the action and polling both transitions while hidden so expansion can finish or reverse.

## Accessibility

Use a verb phrase for the label. Keep the label meaningful when collapsed because it remains the action's accessible name. The 48 dp minimum interactive target wraps every visual size.
