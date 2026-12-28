# Capacity indicators

Show how much of a fixed limit is in use, how much remains and which categories account for it.

## Enable the extension

Update the Rune Expressive dependency in the [starter manifest](/get-started/#cargo-toml):

```toml
rune-expressive = { git = "https://github.com/shanthropic/rune-expressive", features = ["extended"] }
```

## Example

Retain `usage: CapacityIndicatorState` initialized with `CapacityIndicatorState::new()`. Supply the limit and ordered category counts in the same unit:

```rust
use rune_expressive::extended::{
    CapacityIndicator, CapacityIndicatorLayout, CapacityIndicatorState, CapacitySegment,
};

let segments = [
    CapacitySegment::new("history", "History", 64_000),
    CapacitySegment::new("sources", "Sources", 24_000),
    CapacitySegment::new("instructions", "Instructions", 8_000),
];

let usage = CapacityIndicator::new(128_000, &segments)
    .title("Writing context")
    .unit("tokens")
    .view_with_state(cx, &state.usage)?;
```

The three categories use **96,000 of 128,000 tokens**. The remaining 32,000 appear at the end in `outline_variant`. Unused space has no chip or action.

## Choose a layout

`CapacityIndicatorLayout::Linear` is the default. The 40 dp bar shows each category in proportion to the limit. The preferred gap is 2 dp and narrows around small segments. Use `gap` to adjust it. Colors cycle through `primary`, `secondary` and `tertiary` in order. `CapacitySegment::color` overrides one segment and its swatch.

Try **Grid** in the [playground](/playground/). To switch the same indicator to a grid in your app, keep the same state and keys:

```rust
let usage = CapacityIndicator::new(128_000, &segments)
    .layout(CapacityIndicatorLayout::Grid)
    .title("Writing context")
    .unit("tokens")
    .view_with_state(cx, &state.usage)?;
```

The grid fills 16 columns of eight cells each, from top to bottom and from the logical start. Here each cell represents 1,000 tokens and 96 cells are occupied. For other limits, the indicator rounds each cumulative boundary to the nearest cell. A small category can occupy zero cells and still have an exact count in its chip. For independent measurements at each row and column, use an [intensity grid](/extended/intensity-grids/).

## Validate counts

Use a positive `u64` capacity and a unique, stable key per category. `view_with_state` returns `CapacityIndicatorError` if the sum overflows or exceeds capacity. Empty data leaves the whole limit available. Zero-count categories keep their chips, and a full budget has no remainder.

## Inspect a category

Hover over a segment or use **Tab** to focus its [filter chip](/components/chips/). The readout previews the category and its count. Hover leaves keyboard focus where it is.

Tap a segment or activate its chip to pin that category across layout changes. Tapping a segment focuses its chip. Only the pinned chip is checked. Repeat the action to unpin it, or press **Escape** while any chip in this legend has focus to clear inspection. Use `enabled(false)` to disable inspection.

The read-only meter reports committed usage even while you preview a category. Rune’s web accessibility layer exposes this range as a progress bar. `format_value`, `format_usage` and `format_segment` control visible counts and phrases. If you localize `format_accessible_usage` or `format_accessible_segment`, include the exact integer counts. The indicator adds `unit` after each phrase.

## Update usage

Pass a [button](/components/buttons/) to `header_action` for an operation such as **Summarize**. After it succeeds, replace History’s count with 16,000. Usage falls to **48,000 tokens** and the grid shows 48 occupied cells. To offer **Undo**, retain the previous counts in your app and restore them on activation.

Retain one state per indicator and window. Call `state.usage.poll(tx)?` from the app’s poll hook and rebuild on `true`. Call `state.usage.clear()` on removal. The indicator manages its chips; your app enables, polls and clears its header button separately.
