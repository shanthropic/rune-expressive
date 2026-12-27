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

Call `state.menu.poll(tx)` and `state.toggle.poll(tx)` in the [app poll hook](/get-started/#src-main-rs). Both return `true` when a rebuild is needed. Call both even while the window is hidden so they can cancel held presses. Animation resumes when the window becomes visible.

## Items

`FloatingActionButtonMenuItem::new` sets the label, the accessible name and the default `TitleMedium` text style. Add a 24 dp leading icon with `.icon(&ICON)`. Items use `primaryContainer` containers, full corner shapes, 24 dp horizontal padding and level 0 elevation. Each row starts at 56 dp high and grows to fit larger text, multiple lines or tall custom content.

Use `.content()` for a custom row and `.content_width_dp()` to supply its intrinsic width, including padding. Without a width, the reveal targets the 56 dp minimum. `.container_color()`, `.content_color()` and `.enabled(false)` override defaults. `.view(cx, on_press)` builds a standalone item with hover and keyboard focus feedback.

## Motion and layout

On expansion, items stagger into view from nearest the trigger upward using `SlowEffects` with a one-item visibility threshold. Width uses `FastSpatial` and alpha uses `FastEffects`. Items compose on the first expansion, stay retained for collapse and collapse with the reverse stagger. Call `clear()` before removing the menu. `FloatingActionButtonMenu::new()` aligns items and the trigger to the logical end; `.horizontal_alignment()` accepts `FloatingActionButtonAlignment::Start`, `Center` or `End`.

Wrap the menu in a bounded `ScrollViewport` if the actions can exceed the available height. The menu does not scroll automatically.

## Toggle button

`ToggleFloatingActionButton::new("Expand")` starts at 56 dp with a 16 dp corner radius and a 24 dp icon, then collapses to a 56 dp checked close button with a 28 dp corner radius and 20 dp icon. `.medium()` uses an 80 dp, 20 dp-radius, 28 dp-icon initial container; `.large()` uses 96 dp, 28 dp radius and 36 dp icon. Customize with `container_size`, `container_corner_radius`, `icon_size`, `container_colors`, `icon_colors` and `content_alignment`.

The button interpolates size, corner radius, colors and icon size with `FastSpatial` and reserves the initial size so the control narrows toward its alignment edge. `view` passes the interpolated tint and icon size; `view_with_progress` also passes checked progress, with endpoints 0 for unchecked and 1 for checked, so the glyph can switch at a threshold. Spatial springs can carry the item width and toggle geometry past their targets. The icon and container colors stop at their endpoints. Call `clear()` when removing the toggle.

## Accessibility

Give the trigger a stable name such as **Quick actions**. Pass its checked state to `view` or `view_with_progress`; the returned button exposes that state automatically. Each menu item exposes its label as a button name; its icon is decorative.

Opening the menu from the keyboard keeps focus on the trigger. Press **Down** to enter the first available action. **Tab** moves through the actions from top to bottom, then to the trigger and out of the menu. **Shift+Tab** reverses that order. **Space** activates the focused button on release; moving focus before release cancels the press.

To disable a whole example, close the menu and make its subtree inert at the caller boundary so neither trigger nor items can receive input or focus. Mark the wrapper disabled for unavailable-state semantics, dim the trigger as needed, and use `.enabled(false)` on the items. The toggle has no disabled builder.
