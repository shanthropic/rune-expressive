// Copyright 2023 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};

use rune::Tx;

use super::dial::Dial;
use super::input::Editor;
use super::scroll::Wheels;
use super::{Hour, Minute, TimePickerSelectionMode};
use crate::components::button::ButtonInteractions;
use crate::interaction::RippleError;
use crate::theme::SurfaceScope;

/// Shared time and per-view interaction state. Hours are always stored on a
/// 24-hour clock. The two draft inputs can be invalid during editing.
pub struct TimePickerState {
    id: usize,
    hour: u8,
    minute: u8,
    is_24_hour: bool,
    selection: TimePickerSelectionMode,
    pub(super) focus_generation: u64,
    pub(super) editors: [Editor; 2],
    pub(super) dial: Cell<Option<Dial>>,
    pub(super) wheels: Wheels,
    pub(super) buttons: [ButtonInteractions; 4],
    pub(super) surface: SurfaceScope,
}

impl Default for TimePickerState {
    /// Midnight in 12-hour format. Pass the user's time format to [`Self::new`]
    /// when the host provides it.
    fn default() -> Self {
        Self::new(0, 0, false)
    }
}

impl TimePickerState {
    /// Starts with the hour selected. Panics if `hour > 23` or `minute > 59`.
    #[track_caller]
    pub fn new(hour: u8, minute: u8, is_24_hour: bool) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        assert!(hour < 24 && minute < 60, "expected a time in 00:00–23:59");
        Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            hour,
            minute,
            is_24_hour,
            selection: Hour,
            focus_generation: 0,
            editors: [
                Editor::new(display_hour(hour, is_24_hour), hour),
                Editor::new(minute, minute),
            ],
            dial: Cell::new(None),
            wheels: Wheels::new(hour, minute, is_24_hour),
            buttons: std::array::from_fn(|_| ButtonInteractions::new()),
            surface: SurfaceScope::new(),
        }
    }

    /// Last valid hour, 0 through 23, including a live dial drag.
    pub fn hour(&self) -> u8 {
        self.dial_preview(Hour).unwrap_or(self.hour)
    }

    /// Last valid minute, 0 through 59, including a live dial drag.
    pub fn minute(&self) -> u8 {
        self.dial_preview(Minute).unwrap_or(self.minute)
    }

    /// Hour draft in storage units, including any current PM offset.
    pub fn hour_input(&self) -> u8 {
        self.dial_preview(Hour).unwrap_or(self.editors[0].value)
    }

    pub fn minute_input(&self) -> u8 {
        self.dial_preview(Minute).unwrap_or(self.editors[1].value)
    }

    pub fn is_24_hour(&self) -> bool {
        self.is_24_hour
    }

    pub fn is_pm(&self) -> bool {
        self.hour() >= 12
    }

    pub fn selection(&self) -> TimePickerSelectionMode {
        self.selection
    }

    pub fn is_hour_input_valid(&self) -> bool {
        self.hour_input() < 24 && (self.is_24_hour || (self.hour_input() >= 12) == self.is_pm())
    }

    pub fn is_minute_input_valid(&self) -> bool {
        self.minute_input() < 60
    }

    pub fn is_input_valid(&self) -> bool {
        self.is_hour_input_valid() && self.is_minute_input_valid()
    }

    pub fn hour_for_display(&self) -> u8 {
        display_hour(self.hour(), self.is_24_hour)
    }

    /// Replaces both drafts and stops dial interaction. Out-of-range times
    /// return false and leave all values untouched.
    pub fn set_time(&mut self, hour: u8, minute: u8) -> bool {
        if hour >= 24 || minute >= 60 {
            return false;
        }
        self.set_hour(hour);
        self.set_minute(minute);
        true
    }

    /// Accepts a 24-hour value, regardless of display format.
    pub fn set_hour(&mut self, hour: u8) -> bool {
        if hour >= 24 {
            return false;
        }
        self.dial.set(None);
        self.commit(Hour, hour);
        self.wheels.sync_hour(hour, self.is_24_hour);
        true
    }

    pub fn set_minute(&mut self, minute: u8) -> bool {
        if minute >= 60 {
            return false;
        }
        self.dial.set(None);
        self.commit(Minute, minute);
        self.wheels.sync_minute(minute);
        true
    }

    /// Keeps the last valid time, reformatting the hour editor.
    pub fn set_24_hour(&mut self, enabled: bool) {
        if self.is_24_hour != enabled {
            self.clear();
            self.is_24_hour = enabled;
            self.wheels = Wheels::new(self.hour, self.minute, enabled);
            self.set_hour(self.hour);
        }
    }

    /// Change the period only for a valid 12-hour draft.
    pub fn set_pm(&mut self, pm: bool) {
        if !self.is_24_hour && self.is_hour_input_valid() && self.is_pm() != pm {
            self.set_hour(self.hour % 12 + if pm { 12 } else { 0 });
        }
    }

    /// Focus the corresponding editor or retarget the mounted dial from its
    /// current position. Explicit selection cancels any pending dial gesture.
    /// Selecting the same unit again restores focus after blur.
    pub fn set_selection(&mut self, selection: TimePickerSelectionMode) {
        self.update_selection(selection);
        self.focus_generation = self.focus_generation.wrapping_add(1);
    }

    pub(super) fn update_selection(&mut self, selection: TimePickerSelectionMode) {
        self.cancel_dial_gesture();
        self.selection = selection;
    }

    /// Poll while mounted. Rebuild when true. The dial uses Rune's scaled
    /// clock for selector motion, crossfade and the delayed switch to minutes.
    pub fn poll(&mut self, tx: &mut Tx) -> Result<bool, RippleError> {
        let mut changed = self.poll_dial(tx)?;
        changed |= self.poll_scroll(tx)?;
        changed |= ButtonInteractions::poll_all(&self.buttons, tx)?;
        Ok(changed)
    }

    /// Stop transient interactions when removing the picker. Keeps the time,
    /// edits, format and selected unit for a later opening.
    pub fn clear(&mut self) {
        self.dial.set(None);
        self.wheels.clear();
        for button in &self.buttons {
            button.clear_with_source();
        }
    }

    pub(super) fn leave_dial(&self) {
        if self.dial.take().is_some() {
            for button in &self.buttons[2..] {
                button.clear_with_source();
            }
        }
    }

    pub(super) fn key(&self, part: &str) -> String {
        format!("material-time-{}-{part}", self.id)
    }

    pub(super) fn display_value(&self, unit: TimePickerSelectionMode) -> u8 {
        match unit {
            Hour => self.hour_for_display(),
            Minute => self.minute(),
        }
    }

    pub(super) fn commit(&mut self, unit: TimePickerSelectionMode, value: u8) {
        let display = match unit {
            Hour => {
                self.hour = value;
                display_hour(value, self.is_24_hour)
            }
            Minute => {
                self.minute = value;
                value
            }
        };
        self.editors[unit as usize].replace(display, value);
    }

    pub(super) fn accept_edit(&mut self, unit: TimePickerSelectionMode, value: u8) {
        self.editors[unit as usize].value = value;
        match unit {
            Hour if self.is_hour_input_valid() => self.hour = value,
            Minute if self.is_minute_input_valid() => self.minute = value,
            _ => {}
        }
    }
}

fn display_hour(hour: u8, is_24_hour: bool) -> u8 {
    if is_24_hour {
        hour
    } else {
        (hour + 11) % 12 + 1
    }
}
