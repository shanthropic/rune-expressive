# Floating action buttons

Highlight a screen's primary action with a prominent icon button.

## Example

Store `compose: ButtonInteractions` in app state and return the element from a view helper that handles `RippleError`.

```rust
MediumFloatingActionButton::new("Compose")
    .view_with_interactions(
        cx,
        &state.compose,
        |tint, size| rune::icon(&CREATE, size).color(tint),
        |s| s.composing = true,
    )?
```

## Sizes and defaults

`MediumFloatingActionButton` uses an 80 dp minimum square container, a 28 dp icon, the theme's `CornerLargeIncreased` shape and `primaryContainer` colors. Shadow elevation rests at level 3 and rises to level 4 on hover.

`FloatingActionButtonDefaults` exposes the size, shape, color and elevation values. Use `MediumFloatingActionButton::colors` with `FloatingActionButtonColors::primary`, `secondary_container` or `primary_container`, and `FloatingActionButtonElevation::new` or `FloatingActionButtonDefaults::lowered_elevation()` to customize them. Pass `.shape()` to replace the theme shape.

## Scoped content

Use `view_with_content_builder` to build custom content within the FAB's foreground, `LabelLarge` text style and accumulated tonal elevation. Retain one `TextStyleScope` and `SurfaceScope` per action in app state, each initialized with `new()`. Call this helper inside the app's theme scope:

```rust
use rune::{Cx, El};
use rune_expressive::{MediumFloatingActionButton, SurfaceScope, TextStyleScope};

fn add<S: 'static>(
    cx: &mut Cx<S>,
    text_scope: &TextStyleScope,
    surface_scope: &SurfaceScope,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    MediumFloatingActionButton::new("Add")
        .view_with_content_builder(
            cx,
            text_scope,
            surface_scope,
            |cx| rune_expressive::text(cx, "+")
                .expect("theme scope")
                .expect("valid text metrics"),
            on_press,
        )
}
```

`view_with_interactions_and_content_builder` adds a retained `ButtonInteractions` argument after the two scopes for ripple and elevation motion. The public text adapter inherits the scoped color and typography; raw Rune text and icons still require explicit styling. Nested surfaces can read accumulated tonal elevation inside the closure.

## Interaction

Keep one `ButtonInteractions` per action. Call `state.compose.poll_button(tx)` in the [app poll hook](/get-started/#src-main-rs) and `clear()` when removing the action. `view` supports activation, hover and focus without a press ripple or elevation motion. The target is at least 48 dp and grows to fit the 80 dp visual. `.minimum_interactive_size(false)` opts out of a larger scoped layout reservation, not the minimum hit target.

## Accessibility

Name the action with a verb such as **Compose**. The icon receives the resolved content color. `.enabled(false)` disables activation and dims the container.
