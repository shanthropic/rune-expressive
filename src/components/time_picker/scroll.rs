// Copyright 2026 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

use std::cell::Cell;

use rune::{Cx, El, Tx};

use super::{Access, Fields, Hour, Minute, TimePickerDefaults, TimePickerState, TimeScroll};
use crate::components::scroll_field::{ScrollField, ScrollFieldDefaults, ScrollFieldState};
use crate::interaction::RippleError;
use crate::theme::ThemeValues;

pub(super) struct Wheels {
    hour: ScrollFieldState,
    minute: ScrollFieldState,
    mounted: Cell<bool>,
}

fn hour_index(hour: u8, is_24_hour: bool) -> usize {
    if is_24_hour {
        hour as usize
    } else {
        ((hour + 11) % 12) as usize
    }
}

impl Wheels {
    pub(super) fn new(hour: u8, minute: u8, is_24_hour: bool) -> Self {
        Self {
            hour: ScrollFieldState::new(
                if is_24_hour { 24 } else { 12 },
                hour_index(hour, is_24_hour),
            ),
            minute: ScrollFieldState::new(60, minute as usize),
            mounted: Cell::new(false),
        }
    }

    pub(super) fn sync_hour(&self, hour: u8, is_24_hour: bool) {
        self.hour.sync_selection(hour_index(hour, is_24_hour));
    }

    pub(super) fn sync_minute(&self, minute: u8) {
        self.minute.sync_selection(minute as usize);
    }

    pub(super) fn clear(&self) {
        if self.mounted.replace(false) {
            self.hour.clear();
            self.minute.clear();
        }
    }
}

impl TimePickerState {
    pub(super) fn poll_scroll(&mut self, tx: &mut Tx) -> Result<bool, RippleError> {
        if !self.wheels.mounted.get() {
            return Ok(false);
        }
        let mut changed = self.wheels.hour.poll(tx)?;
        changed |= self.wheels.minute.poll(tx)?;
        let index = self.wheels.hour.selected_option() as u8;
        let hour = if self.is_24_hour() {
            index
        } else {
            (index + 1) % 12 + if self.is_pm() { 12 } else { 0 }
        };
        let minute = self.wheels.minute.selected_option() as u8;
        // Mirror the selected page without writing a position back into a moving
        // wheel. Entering scroll mode also replaces invalid drafts.
        if self.hour_input() != hour {
            self.commit(Hour, hour);
            changed = true;
        }
        if self.minute_input() != minute {
            self.commit(Minute, minute);
            changed = true;
        }
        Ok(changed)
    }
}

impl TimeScroll {
    /// A side toggle selects the 136 dp uncontained fields and 60 dp item pitch.
    pub fn toggle(mut self, toggle: El) -> Self {
        self.toggle = Some(toggle);
        self
    }

    pub fn view<S: 'static>(
        self,
        cx: &Cx<S>,
        state: &TimePickerState,
        access: Access<S>,
    ) -> Result<El, RippleError> {
        let theme = ThemeValues::current(cx);
        let colors = self
            .colors
            .unwrap_or_else(|| TimePickerDefaults::vibrant_colors(&theme.color_scheme));
        let uncontained = self.toggle.is_some();
        let fields = Fields::new(
            cx,
            state,
            access,
            theme,
            self.shapes,
            colors.input,
            uncontained,
        );
        state.leave_dial();
        let wheels = &state.wheels;
        if !wheels.mounted.replace(true) {
            wheels.sync_hour(state.hour(), state.is_24_hour());
            wheels.sync_minute(state.minute());
        }
        let wheel = |name| {
            ScrollField::new(name)
                .size(TimePickerDefaults::FIELD_WIDTH_DP, fields.height)
                .item_height(if uncontained {
                    60.0
                } else {
                    ScrollFieldDefaults::ITEM_HEIGHT_DP
                })
        };
        let offset = usize::from(!state.is_24_hour());
        let hour = wheel(if state.is_24_hour() {
            "Hour, 0 to 23"
        } else {
            "Hour, 1 to 12"
        })
        .format(move |i| format!("{:02}", i + offset))
        .field_accessibility_description(move |i| format!("{} hours", i + offset))
        .view(cx, &wheels.hour)?;
        let minute = wheel("Minute, 0 to 59")
            .field_accessibility_description(|i| format!("{i} minutes"))
            .view(cx, &wheels.minute)?;
        Ok(fields
            .with_side_controls(fields.numbers(hour, minute), self.toggle, 8.0)?
            .key(state.key("scroll"))
            .on_mount(|_: &mut S, tx| tx.request_poll()))
    }
}
