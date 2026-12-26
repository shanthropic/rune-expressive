# Radio buttons

Let people choose one option from a set.

## Example

Keep one selected index and a separate `RadioButtonState` for each option. Store `units: usize` and `radios: [RadioButtonState; 2]` in `State`. Start with `units: 0` and `radios: Default::default()`.

```rust
use rune::{Cx, El, col, row};
use rune_expressive::{RadioButton, RadioButtonState, RippleError, text};

fn distance_units(state: &State, cx: &mut Cx<State>) -> Result<El, RippleError> {
    let mut group = col()
        .role("radiogroup")
        .label("Distance units")
        .focus_group()
        .focus_follows();
    for (i, label) in ["Kilometers", "Miles"].into_iter().enumerate() {
        let radio = RadioButton::new(state.units == i)
            .label(label)
            .view_with_state(cx, &state.radios[i], move |s| s.units = i)?;
        let caption = text(cx, label).expect("theme").expect("layout");
        let option = row().items_center().child(radio).child(caption.a11y_hidden());
        group = group.child(option);
    }
    Ok(group)
}
```

Tab enters the group at the selected option. Arrow keys move focus and select the next option. Assigning the index keeps the current choice selected if someone activates it again. Try this in **Map style** in the [playground](/playground/).

## Selectable rows

To make the label clickable too, let a [selectable list row](/components/lists/#example) handle selection. Put `RadioButton::new(selected).view(cx, &radio_state)?` in its leading slot. The passive indicator leaves the row as the only focus and activation target. Pass the same selection and enabled state to both.

## Retained state

Poll every option in the [app poll hook](/get-started/#src-main-rs), including passive indicators. Both the previous and new choices can animate in the same frame.

```rust
poll: Some(|state, _, tx| {
    let mut rebuild = false;
    for radio in &state.radios {
        rebuild |= radio.poll(tx).expect("radio update");
    }
    rebuild
}),
```

Inside `MaterialExpressiveTheme`, `FastSpatial` grows the dot slightly past its final size before it settles. The ring and dot change color together with `DefaultEffects`. Keep the same state through selection changes, resets and `.enabled(false)`: the disabled color applies immediately while the dot finishes moving. Reduced motion lands both values immediately. Call `clear()` when removing an option.
