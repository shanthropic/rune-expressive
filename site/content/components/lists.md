# Lists

Group related rows into a segmented list of details, choices or settings.

## Example

Store `pace: usize` and `rows: [ListItemState; 3]` in `State`. Initialize `rows` with `std::array::from_fn(|_| ListItemState::new())`. Build the list inside the [theme](/foundations/#theme):

```rust
use rune::{Cx, El, col};
use rune_expressive::{
    ListItemDefaults, ListItemState, RippleError, SegmentedListItem, text,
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
        let row = SegmentedListItem::selectable(
            shapes,
            state.pace == i,
            move |cx: &mut Cx<State>| text(cx, label).expect("theme").expect("layout"),
        )
        .label(label)
        .view_with_state(cx, &state.rows[i], move |s| s.pace = i)?;
        list = list.child(row);
    }
    Ok(list)
}
```

Recompute the zero-based index and count after filtering or sorting. The first row gets large top corners, the last gets large bottom corners, and a single row gets all four. Inner corners are extra small. The column supplies the 2 dp gap.

## Content and layout

Add `.overline` above the main text or `.supporting` below it. Build each slot with the supplied context so `text` inherits its style and color. Keep `.leading` and `.trailing` in logical order. For RTL, provide `LayoutDirection::Rtl` alongside Rune's right-to-left layout so the ripple follows the corners.

One-, two- and three-line rows start at 56, 72 and 88 dp. Rune uses the supporting slot's measured height to refine the minimum during the same layout commit. If that estimate misses a custom slot's line count, set `.supporting_multiline(true)` or `.supporting_multiline(false)`.

To change the background, start from `ListItemDefaults::segmented_colors(cx)`, set `container` and pass the palette to `.colors(...)`.

## Actions and accessibility

Use `SegmentedListItem::new(shapes, slot).view(cx, &row_state)` for information or for a row with independently actionable children. Interactive rows expose a single target and keep the slots inert. `clickable` gives the row button semantics, `selectable` a radio role and `toggleable` a checkbox role. Pass the selected or checked value on each build and update it on activation.

Use `.label(...)` to override the accessible name from the slot text and `.enabled(false)` for an unavailable action.

Pair `.on_long_press_label("Save Pine loop")` with `view_with_state_and_long_press(cx, &row_state, activate, long_press)` for a pointer hold. Offer another way to reach that action: holding a key won't trigger it, and platform accessibility adapters vary in support for custom actions.

## Retained state

Keep one `ListItemState` per logical item across builds and reorders. Passive rows retain measurements and scopes and apply colors immediately. Interactive rows also retain motion. Return the rebuild flag from the [app poll hook](/get-started/#src-main-rs):

```rust
poll: Some(|state, _, tx| {
    ListItemState::poll_all(&state.rows, tx).expect("list update")
}),
```

Call `clear()` before removing a row or reusing its state for another item.

## Drag and rendering

In the [playground](/playground/), drag a **Packing list** row onto another row to move it there. On touch, hold before moving. With a keyboard, focus a row and press **Alt + Up** or **Alt + Down**. A click or Space changes the checkmark. Escape cancels a drag.

For reordering, enable Rune's `app-drag` feature and attach `drag_payload` and `on_payload_drop_as` to the `El` returned by `view_with_state`. Give it a stable `.key(...)`. Change the order on drop and keep each item's checked state and `ListItemState` with its key.

In `on_payload_drag_start`, call `drag_start()` on the source row's `press_source()` and save the interaction ID. In `on_payload_drag_end`, pass that ID to `drag_stop` for `PayloadDragOutcome::Dropped` or `drag_cancel` for any other outcome. Call `tx.request_poll()` after each change. Rune moves a preview while the source row shows its dragged colors and elevation.

Rows with positive shadow elevation use `paint_order(1)` to draw above ordinary siblings. Rune rounds mixed clip radii to device-pixel steps. A translucent row with unequal corners may cast a shadow with a uniform radius.
