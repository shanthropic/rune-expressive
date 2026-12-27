# Bottom sheets

Show details alongside the current screen or focus the user on a single task.

## In the layout

Use `BottomSheet` for details that leave the rest of the screen interactive. For example, let someone move a map while reading about a trail. The sheet draws in its parent without a scrim.

Retain a [`SheetState`](/api/rune_expressive/components/bottom_sheet/struct.SheetState.html) and a [`BottomSheetScope`](/api/rune_expressive/components/bottom_sheet/struct.BottomSheetScope.html) per sheet. `SheetState::default()` starts hidden. Initialize `state.inline` with `SheetState::new(SheetValue::PartiallyExpanded)` to show part of the sheet immediately. Place the sheet last in a bounded parent:

```rust
use rune_expressive::{BottomSheet, text};

let sheet = BottomSheet::new()
    .label("Trail guide")
    .view(cx, &state.inline, &state.inline_scope, |cx| {
        let name = text(cx, "Fox ridge · 4 km · 1 hour")
            .expect("theme").expect("layout");
        rune::col().w_full().h_fit().px(20.0).pb(20.0)
            .child(name)
            .child(directions)
    });
rune::col().w_full().h_full().child(map).child(sheet)
```

Poll both `state.inline` and `state.inline_scope` in the app poll hook. Include both rebuild flags so the handle and Back gesture stay responsive. Use `show()`, `expand()`, `partial_expand()` or `hide()` to move the sheet. After requesting a transition in an event handler, call `tx.request_poll()`.

## Modal sheet

Use [`ModalBottomSheet`](/api/rune_expressive/components/bottom_sheet/struct.ModalBottomSheet.html) when the background must stay inactive. Mount it at the window root so the scrim covers the whole screen. The **Details** trigger in the [bottom app bar](/components/app-bars/#bottom-actions) has a stable key so focus can return to it.

The modal opens automatically once the sheet has a nonzero height. While it waits for content, or if `confirm_value_change` rejects opening, the page stays interactive. You can call `show()` to retry a rejected opening.

Give the modal its own `details_scope` and use the [two enabled values](#enabled-values) below for `state.details` so **Done** is visible on opening.

```rust
use rune_expressive::{Button, ModalBottomSheet};

if state.details_open {
    let modal = ModalBottomSheet::new()
        .label("Trail details")
        .focus_return("open-details")
        .view(cx, &state.details, &state.details_scope, |cx| {
            let done = Button::filled("Done")
                .view(cx, |s| s.details.dismiss())
                .chain_on_press(|_: &mut State, tx: &mut rune::Tx| tx.request_poll());
            rune::col().w_full().h_fit().padding(20.0)
                .child(trail_details)
                .child(done)
        });
    screen = screen.child(modal);
}
```

## Enabled values

By default a sheet can settle at `Hidden`, `PartiallyExpanded` or `Expanded`. `show()` chooses the partial position when available. The visible portion there is half the height of the sheet or its parent, whichever is smaller.

For short content you can go straight from hidden to expanded. Include both the initial value and `Expanded` in the enabled values:

```rust
use rune_expressive::{SheetState, SheetValue};

let details = SheetState::with_enabled_values(
    SheetValue::Hidden,
    [SheetValue::Hidden, SheetValue::Expanded],
).expect("valid sheet values");
```

In the [playground](/playground/), choose **Open sheet**. Both trail choices appear at once. Select **Mill creek** and press **Done** to return to the updated trail guide.

Turn on **Start modal halfway** and open it again. Press Tab to move from the handle into the sheet. The sheet expands to reveal its controls. Press Escape once to collapse it and again to close it.

If `confirm_value_change` rejects expansion, Tab and Shift+Tab still reach visible controls and skip fully clipped ones. An inline sheet lets focus continue to the rest of the page. A partial modal without a handle starts with focus on the panel.

## Dismissal and polling

Use `dismiss()` for a user action such as **Done**. Keep the modal mounted while it closes. In the [app poll hook](/get-started/#src-main-rs), consume the dismissal once, clear the sheet state and rebuild without the modal:

```rust
poll: Some(|state, _, tx| {
    if !state.details_open { return false; }
    let mut changed = state.details.poll(tx).expect("sheet motion");
    changed |= state.details_scope.poll(tx).expect("sheet input");
    if state.details.take_dismissed() {
        state.details_open = false;
        state.details.clear();
        state.details_scope.clear();
        return true;
    }
    changed
}),
```

`hide()` moves the sheet offscreen without sending a dismissal event. A modal releases focus and its scrim when hiding completes. Both sheet types unmount their content, including any nested dialogs. Keep values you want to preserve in application state. Call `show()` to measure the content again and reopen the sheet. Call `clear()` on the state and scope when removing the sheet, including when navigating to another screen.

## Dragging and back

Activating the handle expands a partial sheet or dismisses an expanded one. With gestures enabled, use Up to expand or Down to collapse to the partial position. The handle exposes separate accessibility actions for these moves and for dismissal when available.

Back and Escape first collapse an expanded sheet if partial expansion is available. At its lowest enabled position, a persistent inline sheet leaves Back and Escape to the application. An outside click dismisses the modal directly.

During a drag or fling, `current_value()` reports the last settled position and `target_value()` reports the nearest anchor. `is_visible()` follows the last anchor accepted by `confirm_value_change`. Keep this callback quick and free of side effects because it can run on request, during movement and at completion. A veto at completion prevents the dismissal event.

A scrollable child can claim a vertical drag in Rune, so keep the handle and a keyboard-accessible close action reachable.
