// Copyright 2023 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

use rune::{
    Align, Cx, El, EnterKeyHint, InputCause, InputMode, LineHeightMode, LiveRegion, Spring,
    TextEdit, Transition, Tx, col, el, text, text_input,
};

use super::{
    Access, Fields, Hour, Minute, TimeInput, TimeInputDefaults, TimePickerDefaults,
    TimePickerSelectionMode, TimePickerState,
};
use crate::interaction::RippleError;
use crate::theme::ThemeValues;

pub(super) struct Editor {
    edit: TextEdit,
    // The last accepted digits include leading zeroes and may be empty. Rune
    // delivers edits after mutation, so retain this for whole-edit rejection.
    digits: String,
    selected: bool,
    pub(super) value: u8,
}

impl Editor {
    pub(super) fn new(display: u8, value: u8) -> Self {
        let digits = format!("{display:02}");
        let mut edit = TextEdit::new(&digits);
        edit.set_caret(0);
        Self {
            edit,
            digits,
            selected: false,
            value,
        }
    }

    pub(super) fn replace(&mut self, display: u8, value: u8) {
        self.value = value;
        let digits = format!("{display:02}");
        if self.digits != digits {
            self.edit.replace_text(&digits);
            self.digits = digits;
            self.selected = false;
        }
    }

    fn read(&mut self, tx: &mut Tx) -> Option<u8> {
        let edit = &mut self.edit;
        let valid = edit.text.bytes().all(|b| b.is_ascii_digit());
        // Inserting a digit before, within or after a full field starts a new
        // number. Do not silently truncate a multi-digit paste.
        if valid
            && !self.selected
            && self.digits.len() == 2
            && edit.text.len() == 3
            && (1..=3).contains(&edit.focus)
        {
            let digit = edit.text[edit.focus - 1..edit.focus].to_owned();
            edit.amend_text(digit);
            edit.set_caret(1);
        } else if !valid || edit.text.len() > 2 {
            edit.amend_text(&self.digits);
            tx.announce("Enter at most two digits", LiveRegion::Polite);
            return None;
        }
        self.digits.clone_from(&edit.text);
        self.selected = edit.anchor != edit.focus;
        Some(self.digits.parse().unwrap_or(0))
    }
}

impl TimePickerState {
    /// Replace the hour draft in the storage units of [`Self::hour_input`].
    /// A value outside the current period (or above 23) leaves the last valid
    /// hour unchanged. Returns whether the draft is valid.
    pub fn set_hour_input(&mut self, value: u8) -> bool {
        let pm = !self.is_24_hour() && self.is_pm();
        if value < 24 && (self.is_24_hour() || (value >= 12) == pm) {
            return self.set_hour(value);
        }
        let digits = if pm && value >= 12 { value - 12 } else { value };
        if digits <= 99 {
            self.editors[0].replace(digits, value);
        }
        false
    }

    /// Replace the minute draft, keeping the last valid minute on a range
    /// error. Values over 99 are rejected without changing the draft.
    pub fn set_minute_input(&mut self, digits: u8) -> bool {
        if digits > 99 {
            return false;
        }
        if digits >= 60 {
            self.editors[1].replace(digits, digits);
            false
        } else {
            self.set_minute(digits)
        }
    }

    fn stored_hour(&self, number: u8) -> u8 {
        if self.is_24_hour() {
            number
        } else {
            (if number == 12 { 0 } else { number }) + if self.is_pm() { 12 } else { 0 }
        }
    }

    fn focus_minutes(&mut self, tx: &mut Tx) {
        self.set_selection(Minute);
        tx.focus(self.key("minute-input"), false);
    }

    fn edited(&mut self, unit: TimePickerSelectionMode, advance: bool, tx: &mut Tx) {
        let Some(number) = self.editors[unit as usize].read(tx) else {
            return;
        };
        let value = if unit == Hour {
            self.stored_hour(number)
        } else {
            number
        };
        self.accept_edit(unit, value);
        let inserted = !matches!(
            tx.input_cause(),
            Some(InputCause::Delete | InputCause::Cut | InputCause::Undo | InputCause::Redo)
        );
        if advance
            && unit == Hour
            && self.is_hour_input_valid()
            && inserted
            && (self.editors[0].digits.len() == 2
                || (!self.is_24_hour() && (2..=9).contains(&number)))
        {
            self.focus_minutes(tx);
        }
    }

    fn error(&self, unit: TimePickerSelectionMode) -> Option<&'static str> {
        match unit {
            Hour if !self.is_hour_input_valid() && self.is_24_hour() => {
                Some("Enter an hour from 0 to 23")
            }
            Hour if !self.is_hour_input_valid() => Some("Enter an hour from 1 to 12"),
            Minute if !self.is_minute_input_valid() => Some("Enter minutes from 0 to 59"),
            _ => None,
        }
    }
}

impl TimeInput {
    /// Both editors bind directly to the retained state. The accessor must
    /// point to the same state passed for this build.
    pub fn view<S: 'static>(
        self,
        cx: &Cx<S>,
        state: &TimePickerState,
        access: Access<S>,
    ) -> Result<El, RippleError> {
        let theme = ThemeValues::current(cx);
        let colors = self
            .colors
            .unwrap_or_else(|| TimeInputDefaults::vibrant_colors(&theme.color_scheme));
        state.leave_dial();
        state.wheels.clear();
        let fields = Fields::new(
            cx,
            state,
            access,
            theme,
            self.shapes,
            colors,
            self.toggle.is_some(),
        );
        let numbers = fields.numbers(
            fields.editor(Hour, !self.disable_auto_advance)?,
            fields.editor(Minute, false)?,
        );
        Ok(fields
            .with_side_controls(numbers, self.toggle, 8.0)?
            .key(state.key("input")))
    }
}

impl<S: 'static> Fields<'_, S> {
    fn editor(&self, unit: TimePickerSelectionMode, advance: bool) -> Result<El, RippleError> {
        let width = TimePickerDefaults::FIELD_WIDTH_DP;
        let state = self.state;
        let selected = unit == state.selection();
        let error = state.error(unit);
        let index = unit as usize;
        let access = self.access;
        let key = state.key(if unit == Hour {
            "hour-input"
        } else {
            "minute-input"
        });
        let colors = self.colors;
        let (bg, fg, border) = if error.is_some() {
            (colors.error_container, colors.error, colors.error)
        } else if selected {
            (
                colors.selected_container,
                colors.selected_content,
                colors.focused_border,
            )
        } else {
            (
                colors.field_container,
                colors.field_content,
                colors.unfocused_border,
            )
        };
        let mut field = text_input(
            &state.editors[index].edit,
            self.font(self.theme.typography.display_large),
        )
        .key(&key)
        .label(unit.label())
        .invalid(error.is_some())
        .single_line()
        .input_mode(InputMode::Numeric)
        .enter_key_hint(if unit == Hour {
            EnterKeyHint::Next
        } else {
            EnterKeyHint::Done
        })
        .select_all_on_focus(true)
        .align(Align::Center)
        .align_y(Align::Center)
        .line_height_mode(LineHeightMode::Absolute)
        .motion(Spring::NONE)
        .size(width, self.height)
        .corners(
            self.shapes
                .time_field
                .rune_element_corners([width, self.height])
                .map_err(RippleError::Shape)?,
        )
        .fill(bg)
        .color(fg)
        .border(if selected { 2.0 } else { 1.0 }, border)
        .caret_color(colors.selected_content)
        .on_edit(move |s: &mut S| &mut access(s).editors[index].edit)
        .on_input_change(move |s: &mut S, tx| access(s).edited(unit, advance, tx))
        .on_input_selection(move |s: &mut S, _| {
            let editor = &mut access(s).editors[index];
            editor.selected = editor.edit.anchor != editor.edit.focus;
        })
        .on_focus_change(move |s: &mut S, focused, _| {
            let state = access(s);
            if focused {
                state.update_selection(unit);
                let editor = &mut state.editors[index];
                editor.selected = editor.edit.anchor != editor.edit.focus;
            } else if state.error(unit).is_none() {
                // Restore two-digit display on blur, including midnight/noon.
                let display = state.display_value(unit);
                let editor = &mut state.editors[index];
                editor.replace(display, editor.value);
            }
        })
        .on_submit(move |s: &mut S, tx| {
            let state = access(s);
            if unit == Hour {
                if state.is_hour_input_valid() {
                    state.focus_minutes(tx);
                }
            } else if state.is_minute_input_valid() {
                tx.blur();
            }
        });
        if selected {
            field = field.autofocus();
        }
        let mut column = col().w(width).h_fit();
        if let Some(message) = error {
            let description = format!("{key}-error");
            let font = self.font(self.theme.typography.body_small);
            column = column.child(field.described_by(&description)).child(
                text(message)
                    .key(description)
                    .mt(7.0)
                    .w(width)
                    .min_h(font.line_px() * 2.0)
                    .font(font)
                    .line_height_mode(LineHeightMode::Absolute)
                    .color(colors.error)
                    .live_region(LiveRegion::Polite),
            );
        } else {
            column = column.child(field);
        }
        if selected {
            // Done blurs without changing the selected unit. Remount only the
            // focus request on explicit reselection, keeping both editors stable.
            column = column.child(
                el().absolute(0.0, 0.0)
                    .size(0.0, 0.0)
                    .key(format!("{key}-focus-{}", state.focus_generation))
                    .inert()
                    .a11y_hidden()
                    .transition(Transition::none())
                    .on_mount_any(move |tx| {
                        if !tx.focus_within(&key) {
                            tx.focus(&key, false);
                        }
                    }),
            );
        }
        Ok(column)
    }
}
