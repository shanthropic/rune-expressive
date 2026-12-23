# FAB menu

Reveal a short column of related actions above a toggleable floating action button.

## Example

Keep `menu: FloatingActionButtonMenu`, `toggle: ToggleFloatingActionButton` and `expanded: bool` in app state. The caller owns expansion and supplies the same value to the menu and trigger. Return the element from a view helper that handles `RippleError`.

```rust
let items = [
    FloatingActionButtonMenuItem::new("Favorite").icon(&HEART),
    FloatingActionButtonMenuItem::new("Share").icon(&SHARE),
];
let trigger = state.toggle.view(cx, state.expanded, |tint, size| {
    rune::icon(if state.expanded { &CLOSE } else { &EDIT }, size).color(tint)
}, |s, checked| s.expanded = checked)?;
state.menu.view(cx, state.expanded, trigger, &items, |s, index| {
    s.expanded = false;
    s.record(index);
})?
```

Call `state.menu.poll(tx)` and `state.toggle.poll(tx)` in the [app poll hook](/get-started/#src-main-rs). Both return `true` when a rebuild is needed.

## Items

`FloatingActionButtonMenuItem::new` sets the label, the accessible name and the default `TitleMedium` text style. Add a 24 dp leading icon with `.icon(&ICON)`. Items use `primaryContainer` containers, 56 dp minimum height, full corner shapes, 24 dp horizontal padding and level 0 elevation.

Use `.content()` for custom row content and `.content_width_dp()` to supply its intrinsic width for the reveal animation; without it the item animates from the 56 dp minimum width. `.container_color()`, `.content_color()` and `.enabled(false)` override defaults. `.view(cx, on_press)` builds a standalone item without the retained menu animation.

## Motion and layout

On expansion, items stagger into view from nearest the trigger upward using `SlowEffects` with a one-item visibility threshold. Width uses `FastSpatial` and alpha uses `FastEffects`. Items compose on the first expansion, stay retained for collapse and collapse with the reverse stagger. Call `clear()` before removing the menu. `FloatingActionButtonMenu::new()` aligns items and the trigger to the logical end; `.horizontal_alignment()` accepts `FloatingActionButtonAlignment::Start`, `Center` or `End`.

This adapter does not scroll a height-constrained menu automatically. Wrap it in a bounded `ScrollViewport` when needed. Custom content needs `content_width_dp` for accurate width motion.

## Toggle button

`ToggleFloatingActionButton::new("Expand")` starts at 56 dp with a 16 dp corner radius and a 24 dp icon, then collapses to a 56 dp checked close button with a 28 dp corner radius and 20 dp icon. `.medium()` uses an 80 dp, 20 dp-radius, 28 dp-icon initial container; `.large()` uses 96 dp, 28 dp radius and 36 dp icon. Customize with `container_size`, `container_corner_radius`, `icon_size`, `container_colors`, `icon_colors` and `content_alignment`.

The button interpolates size, corner radius, colors and icon size with `FastSpatial` and reserves the initial size so the control narrows toward its alignment edge. `view` passes the interpolated tint and icon size; `view_with_progress` also passes checked progress, with endpoints 0 for unchecked and 1 for checked, so the glyph can switch at a threshold. Spatial springs may overshoot those endpoints. Call `poll` once per frame and `clear()` when removing the action.

## Accessibility

Give the trigger a stable name such as **Quick actions**. Pass its checked state to `view` or `view_with_progress`; the returned button exposes that state automatically. Each menu item exposes its label as a button name; its icon is decorative.

When the menu is expanded, forward **Tab** or **Down** from the trigger moves focus to the first available item. The remaining items follow document order.

To disable a whole example, close the menu and make its subtree inert at the caller boundary so neither trigger nor items can receive input or focus. Mark the wrapper disabled for unavailable-state semantics, dim the trigger as needed, and use `.enabled(false)` on the items. The toggle has no disabled builder.
