# Floating toolbars

Keep a small set of editing or navigation actions close to the content.

## Expandable actions

Choose a horizontal strip near the bottom edge or a vertical strip beside the work area.

Retain one [`FloatingToolbarState`](/api/rune_expressive/components/floating_toolbar/struct.FloatingToolbarState.html) per toolbar. Keep `expanded` in your app state. The center stays visible while `leading_content` and `trailing_content` slide into view. Build each group inside its closure to inherit the toolbar's content color.

```rust
use rune_expressive::components::floating_toolbar::HorizontalFloatingToolbar;

HorizontalFloatingToolbar::new(state.expanded)
    .max_extent(panel_width - 32.0)
    .leading_content(|cx| [undo(cx, state)])
    .trailing_content(|cx| [redo(cx, state)])
    .view(cx, &state.toolbar, |cx| [edit(cx, state)])?
```

Here `undo`, `edit` and `redo` build your [icon buttons](/components/icon-buttons/). Return the rebuild flag from `state.toolbar.poll(tx)` in the [app poll hook](/get-started/#src-main-rs). Poll your own button interactions separately. Call `clear()` on removal.

The rounded container has a 64 dp minimum height, or minimum width for [`VerticalFloatingToolbar`](/api/rune_expressive/components/floating_toolbar/struct.VerticalFloatingToolbar.html). Place it 16 dp from the screen edge, clear of safe areas. In a smaller panel, pass the available width or height to `max_extent`. The toolbar uses 8 dp of padding on each side.

## Companion button

With a floating action button, the whole strip collapses and the button grows from 56 to 80 dp. Its outer edge stays in place. A spring can briefly carry the size past either endpoint. The toolbar owns this button's interactions. Call `state.toolbar.clear()` before replacing the button so a pending press cannot activate the new action. The example uses your `tools` icon builder and a retained `actions: AppBarMenuState` for overflow.

```rust
use rune_expressive::components::app_bar::AppBarRow;
use rune_expressive::components::floating_toolbar::{
    FloatingToolbarColors, VerticalFloatingToolbar,
};

let expanded = state.toolbar.effective_expanded(state.expanded, cx.system_screen_reader());
let label = if expanded { "Collapse tools" } else { "Expand tools" };
VerticalFloatingToolbar::new(state.expanded)
    .colors(FloatingToolbarColors::vibrant(scheme))
    .floating_action_button(label, tools, move |s: &mut State| {
        s.toolbar.set_expanded_override(Some(!expanded));
    })
    .view(cx, &state.toolbar, |cx| {
        let actions = AppBarRow::new()
            .clickable_item("Draw", pencil, |s: &mut State| s.draw())
            .clickable_item("Erase", eraser, |s| s.erase());
        [actions.view_vertical(cx, &state.actions).expect("valid actions")]
    })?
```

The button defaults to the bottom vertically and the logical end horizontally. To move it, pass `FloatingToolbarVerticalFabPosition::Top` or `FloatingToolbarHorizontalFabPosition::Start` to `floating_action_button_position` on the matching toolbar. Use side groups only on toolbars without a companion button.

## Overflow

Follow the [adaptive actions setup](/components/app-bars/#adaptive-actions) to mount the menu at the window root and poll `state.actions`. Use `view` for a horizontal strip or `view_vertical` for a vertical strip. Both open a vertical menu. If you supply ordinary controls instead, a strip that exceeds its available space scrolls along its own axis. Reserve enough room for at least one target, the padding and any companion button.

In the [playground](/playground/), open **More options** in **Floating toolbar** to find the remaining trip actions. Narrow the window to move more actions into the menu. **Collapse tools** leaves the companion button visible.

## Scrolling

To collapse on upward content travel and expand on the way back, attach the toolbar state to the page's scroll viewport. Each direction defaults to 40 dp. For a reversed list set `reverse_layout` in `FloatingToolbarScrollThresholds`.

```rust
let feed = state.toolbar.bind_expansion(
    feed,
    state.expanded,
    Default::default(),
    |s: &mut State, expanded| s.expanded = expanded,
);
```

To slide the entire toolbar offscreen, use `FloatingToolbarScrollBehavior::exit_always(FloatingToolbarExitDirection::Bottom)` with `.scroll_behavior(...)` and wrap the feed with `state.toolbar.bind_viewport(feed)`. Choose `Top`, `Start` or `End` for other edges. Set `.edge_distance(dp)` on the behavior if the resting inset differs from 16 dp. You can drag the visible strip or its companion button toward the chosen edge. The space left by the collapsed strip remains available to the page underneath. Rune reports consumed viewport movement and the toolbar settles after a short pause.

## Accessibility

Give each control an accessible name. Use arrow keys to move within the toolbar and Space or Enter to activate the focused control. During partial exit, visible actions and overflow still accept pointer input. Without a companion button, direct controls skip keyboard focus until the strip returns. For controls inside custom wrappers, apply `.focusable(false)` to the nested controls during exit.

Screen reader activity keeps the toolbar in place and expands it by default. On hosts that cannot detect touch exploration, set `.touch_exploration(true)` during that mode and pass `true` as the second argument to `effective_expanded`. Localize the two actions with `.accessibility_labels(expand, collapse)`.

The accessibility **Collapse** action keeps the toolbar collapsed. **Expand** resumes following the app and touch exploration if either already requests expansion. Otherwise it explicitly expands the toolbar. The companion button above always sets an explicit choice. Use `effective_expanded` to keep labels and icons in sync. Call `state.toolbar.set_expanded_override(None)` to restore automatic behavior.
