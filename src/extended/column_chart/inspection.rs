// SPDX-License-Identifier: Apache-2.0

use rune::{BoolHandler, Direction, El, Key, Phase, PointerKind, StepHandler, Tx, ValueHandler};

use super::{data::Data, state::SegmentedState};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Mode {
    #[default]
    Idle,
    Hovered(usize),
    Scrubbing(usize),
    Keyboard,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Inspection {
    mode: Mode,
    // Pointer previews never overwrite the position to resume on keyboard focus.
    cursor: usize,
}

enum Event {
    Hover(usize),
    Leave,
    Scrub(usize),
    Release(Option<usize>),
    Focus,
    Blur,
    Step(i32, usize),
    Select(usize),
    Dismiss,
}

impl Inspection {
    pub(super) fn index(&self) -> Option<usize> {
        match self.mode {
            Mode::Idle => None,
            Mode::Hovered(i) | Mode::Scrubbing(i) => Some(i),
            Mode::Keyboard => Some(self.cursor),
        }
    }

    pub(super) fn keyboard(&self) -> bool {
        self.mode == Mode::Keyboard
    }

    pub(super) fn remap(&mut self, old: &Data, new: &Data) {
        let find = |i: usize| {
            let previous = old.bars.get(i)?;
            new.bars
                .iter()
                .position(|bar| bar.interval.key == previous.interval.key)
        };
        let cursor = find(self.cursor);
        self.cursor = cursor.unwrap_or_default();
        self.mode = match self.mode {
            Mode::Hovered(i) => find(i).map_or(Mode::Idle, Mode::Hovered),
            Mode::Scrubbing(i) => find(i).map_or(Mode::Idle, Mode::Scrubbing),
            Mode::Keyboard if cursor.is_some() => Mode::Keyboard,
            _ => Mode::Idle,
        };
    }

    fn transition(&mut self, event: Event, tx: &mut Tx) {
        let before = *self;
        self.mode = match event {
            Event::Hover(i) if !matches!(self.mode, Mode::Scrubbing(_)) => Mode::Hovered(i),
            Event::Leave if matches!(self.mode, Mode::Hovered(_)) => Mode::Idle,
            Event::Scrub(i) => Mode::Scrubbing(i),
            Event::Release(mouse) => mouse.map_or(Mode::Idle, Mode::Hovered),
            Event::Focus if tx.focus_visible() => Mode::Keyboard,
            Event::Blur if self.keyboard() => Mode::Idle,
            Event::Step(delta, last) => {
                // Increment and Decrement must start at the advertised range value.
                let current = self.index().unwrap_or(self.cursor);
                self.cursor = current.saturating_add_signed(delta as isize).min(last);
                Mode::Keyboard
            }
            Event::Select(i) => {
                self.cursor = i;
                Mode::Keyboard
            }
            Event::Dismiss => Mode::Idle,
            _ => self.mode,
        };
        if before == *self {
            tx.live_only();
        }
    }
}

pub(super) fn bind(owner: El, state: &SegmentedState, data: &Data, enabled: bool, rtl: bool) -> El {
    let owner = owner.label(data.title.clone()).disabled(!enabled);
    let Some(last) = data.bars.len().checked_sub(1) else {
        return owner.focusable(false).role("group").description("No data");
    };
    let mut owner = owner
        .focusable(enabled)
        .dir(if rtl { Direction::Rtl } else { Direction::Ltr });
    let note = data
        .lower
        .then_some("Values below the baseline use an independent scale.");
    if !enabled || last == 0 {
        owner = crate::extended::visualization::cartesian::static_plot(
            owner,
            &data.text.accessible,
            note,
        );
        if !enabled {
            return owner;
        }
    } else {
        if let Some(note) = note {
            owner = owner.description(note);
        }
        let inspection = state.inspection().borrow();
        let current = inspection.index().unwrap_or(inspection.cursor).min(last);
        let step = state.clone();
        let limit = state.clone();
        let set = state.clone();
        // Rune mirrors horizontal steps using the owner's flow. The numeric
        // range and its Home/End limits always follow the supplied data order.
        owner = owner
            .role("slider")
            .range_value(current as f64, 0.0, last as f64)
            .range_step(1.0)
            .a11y_value(data.text.accessible[current].clone())
            .on_step_handler(StepHandler::any(move |delta, tx| {
                step.inspection()
                    .borrow_mut()
                    .transition(Event::Step(delta, last), tx);
            }))
            .on_step_limit_handler(BoolHandler::any(move |end, tx| {
                limit
                    .inspection()
                    .borrow_mut()
                    .transition(Event::Select(if end { last } else { 0 }), tx);
            }))
            .on_set_value_handler(ValueHandler::any(move |value, tx| {
                let i = (value.round() as usize).min(last);
                set.inspection()
                    .borrow_mut()
                    .transition(Event::Select(i), tx);
            }));
    }

    let pointer = state.clone();
    let hover = state.clone();
    let drag = state.clone();
    let focus = state.clone();
    let window = state.clone();
    let key = state.clone();
    owner
        .on_pointer_move_any(move |point, tx| {
            if point.pointer_kind() != PointerKind::Mouse || point.pressing {
                tx.live_only();
                return;
            }
            let event = pointer
                .pick(point.x, point.w)
                .map_or(Event::Leave, Event::Hover);
            pointer.inspection().borrow_mut().transition(event, tx);
        })
        .on_hover_change_any(move |inside, tx| {
            if !inside {
                hover.inspection().borrow_mut().transition(Event::Leave, tx);
            }
        })
        .on_drag_any(move |d, tx| {
            let event = if d.cancelled() {
                Event::Dismiss
            } else if d.phase == Phase::Up {
                let inside = (0.0..d.w).contains(&d.x) && (0.0..d.h).contains(&d.y);
                Event::Release(
                    if inside && !d.touch() && d.pointer_kind() == PointerKind::Mouse {
                        drag.pick(d.x, d.w)
                    } else {
                        None
                    },
                )
            } else {
                drag.pick(d.x, d.w).map_or(Event::Dismiss, Event::Scrub)
            };
            drag.inspection().borrow_mut().transition(event, tx);
        })
        .touch_drag_axis(true)
        .claims_drag_axis(true)
        .on_focus_change_any(move |focused, tx| {
            focus
                .inspection()
                .borrow_mut()
                .transition(if focused { Event::Focus } else { Event::Blur }, tx);
        })
        .on_window_focus_handler(BoolHandler::any(move |focused, tx| {
            if !focused {
                window
                    .inspection()
                    .borrow_mut()
                    .transition(Event::Dismiss, tx);
            }
        }))
        .on_key_any(move |event, tx| {
            if !event.mods.is_empty() {
                return false;
            }
            let mut inspection = key.inspection().borrow_mut();
            match event.key {
                Key::Escape if inspection.index().is_some() => {
                    inspection.transition(Event::Dismiss, tx)
                }
                Key::Left | Key::Right | Key::Up | Key::Down | Key::Home | Key::End
                    if last == 0 =>
                {
                    inspection.transition(Event::Select(0), tx);
                }
                _ => return false,
            }
            true
        })
}
