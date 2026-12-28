# Time pickers

Let someone choose a time on a dial, type it or scroll through hours and minutes. Keep one [`TimePickerState`](/api/rune_expressive/components/time_picker/struct.TimePickerState.html) as they switch modes.

In the [playground](/playground/), find **Time picker**. Scroll to a departure time, choose **Type time** to edit the minutes, then choose **Use dial** to see the same time on the clock. **Scroll time** returns to the wheels.

## Shared time

Initialize `state.time` with `TimePickerState::new(14, 30, false)` for 2:30 PM. The third argument selects 24-hour display when true. Storage always uses hours `0..=23` and minutes `0..=59`. Supply the user's preferred format; the built-in labels use English and the fields accept ASCII digits.

Pass each view the retained state and a function that returns the same field for events. Mount one view at a time. Poll the state while the picker is visible and return the rebuild flag alongside any other changes:

```rust
poll: Some(|s, _, tx| s.time.poll(tx).expect("time picker motion")),
```

Use `set_time(hour, minute)` for an external update. It preserves editor focus and leaves a moving wheel alone when its selected value already matches. Out-of-range values return `false`. `set_24_hour(true)` keeps the time and hides the AM/PM buttons. Call `clear()` when removing the picker to stop interactions while keeping the time.

Use `set_selection(TimePickerSelectionMode::Minute)` to focus the minute editor or move the dial to minutes. Choose `Hour` to return to hours.

## Dial

[`TimePicker`](/api/rune_expressive/components/time_picker/struct.TimePicker.html) places the clock below the numbers in portrait and beside them in landscape. Override the layout for a narrow pane:

```rust
use rune_expressive::components::time_picker::{TimePicker, TimePickerLayoutType};

let clock = TimePicker::new()
    .layout_type(TimePickerLayoutType::Vertical)
    .view(cx, &state.time, |s| &mut s.time)?;
```

Select the hour or minute to enter the dial. Tap a minute mark for five-minute steps or drag for individual minutes. The time updates while dragging. Cancelling the drag restores the previous time and draft. In 24-hour mode the outer ring holds 0–11 and the inner ring holds 12–23.

With the dial focused, arrow keys preview a mark and Enter or Space selects it. **Shift+Tab** returns to the active selector. **Tab** moves from the hour dial to the minute selector, then from the minute dial to the selected period or the next control in 24-hour mode. Assistive technology can adjust the dial as a single range control.

## Keyboard and scroll

[`TimeInput`](/api/rune_expressive/components/time_picker/struct.TimeInput.html) moves focus to minutes after a valid two-digit hour or a single digit from 2 to 9 in 12-hour mode. Enter also advances from a valid hour. Use `.auto_advance(false)` on the input or dial to let the user decide when to move on.

An invalid entry stays visible with an error. `hour()` and `minute()` keep the last valid values. Use `is_input_valid()` to enable confirmation and `is_hour_input_valid()` or `is_minute_input_valid()` to check each part. Switching to the dial or wheels restores invalid entries to the last valid values on the next poll.

[`TimeScroll`](/api/rune_expressive/components/time_picker/struct.TimeScroll.html) uses two [scroll fields](/components/scroll-field/). They wrap independently, so scrolling from 59 to 00 leaves the hour unchanged. In 12-hour mode, AM and PM share one Tab stop. Use the arrow keys to change the period. The mode button has its own Tab stop.

## Uncontained picker

Keep `state.mode` in application state, initially `TimePickerDisplayMode::Scroll`. Passing a toggle to either view reserves a side column and increases the field height from 120 to 136 dp.

```rust
use rune_expressive::components::time_picker::{
    TimeInput, TimePickerDialogDefaults, TimePickerDisplayMode, TimeScroll,
};

let toggle = TimePickerDialogDefaults::scroll_display_mode_toggle(
    cx, state.mode, |s, next| s.mode = next,
)?;
let picker = if state.mode == TimePickerDisplayMode::Input {
    TimeInput::new().toggle(toggle).view(cx, &state.time, |s| &mut s.time)?
} else {
    TimeScroll::new().toggle(toggle).view(cx, &state.time, |s| &mut s.time)?
};
```

## Switchable dialog

Mount [`VibrantTimePickerDialog`](/api/rune_expressive/components/time_picker/struct.VibrantTimePickerDialog.html) last at the window root. Give the opening control a stable key for focus return. With a horizontal dial, the dialog fills the window height and centers the picker and actions together. When space is tight, the picker scrolls above the actions.

Here `state.mode` starts at `TimePickerDisplayMode::Picker`. At 300 dp of window height or less the example uses keyboard input alone.

```rust
use rune_expressive::components::button::Button;
use rune_expressive::components::time_picker::{
    TimePickerDialogDefaults as Defaults, TimePickerDisplayMode, VibrantTimePickerDialog,
};

if state.open {
    let close = |s: &mut State| {
        s.time.clear();
        s.open = false;
    };
    let cancel = Button::text("Cancel").view(cx, close);
    let save = Button::text("Save").enabled(state.time.is_input_valid())
        .view(cx, move |s| {
            s.saved = (s.time.hour(), s.time.minute());
            close(s);
        });
    let mut dialog = VibrantTimePickerDialog::new(save)
        .dismiss_button(cancel)
        .focus_return("edit-time");
    let mode = if cx.window_size().1 > Defaults::MIN_HEIGHT_FOR_TIME_PICKER_DP {
        let toggle = Defaults::display_mode_toggle(cx, state.mode, |s, next| s.mode = next)?;
        dialog = dialog.mode_toggle_button(toggle);
        state.mode
    } else {
        TimePickerDisplayMode::Input
    };
    screen = screen.child(dialog.view(cx, &state.time, close, |cx| {
        mode.view(cx, &state.time, |s| &mut s.time)
    })?);
}
```

Escape, Back and outside clicks invoke the dismissal callback. The buttons run their own handlers. To discard cancelled edits, call `s.time.set_time(s.saved.0, s.saved.1)` each time you open the dialog. For a wheel and keyboard dialog, start in `Scroll` and use `scroll_display_mode_toggle` in the action row.
