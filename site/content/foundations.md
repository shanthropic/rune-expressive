# Foundations

Set the theme once and read its values where you build the view.

## Theme

Retain one `ThemeScope` per boundary. The first boundary supplies Expressive light colors, Expressive motion, default typography and shapes. Nested themes inherit omitted settings.

```rust
MaterialExpressiveTheme::provide(&state.theme, &state.scope, cx, |cx| {
    let colors = ThemeValues::current(cx).color_scheme;
    rune::el().fill(colors.surface)
})
```

## Color and elevation

Use pairs like `surface` and `on_surface` for a background and its content. For dark mode, provide `MaterialExpressiveTheme::default().with_color_scheme(ColorScheme::dark())`. Retain one `SurfaceScope` per surface to resolve content color and accumulated tonal elevation.

To follow the system, choose between two retained themes with `cx.system_dark()` and reuse the same `ThemeScope`. In the [playground](/playground/), the theme button lets you compare both palettes without resetting your examples.

## Typography

`rune_expressive::text` uses the active body style. For a partial `TextStyleOverride`, `None` inherits the value. Raw Rune text needs explicit styling.

## Shape and layout

Use the active `Shapes` scale for corners and `MaterialShapes` for the polygon catalog. Resolve direction and size before drawing. A custom fill alone leaves clipping and hit testing unchanged.

## Motion

Use `MotionScheme` for the active springs. Sync reduced motion each build, start with `animate_to_tx`, then call `poll_live` from Rune’s poll hook. Bind the live value directly.

Keep calling the poll hook when visibility changes so controls can cancel held input. Motion stops requesting frames while the window is hidden. Rune schedules a poll when the window becomes visible again.

## Scrolling

Retain one `ScrollViewport` for each bounded scroll area. Use `view_x` for horizontal scrolling and `view_xy` for both axes.

```rust
state.viewport.view(cx, content).key("feed").w_full().h(600.0)
```

Touch can stretch overflowing content. Reduced motion and CPU rendering use native feedback. Browser wheels stop at the edge. Add `.scroll_mouse_drag(true)` to enable Rune's native mouse dragging, as in the [playground](/playground/). Rune handles click cancellation and momentum without a browser input bridge.
