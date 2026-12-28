// Copyright 2023 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! One adjustable accessibility node owns the dial. Rune's rectangular hit
//! targets overlap on concentric rings, so the dial resolves polar coordinates
//! itself and exposes all values through step/set actions. Arrow keys preview
//! the next label; Enter or Space selects it. Activating a unit enters the dial.

use std::f32::consts::{PI, TAU};
use std::time::Duration;

use rune::{
    Color, Cx, Direction, Drag, El, Key, KeyEvent, LineHeightMode, LiveRegion, Phase, Spring,
    Transition, Tx, col, el, row, text,
};

use super::{
    Access, Fields, Hour, Minute, TimePicker, TimePickerColors, TimePickerDefaults,
    TimePickerLayoutType, TimePickerSelectionMode, TimePickerState,
};
use crate::interaction::{RippleError, drag_slop_fraction_with_mouse};
use crate::motion::{MotionRole, MotionSpec, ScalarMotion, poll_after_build, wake_frame};
use crate::theme::ThemeValues;

const SIZE: f32 = TimePickerDefaults::CLOCK_DIAL_SIZE_DP;
const CENTER: f32 = SIZE * 0.5;
const HANDLE: f32 = 24.0;
const OUTER: f32 = 101.0;
const INNER: f32 = 69.0;
const RING_THRESHOLD: f32 = 74.0;

#[derive(Clone, Copy)]
enum Gesture {
    Idle,
    // Publish the live mark without replacing the editor until release. A
    // cancelled drag thus restores even partial digits and the undo history.
    Pointer(Option<u8>),
    Preview(u8),
    SettlingHour,
    AdvanceAt(Duration),
}

#[derive(Clone, Copy)]
pub(super) struct Dial {
    pub(super) horizontal: bool,
    angle: f32,
    minute_opacity: f32,
    hand: ScalarMotion,
    fade: ScalarMotion,
    spatial: MotionSpec,
    effects: MotionSpec,
    reduced: bool,
    reconcile_drafts: bool,
    gesture: Gesture,
}

impl Dial {
    fn prepare<S: 'static>(fields: &Fields<'_, S>, horizontal: bool) -> Self {
        let state = fields.state;
        let angle = state.angle();
        let minute_opacity = f32::from(state.selection() == Minute);
        let mut dial = state.dial.get().unwrap_or_else(|| Self {
            horizontal,
            angle,
            minute_opacity,
            hand: ScalarMotion::Rest(angle),
            fade: ScalarMotion::Rest(minute_opacity),
            spatial: fields.theme.motion(MotionRole::DefaultSpatial),
            effects: fields.theme.motion(MotionRole::DefaultEffects),
            reduced: false,
            reconcile_drafts: !state.is_input_valid(),
            gesture: Gesture::Idle,
        });
        dial.horizontal = horizontal;
        dial.spatial = fields.theme.motion(MotionRole::DefaultSpatial);
        dial.effects = fields.theme.motion(MotionRole::DefaultEffects);
        dial.reduced = fields.cx.is_reduced_motion();
        if dial.reduced && !matches!(dial.gesture, Gesture::Pointer(Some(_))) {
            dial.angle = angle;
            dial.minute_opacity = minute_opacity;
            dial.hand = ScalarMotion::Rest(angle);
            dial.fade = ScalarMotion::Rest(minute_opacity);
        }
        state.dial.set(Some(dial));
        dial
    }

    fn snap(&mut self, angle: f32) {
        self.angle = angle;
        self.hand = ScalarMotion::Rest(angle);
    }

    fn advance(
        &mut self,
        target: f32,
        selection: TimePickerSelectionMode,
        now: Duration,
    ) -> Result<bool, RippleError> {
        if !matches!(self.gesture, Gesture::Pointer(Some(_))) {
            // Keep the same unwrapped endpoint during overshoot; choose the
            // shortest arc from the current sample only when retargeting.
            let diff = (self.hand.target() - target + PI).rem_euclid(TAU) - PI;
            if diff.abs() > 0.0001 {
                let current = self.hand.sample(now)?.0;
                let delta = (current - target + PI).rem_euclid(TAU) - PI;
                self.hand = self
                    .hand
                    .retarget(current - delta, self.spatial, now, self.reduced)?;
            }
        }
        let fade = f32::from(selection == Minute);
        if self.fade.target() != fade {
            self.fade = self.fade.retarget(fade, self.effects, now, self.reduced)?;
        }
        self.angle = self.hand.sample(now)?.0;
        self.minute_opacity = self.fade.sample(now)?.0.clamp(0.0, 1.0);
        if !self.hand.running(now) {
            self.angle = self.angle.rem_euclid(TAU);
            self.hand = ScalarMotion::Rest(self.angle);
            if matches!(self.gesture, Gesture::SettlingHour) {
                self.gesture = Gesture::AdvanceAt(now.saturating_add(Duration::from_millis(100)));
            }
        }
        if !self.fade.running(now) {
            self.fade = ScalarMotion::Rest(fade);
        }
        Ok(self.hand.running(now)
            || self.fade.running(now)
            || matches!(self.gesture, Gesture::AdvanceAt(_)))
    }
}

impl TimePickerState {
    pub(super) fn dial_preview(&self, unit: TimePickerSelectionMode) -> Option<u8> {
        if self.selection() == unit
            && let Gesture::Pointer(value) = self.dial.get()?.gesture
        {
            return value;
        }
        None
    }

    pub(super) fn cancel_dial_gesture(&mut self) {
        if let Some(dial) = self.dial.get_mut() {
            dial.gesture = Gesture::Idle;
        }
    }

    fn angle(&self) -> f32 {
        match self.selection() {
            Hour => f32::from(self.hour() % 12) * (TAU / 12.0),
            Minute => f32::from(self.minute()) * (TAU / 60.0),
        }
    }

    pub(super) fn select_dial(&mut self, selection: TimePickerSelectionMode, tx: &mut Tx) {
        self.set_selection(selection);
        tx.request_poll();
    }

    pub(super) fn poll_dial(&mut self, tx: &mut Tx) -> Result<bool, RippleError> {
        let Some(mut dial) = self.dial.get() else {
            return Ok(false);
        };
        let now = Duration::try_from_secs_f64(tx.t()).map_err(|_| RippleError::InvalidTime)?;
        let advance = matches!(dial.gesture, Gesture::AdvanceAt(due) if now >= due);
        let before = (dial.angle, dial.minute_opacity);
        let (target, selection) = if advance {
            dial.gesture = Gesture::Idle;
            (f32::from(self.minute()) * (TAU / 60.0), Minute)
        } else {
            (self.angle(), self.selection())
        };
        if dial.advance(target, selection, now)? {
            wake_frame(tx);
        }
        if advance {
            self.set_selection(Minute);
        }
        // A dial has no editor in which to fix a range error. On entry
        // restore both invalid drafts so confirmation follows the shown time.
        let reconcile = std::mem::take(&mut dial.reconcile_drafts);
        if reconcile {
            if !self.is_hour_input_valid() {
                self.commit(Hour, self.hour());
            }
            if !self.is_minute_input_valid() {
                self.commit(Minute, self.minute());
            }
        }
        self.dial.set(Some(dial));
        Ok(reconcile || advance || before != (dial.angle, dial.minute_opacity))
    }

    fn dial_pointer(&mut self, d: &Drag, auto: bool, tx: &mut Tx) {
        let Some(mut dial) = self.dial.get() else {
            return;
        };
        let unit = self.selection();
        if d.phase == Phase::Down {
            dial.gesture = Gesture::Pointer(None);
            self.dial.set(Some(dial));
            return;
        }
        let Gesture::Pointer(preview) = dial.gesture else {
            return;
        };
        let x = d.x - d.w / 2.0;
        let y = d.y - d.h / 2.0;
        if d.cancelled() || !x.is_finite() || !y.is_finite() {
            self.cancel_dial_gesture();
            dial.gesture = Gesture::Idle;
            dial.snap(self.angle());
        } else {
            let moved = preview.is_some() || drag_slop_fraction_with_mouse(d, 4.0).is_some();
            if d.phase == Phase::Move && !moved {
                return;
            }
            let angle = x.atan2(-y).rem_euclid(TAU);
            let mark = (angle * (12.0 / TAU)).round() as u8 % 12;
            let value = match unit {
                Hour => {
                    let pm = if self.is_24_hour() {
                        x.hypot(y) < RING_THRESHOLD * d.w / SIZE
                    } else {
                        self.is_pm()
                    };
                    mark + if pm { 12 } else { 0 }
                }
                Minute if moved => (angle * (60.0 / TAU)).round() as u8 % 60,
                Minute => mark * 5,
            };
            if moved {
                dial.snap(angle);
            }
            if d.phase == Phase::Move {
                dial.gesture = Gesture::Pointer(Some(value));
            } else {
                self.commit(unit, value);
                dial.gesture = Gesture::Idle;
                if auto && unit == Hour {
                    if moved {
                        self.set_selection(Minute);
                    } else {
                        dial.gesture = Gesture::SettlingHour;
                    }
                }
            }
        }
        self.dial.set(Some(dial));
        tx.request_poll();
    }

    fn set_dial_value(&mut self, value: u8, tx: &mut Tx) {
        let unit = self.selection();
        let stored = if unit == Hour && !self.is_24_hour() {
            value % 12 + if self.is_pm() { 12 } else { 0 }
        } else {
            value
        };
        self.commit(unit, stored);
        self.select_dial(unit, tx);
    }

    fn dial_key(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        let mods = event.mods;
        if mods.ctrl || mods.alt || mods.cmd || mods.logo {
            return false;
        }
        let Some(mut dial) = self.dial.get() else {
            return false;
        };
        let unit = self.selection();
        if event.key == Key::Tab {
            let target = if mods.shift {
                unit.label()
            } else if unit == Hour {
                Minute.label()
            } else if self.is_24_hour() {
                // The face is last in the picker. Rune continues to the next
                // Tab stop, respecting the surrounding window or modal.
                return false;
            } else if self.is_pm() {
                "PM"
            } else {
                "AM"
            };
            tx.focus(self.key(target), true);
            return true;
        }
        if mods.shift {
            return false;
        }
        let key = &event.key;
        let count = if unit == Hour && self.is_24_hour() {
            24
        } else {
            12
        };
        let index = match dial.gesture {
            Gesture::Preview(i) => i,
            _ if unit == Minute => (self.minute() + 2) / 5 % 12,
            _ => self.hour() % count,
        };
        let next = match key {
            Key::Left | Key::Up => (index + count - 1) % count,
            Key::Right | Key::Down => (index + 1) % count,
            Key::Home => 0,
            Key::End => count - 1,
            _ if *key == Key::Enter || matches!(key, Key::Text(s) if s == " ") => {
                self.set_dial_value(self.mark_value(unit, index), tx);
                return true;
            }
            _ => return false,
        };
        dial.gesture = Gesture::Preview(next);
        self.dial.set(Some(dial));
        tx.announce(
            format!("{} {}", self.mark_value(unit, next), unit.label()),
            LiveRegion::Polite,
        );
        true
    }

    fn mark_value(&self, unit: TimePickerSelectionMode, i: u8) -> u8 {
        match unit {
            Minute => i * 5,
            Hour if !self.is_24_hour() && i == 0 => 12,
            Hour => i,
        }
    }
}

impl TimePicker {
    pub fn view<S: 'static>(
        self,
        cx: &Cx<S>,
        state: &TimePickerState,
        access: Access<S>,
    ) -> Result<El, RippleError> {
        let layout = self
            .layout
            .unwrap_or_else(|| TimePickerDefaults::layout_type(cx));
        state.wheels.clear();
        let theme = ThemeValues::current(cx);
        let colors = self
            .colors
            .unwrap_or_else(|| TimePickerDefaults::vibrant_colors(&theme.color_scheme));
        let fields = Fields::new(cx, state, access, theme, self.shapes, colors.input, false);
        let width = if layout == TimePickerLayoutType::Vertical && state.is_24_hour() {
            132.0
        } else {
            TimePickerDefaults::FIELD_WIDTH_DP
        };
        let numbers = fields
            .numbers(
                fields.selector(Hour, width)?,
                fields.selector(Minute, width)?,
            )
            .role("radiogroup")
            .label("Select time unit");
        let dial = fields.clock_face(
            colors,
            !self.disable_auto_advance,
            layout == TimePickerLayoutType::Horizontal,
        );
        let picker = match layout {
            TimePickerLayoutType::Vertical => col()
                .items_center()
                .gap(12.0)
                .child(fields.with_side_controls(numbers, None, 16.0)?),
            TimePickerLayoutType::Horizontal => {
                let mut display = col().w_fit().h_fit().child(numbers);
                if !state.is_24_hour() {
                    display = display
                        .gap(16.0)
                        .child(fields.period_group(row().gap(16.0), [100.0, 40.0])?);
                }
                row().items_center().gap(52.0).child(display)
            }
        };
        Ok(picker.key(state.key("picker")).w_fit().h_fit().child(dial))
    }
}

fn point(angle: f32, radius: f32) -> [f32; 2] {
    let (sin, cos) = angle.sin_cos();
    [CENTER + radius * sin, CENTER - radius * cos]
}

impl<S: 'static> Fields<'_, S> {
    fn clock_face(&self, colors: TimePickerColors, auto: bool, horizontal: bool) -> El {
        let dial = Dial::prepare(self, horizontal);
        let state = self.state;
        let unit = state.selection();
        let radius = if state.is_24_hour() && state.is_pm() && unit == Hour {
            INNER
        } else {
            OUTER
        };
        let [x, y] = point(dial.angle, radius);
        let access = self.access;
        let (min, max) = match unit {
            Minute => (0, 59),
            Hour if state.is_24_hour() => (0, 23),
            Hour => (1, 12),
        };
        let value = state.display_value(unit);
        let mut face = el()
            .size(SIZE, SIZE)
            .key(state.key("dial"))
            .dir(Direction::Ltr)
            .radius(CENTER)
            .fill(colors.clock_dial)
            .motion(Spring::NONE)
            .focusable(true)
            .tab_index(-1)
            .focus_ring(2.0, 2.0, colors.selector)
            .role("slider")
            .label(format!("{} dial", unit.label()))
            .range_value(value as f64, min as f64, max as f64)
            .range_step(1.0)
            .a11y_value(format!("{value} {}", unit.label()))
            .on_step(move |s: &mut S, steps, tx| {
                let state = access(s);
                let current = i32::from(state.display_value(state.selection()));
                let next =
                    (current - min + steps % (max - min + 1)).rem_euclid(max - min + 1) + min;
                state.set_dial_value(next as u8, tx);
            })
            .on_set_value(move |s: &mut S, value, tx| {
                if value.is_finite() {
                    access(s).set_dial_value(value.round().clamp(min as f64, max as f64) as u8, tx);
                }
            })
            .on_key_preview(move |s: &mut S, event, tx| access(s).dial_key(event, tx))
            .on_focus_change(move |s: &mut S, focused, _| {
                let state = access(s);
                if !focused
                    && let Some(mut dial) = state.dial.get()
                    && matches!(dial.gesture, Gesture::Preview(_))
                {
                    dial.gesture = Gesture::Idle;
                    state.dial.set(Some(dial));
                }
            })
            .on_drag(move |s: &mut S, d, tx| access(s).dial_pointer(d, auto, tx))
            .touch_drags_at_once();
        // A second, circularly clipped ink layer reproduces partial label
        // coverage when the hand stops between two five-minute marks.
        let mut handle = decoration()
            .absolute(x - HANDLE, y - HANDLE)
            .size(2.0 * HANDLE, 2.0 * HANDLE)
            .radius(HANDLE)
            .clip_rounded(HANDLE)
            .fill(colors.selector);
        let font = self.font(self.theme.typography.body_large);
        for (mode, opacity) in [
            (Hour, 1.0 - dial.minute_opacity),
            (Minute, dial.minute_opacity),
        ] {
            if opacity <= 0.0 {
                continue;
            }
            let count = if mode == Hour && state.is_24_hour() {
                24
            } else {
                12
            };
            for i in 0..count {
                let [mx, my] = point(
                    (i % 12) as f32 * (TAU / 12.0),
                    if i < 12 { OUTER } else { INNER },
                );
                let number = state.mark_value(mode, i);
                let label = |color: Color| {
                    decoration()
                        .size(48.0, 48.0)
                        .center()
                        .opacity(opacity)
                        .child(
                            text(number.to_string())
                                .font(font)
                                .line_height_mode(LineHeightMode::Absolute)
                                .color(color)
                                .nowrap(),
                        )
                };
                face =
                    face.child(label(colors.clock_dial_content).absolute(mx - HANDLE, my - HANDLE));
                if (mx - x).abs() < 48.0 && (my - y).abs() < 48.0 {
                    handle = handle
                        .child(label(colors.clock_dial_selected_content).absolute(mx - x, my - y));
                }
            }
        }
        let len = radius - HANDLE;
        let [lx, ly] = point(dial.angle, len / 2.0);
        face = face
            .child(handle)
            .child(
                decoration()
                    .absolute(lx - 1.0, ly - len / 2.0)
                    .size(2.0, len)
                    .rotate(dial.angle)
                    .fill(colors.selector),
            )
            .child(
                decoration()
                    .absolute(CENTER - 4.0, CENTER - 4.0)
                    .size(8.0, 8.0)
                    .radius(4.0)
                    .fill(colors.selector),
            );
        if let Gesture::Preview(i) = dial.gesture {
            let [mx, my] = point(
                (i % 12) as f32 * (TAU / 12.0),
                if i < 12 { OUTER } else { INNER },
            );
            face = face.child(
                decoration()
                    .absolute(mx - 26.0, my - 26.0)
                    .size(52.0, 52.0)
                    .radius(26.0)
                    .border(2.0, colors.selector),
            );
        }
        if dial.reconcile_drafts || dial.fade.target() != f32::from(unit == Minute) {
            face = face.child(poll_after_build());
        }
        face
    }
}

fn decoration() -> El {
    el().inert()
        .a11y_hidden()
        .motion(Spring::NONE)
        .transition(Transition::none())
}
