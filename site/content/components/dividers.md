# Dividers

Separate sections in a column or groups of controls in a row.

## Example

Place a horizontal divider between a title and a row of actions. It fills the available width.

```rust
use rune_expressive::HorizontalDivider;

rune::col()
    .w_full()
    .h_fit()
    .gap(12.0)
    .child(title)
    .child(HorizontalDivider::new().view(cx))
    .child(actions)
```

## Vertical dividers

Give the parent row a height. [`VerticalDivider`](/api/rune_expressive/components/divider/struct.VerticalDivider.html) fills that height, and the row's gap adds space on both sides.

```rust
use rune_expressive::VerticalDivider;

let actions = rune::row()
    .h(48.0)
    .items_center()
    .gap(12.0)
    .child(play)
    .child(VerticalDivider::new().view(cx))
    .child(shuffle);
```

## Thickness and color

Both orientations default to 1 dp and `outline_variant` from the active [theme](/foundations/#theme). For a stronger line, set the thickness and color together:

```rust
HorizontalDivider::new()
    .thickness(2.0)
    .color(ThemeValues::current(cx).color_scheme.outline)
    .view(cx)
```

Use `.thickness(0.0)` for a one-device-pixel hairline. Its layout thickness is zero, so leave room around the line and avoid clipping its box.

Dividers need no retained state or polling. In a [segmented list](/components/lists/), keep `ListItemDefaults::SEGMENTED_GAP_DP` between rows and use dividers between sections.
