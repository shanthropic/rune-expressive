# Pull-to-refresh

Drag down at the start of a list and release to request fresh content. Keep the current items visible while the update runs.

In the [playground](/playground/), drag from near the top of the trail conditions panel to its lower edge, or activate **Refresh**. The update number changes when the request finishes.

## Example

Retain one [`PullToRefreshState`](/api/rune_expressive/components/pull_to_refresh/struct.PullToRefreshState.html) and one [scroll viewport](/foundations/#scrolling) per list. Initialize them with `PullToRefreshState::new()` and `ScrollViewport::new()`. Give the viewport a bounded height and pass it directly to the box.

```rust
use rune_expressive::components::pull_to_refresh::PullToRefreshBox;

let feed = state.viewport.view(cx, content)
    .key("trail-updates")
    .w_full().h(360.0)
    .role("region").label("Trail updates")
    .focusable(true).keyboard_focus_only();

PullToRefreshBox::new(state.refreshing)
    .enabled(state.online)
    .label("Refresh trail updates")
    .view(cx, &state.pull, feed, |s, tx| {
        s.refreshing = true;
        s.fetch_updates(tx);
    })?
```

Here `fetch_updates` starts the application's background request. Set `refreshing` before the next build to hold the indicator in place. Leaving it false retracts the indicator. Clear the flag on success or failure and rebuild with the result.

## Motion and progress

Return the change flag from the [app poll hook](/get-started/#src-main-rs). The [contained loading indicator](/components/loading-indicators/) can redraw while `poll` returns `false`. Call `state.pull.clear()` when removing the box.

```rust
poll: Some(|state, _, tx| {
    state.pull.poll(tx).expect("refresh motion")
}),
```

The indicator travels half the distance pulled past the top until it reaches the threshold, then resists further travel. With the default 80 dp threshold, pull **more than 160 dp** and release. Pull back before release to disarm. The shape keeps rotating past the threshold and crossfades into a repeating morph while refreshing. Reduced motion keeps direct feedback and skips the automatic motion.

`.threshold(dp)` changes the trigger. `.max_distance(dp)` sets where the indicator's bottom edge rests while refreshing, independently of the trigger. Both default to 80 dp. The 48 dp circle uses `primaryContainer` with an `onPrimaryContainer` shape and zero elevation.

## Scrolling

`view` enables mouse dragging and touch pulls even on short lists. Rune handles row taps, scrolling and momentum. Keep vertical overscroll enabled. The box estimates travel from the touch and mouse stretch curve and subtracts any observed stretch left from a previous rebound.

Rune can combine the last movement and the start of a fling in one direct scroll report. The box checks a threshold crossing against mouse movement inside the box, a second direct movement past the threshold, or a full frame held there. `is_armed()` indicates when release will request a refresh. A quick pull may reach full progress and rebound before confirmation.

The box infers release when the viewport rebounds or starts coasting. It cancels a pull when it observes the window lose focus. Hosts that never report focus cannot signal this transition. Other cancellations can look like releases. Merged reports can hide a reversal or a new gesture, and trackpad travel can differ.

`view` takes the viewport's stateful scroll observer. To share it with an [app bar](/components/app-bars/#scrolling), use `view_with_nested_scroll` and forward every report to both controllers' `on_viewport` methods, including rebounds. This path relies on scroll reports and the poll hook alone.

For exact gesture handling, use `view_with_nested_scroll` with a host that owns input. Offer upward travel to `on_pre_scroll`, scroll the list, then send the remaining direct travel to `on_post_scroll`. On release, subtract the velocity returned by `on_pre_fling`; call `cancel` instead if the gesture is interrupted.

## Accessibility

Provide a visible **Refresh** [button](/components/buttons/) that calls the same task for keyboard users. Disable it while offline or refreshing. The viewport also exposes a custom refresh action when requests are available. The indicator leaves the accessibility tree at rest, reports pull progress up to 100%, and switches to indeterminate progress while the request runs. Announce the result separately.
