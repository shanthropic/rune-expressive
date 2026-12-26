# Lists

Group related rows into a segmented list of details, choices or settings.

## Example

Store `pace: usize`, `rows: [ListItemState; 3]` and `radios: [RadioButtonState; 3]` in `State`. Initialize each array with `Default::default()`. Build the list inside the [theme](/foundations/#theme):

```rust
use rune::{Cx, El, col};
use rune_expressive::{
    ListItemDefaults, ListItemState, RadioButton, RadioButtonState, RippleError,
    SegmentedListItem, text,
};

fn walking_pace(state: &State, cx: &mut Cx<State>) -> Result<El, RippleError> {
    let labels = ["Leisurely", "Steady", "Brisk"];
    let mut list = col()
        .w_full()
        .h_fit()
        .gap(ListItemDefaults::SEGMENTED_GAP_DP)
        .role("radiogroup")
        .label("Walking pace")
        .focus_group()
        .focus_follows();
    for (i, label) in labels.into_iter().enumerate() {
        let shapes = ListItemDefaults::segmented_shapes(cx, i, labels.len(), None);
        let selected = state.pace == i;
        let radio = RadioButton::new(selected).view(cx, &state.radios[i])?;
        let row = SegmentedListItem::selectable(
            shapes,
            selected,
            move |cx: &mut Cx<State>| text(cx, label).expect("theme").expect("layout"),
        )
        .leading(move |_| radio)
        .label(label)
        .view_with_state(cx, &state.rows[i], move |s| s.pace = i)?;
        list = list.child(row);
    }
    Ok(list)
}
```

Recompute the zero-based index and count after filtering or sorting. The first row gets large top corners, the last gets large bottom corners, and a single row gets all four. Inner corners are extra small. The column supplies the 2 dp gap. A change to `ListItemShapes` immediately applies the new corners for the current interaction. Color and elevation continue animating.

## Content and layout

Add `.overline` above the main text or `.supporting` below it. Build each slot with the supplied context so `text` inherits its style and color. Keep `.leading` and `.trailing` in logical order. For RTL, provide `LayoutDirection::Rtl` alongside Rune's right-to-left layout so the ripple follows the corners.

One-, two- and three-line rows start at 56, 72 and 88 dp. A larger `MinimumInteractiveComponentSize` reserves extra space around the centered visual. Rune uses the supporting slot's measured height to refine the minimum during layout. If that estimate misses a custom slot's line count, set `.supporting_multiline(true)` or `.supporting_multiline(false)`.

To change the background, start from `ListItemDefaults::segmented_colors(cx)`, set `container` and pass the palette to `.colors(...)`.

## Actions and accessibility

Use `SegmentedListItem::new(shapes, slot).view(cx, &row_state)` for information. `clickable` gives the row button semantics, `selectable` a radio role and `toggleable` a checkbox role. Pass the selected or checked value on each build and update it on activation.

Use `.leading` or `.trailing` for decorative icons, checkmarks and passive indicators. The [radio button](/components/radio-buttons/) above and a [switch in a settings row](/components/switches/#settings-rows) each share the row's activation target. Use `.label(...)` to override the row's accessible name and `.enabled(false)` to disable it.

For a second action, use `.leading_action` or `.trailing_action`. The closure returns `Result<El, RippleError>`, so it can return an [icon button](/components/icon-buttons/) built with `view_with_interactions`. Give the button its own label, enabled state and retained interactions. Poll and clear those interactions alongside the row. With action slots the returned element groups sibling controls. Set the stable key on that group and use `.configure_primary(|row| row.description("Saturday at 9 am"))` for the main target.

In the [playground](/playground/), activate **Pine loop** to join, then Tab to **Save Pine loop** and press Space to save independently. A pointer hold on the main row invokes the same save action via `view_with_state_and_long_press`. Holding a key does not trigger it. For holds without a separate control, `.on_long_press_label(...)` registers a custom accessibility action where supported. Provide a keyboard alternative too.

## Retained state

Keep one `ListItemState` per logical item across builds and reorders. Passive rows retain measurements and scopes and apply colors immediately. Interactive rows also retain motion. Return the rebuild flag from the [app poll hook](/get-started/#src-main-rs):

```rust
poll: Some(|state, _, tx| {
    let mut rebuild = ListItemState::poll_all(&state.rows, tx).expect("list update");
    for radio in &state.radios {
        rebuild |= radio.poll(tx).expect("radio update");
    }
    rebuild
}),
```

Call `clear()` on the row and its indicator before removing them or reusing their state for another item.

## Large collections

Enable Rune's `virtual-list` feature and use `ListItemState::deferred` inside `virtual_rows` to get a themed context for each mounted row. Place the growth stack in a bounded [scroll viewport](/foundations/#scrolling). For example, given items with a stable string `id`, a `label` and a retained `row`:

```rust
col().growth(rune::GrowthSpec::default())
    .gap(ListItemDefaults::SEGMENTED_GAP_DP)
    .virtual_rows(
        state.items.len(),
        ListItemDefaults::ONE_LINE_MIN_HEIGHT_DP,
        |s: &State, i| s.items[i].id.as_str().into(),
        |s: &State, i| {
            s.items[i].row.deferred(move |s: &State, cx, row| {
                let shapes = ListItemDefaults::segmented_shapes(cx, i, s.items.len(), None);
                SegmentedListItem::new(shapes, |cx| {
                    text(cx, s.items[i].label.clone()).expect("theme").expect("layout")
                })
                .view(cx, row)
                .expect("valid list shape")
            })
        },
    )
```

Use stable IDs in event handlers. For interactive rows, track mounted IDs with `on_mount` and `on_unmount` on the deferred host, clear unmounted rows and poll only the mounted set. Rune can rebuild the root view when the window of retained rows changes. Short lists can use the ordinary column above.

## Drag and rendering

In the [playground](/playground/), drag a **Packing list** row onto another row to move it there. On touch, hold before moving. With a keyboard, focus a row and press **Alt + Up** or **Alt + Down**. A click or Space changes the checkmark. Escape cancels a drag.

For reordering, enable Rune's `app-drag` feature and attach `drag_payload` and `on_payload_drop_as` to the primary target. For a single target, this is the `El` returned by `view_with_state`. Give the row a stable `.key(...)`. Change the order on drop and keep each item's checked state and `ListItemState` with its key. For checkboxes, include the current position in `.description(...)` and announce successful moves in a polite live region.

In `on_payload_drag_start`, call `drag_start()` on the source row's `press_source()` and save the interaction ID. In `on_payload_drag_end`, pass that ID to `drag_stop` for `PayloadDragOutcome::Dropped` or `drag_cancel` for any other outcome. Call `tx.request_poll()` after each change. Rune moves a preview while the source row shows its dragged colors and elevation.

Use native rounded corners for every state. `segmented_shapes` preserves custom treatments, but cut corners, custom paths and oversized radii cannot clip live content and ripples. Rendering or polling an unsupported shape returns `RippleError::Shape`.

Rows with positive shadow elevation use `paint_order(1)` to draw above ordinary siblings. Rune rounds mixed clip radii to device-pixel steps. A translucent row with unequal corners may cast a shadow with a uniform radius.
