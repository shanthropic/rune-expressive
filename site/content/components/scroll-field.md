# Scroll field

Choose a number, unit or time by scrolling a value into the center of a wrapping wheel.

## Example

Keep `minutes: ScrollFieldState` in app state. Initialize it once with `remember_scroll_field_state(60, 15)` for the values 00 through 59, starting at 15. Build the field inside the theme:

```rust
use rune_expressive::components::scroll_field::ScrollField;

let minutes = ScrollField::new("Minutes, 0 to 59")
    .field_accessibility_description(|i| match i {
        1 => "1 minute".to_owned(),
        _ => format!("{i} minutes"),
    })
    .view(cx, &state.minutes)?;
```

Return the rebuild flag from the [app poll hook](/get-started/#src-main-rs). When several fields share a view, poll every field and combine their flags with `|`.

```rust
poll: Some(|state, _, tx| {
    state.minutes.poll(tx).expect("minute wheel")
}),
```

Drag vertically, use a wheel or trackpad, or tap a neighboring value. Pressing a moving wheel stops it under your finger. With keyboard focus, Down advances one option and Up goes back. Moving down from 59 selects 00. Use `.enabled(false)` to disable input.

Try **Scroll field** in the [playground](/playground/). The distance starts at 15 km. The wheel maps indices 0 through 49 to distances 1 through 50 km.

## Reading and updating the value

`selected_option()` gives the zero-based index nearest the center. Read it after polling to update another view. `target_option()` gives the destination, so repeated key presses can advance while the wheel is still moving. Check `is_scroll_in_progress()` when you only want to commit a settled value.

Each field supports 1 to 100,000 options. The wheel repeats them across 100,000 virtual pages and stops at either end. Longer lists wrap fewer times. With 100,000 options, each appears once and the wheel cannot wrap.

Call `state.minutes.scroll_to_option(30)` to center 30 immediately, or `state.minutes.animate_scroll_to_option(30, tx)` from a handler to move there smoothly. Both clamp the index to the available options. When another input changes the value, `sync_selection(index)` leaves an ongoing scroll alone if the centered index already matches. Keep separate states for hours and minutes.

## Labels and accessibility

The field exposes one adjustable control. Its numeric range represents repeated pages, so include the actual bounds in the name. Assistive technology announces the destination using `field_accessibility_description`. The default displays at least two digits and announces the unpadded index.

Use `format` for localized digits, offsets or units. It preserves selection motion and supplies the spoken value unless you override it. For a field initialized with `ScrollFieldState::new(2, 0)`:

```rust
let units = ScrollField::new("Distance unit")
    .size(124.0, 120.0)
    .format(|i| ["km", "mi"][i].to_owned())
    .field_accessibility_description(|i| ["kilometers", "miles"][i].to_owned())
    .view(cx, &state.units)?;
```

For custom artwork, `field` receives the index, selection and enabled flags. `field_with_selection` also passes the animated fraction. Keep this content decorative and describe it on the field. The default viewport is 100 × 120 dp, with centers 52 dp apart. A taller viewport reveals more options. Tall content can overlap neighboring slots.

## Motion

By default, a fling advances at most one item beyond the drag. For a longer list, raise the cap and tune the final snap independently of the selection animation:

```rust
use rune_expressive::components::scroll_field::ScrollFieldDefaults;
use rune_expressive::motion::SpringSpec;

let fling = ScrollFieldDefaults::fling_behavior(10)
    .snap_animation_spec(SpringSpec {
        stiffness: 200.0,
        damping_ratio: 1.0,
    });
let minutes = ScrollField::new("Minutes, 0 to 59")
    .fling_behavior(fling)
    .selection_animation_spec(ScrollFieldDefaults::OVERSHOOT_SELECTION_ANIMATION_SPEC)
    .view(cx, &state.minutes)?;
```

The cap must be at least one. Multi-item flings use spline deceleration before snapping. Use `decay_animation_spec` on the fling behavior to supply a `rune::Decay`. Rune handles gesture recognition and keeps the remaining fling velocity within the field. Reduced motion settles the wheel and selection immediately after release.
