# Chips

Use filter chips to narrow a set of results and input chips to represent values someone has entered or chosen.

## Filter chips

Keep the selected value in your model and one `ChipState` per filter. This example uses an app-supplied `CHECK` icon. Omit the leading slot when the filter is off so the check can expand and fade in on selection.

```rust
use rune::{Cx, El};
use rune_expressive::components::chip::{ChipState, FilterChip};
use rune_expressive::interaction::RippleError;

#[derive(Default)]
struct Filters {
    nearby: bool,
    nearby_chip: ChipState,
}

fn nearby_filter(s: &Filters, cx: &Cx<Filters>) -> Result<El, RippleError> {
    let mut chip = FilterChip::new("Nearby", s.nearby);
    if s.nearby {
        chip = chip.leading_icon(&CHECK);
    }
    chip.view_with_state(cx, &s.nearby_chip, |s| s.nearby = !s.nearby)
}
```

`ElevatedFilterChip::new("Nearby", s.nearby)` gives the filter a raised surface without an outline. Both filters use the theme's secondary container color when selected. Your click handler decides which other filters can stay selected.

In **Chips** in the [playground](/playground/), toggle **Nearby** and **Open** independently. Watch the checks appear, then select **Camping** to see an input chip that keeps its leading icon.

## Input chips

An input chip can stand for a person, place or tag. Its avatar takes priority over the leading icon. The avatar builder receives the label color and a 24 dp side length. Here `PERSON` is your own icon.

```rust
use rune_expressive::components::chip::InputChip;

let guest = InputChip::new("Mira", state.invited)
    .avatar(|color, size| rune::icon(&PERSON, size).color(color))
    .view_with_state(cx, &state.guest_chip, |s| s.invited = !s.invited)?;
```

Use `.leading_icon()` and `.trailing_icon()` for 18 dp icons or `.leading_content()` and `.trailing_content()` to draw your own artwork with the supplied tint and size. For a custom label, `view_with_label_builder` provides the label color and `LabelLarge` text style.

## Interaction and motion

Each chip exposes one checkbox. Tab focuses it. Enter activates it on key-down and Space activates it on key-up. Moving the pointer outside the target cancels the press, even if you move back inside before releasing.

The entire chip shares one action, including its trailing icon. Use `.semantic_label()` if the artwork adds meaning to the label. `.enabled(false)` preserves the selection and removes the chip from keyboard navigation. The visual is at least 32 dp tall inside a target of at least 48 × 48 dp.

Return the rebuild flag from the [app poll hook](/get-started/#src-main-rs):

```rust
poll: Some(|s, _, tx| s.nearby_chip.poll(tx).expect("chip update")),
```

For a row, use `ChipState::poll_all(&s.chips, tx)` with a slice of retained states. Keep each state with its item when reordering. Call `clear()` when removing a chip and give a replacement item its own state.

The default `ChipShapes` use medium corners at rest, small corners while pressed and full rounding when selected. `FastSpatial` animates the corners and slot widths. `DefaultEffects` fades artwork in and out. Reduced motion applies the final values immediately.
