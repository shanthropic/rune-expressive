// SPDX-License-Identifier: Apache-2.0

use rune::{
    BoolHandler, Direction, El, Key, LiveRegion, Phase, PointerKind, StepHandler, Tx, ValueHandler,
};

use super::{ChartPoint, PointChart, PointState, Space};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Mode {
    #[default]
    Idle,
    Hover(usize),
    Scrub(usize),
    Keyboard,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Inspection {
    mode: Mode,
    cursor: Option<usize>,
    held: Option<usize>,
}

impl Inspection {
    pub fn index(self) -> Option<usize> {
        match self.mode {
            Mode::Idle => self.held,
            Mode::Hover(i) | Mode::Scrub(i) => Some(i),
            Mode::Keyboard => self.cursor,
        }
    }

    pub fn keyboard(self) -> bool {
        self.mode == Mode::Keyboard
    }

    pub fn remap(&mut self, keys: &[String], points: &[ChartPoint], old_rest: usize, rest: usize) {
        let find = |i| {
            let key = keys.get(i)?;
            points.iter().position(|p| &p.label.key == key)
        };
        if find(old_rest) != Some(rest) {
            self.held = None;
        }
        self.held = self.held.and_then(find);
        self.cursor = self.cursor.and_then(find);
        self.mode = match self.mode {
            Mode::Hover(i) => find(i).map_or(Mode::Idle, Mode::Hover),
            Mode::Scrub(i) => find(i).map_or(Mode::Idle, Mode::Scrub),
            Mode::Keyboard if self.cursor.is_some() => Mode::Keyboard,
            _ => Mode::Idle,
        };
    }

    fn select(&mut self, index: usize) {
        self.mode = Mode::Keyboard;
        self.cursor = Some(index);
    }

    fn dismiss(&mut self) {
        self.mode = Mode::Idle;
        self.held = None;
    }
}

impl PointState {
    fn input(&self, tx: &mut Tx, apply: impl FnOnce(&mut Inspection, usize, usize)) {
        let scene = self.0.scene.borrow();
        let Some(s) = scene.as_ref() else { return };
        let mut next = self.0.inspection.get();
        apply(&mut next, s.resting, s.keys.len() - 1);
        if self.0.inspection.replace(next) == next {
            tx.live_only();
        }
    }

    fn pick(&self, x: f32, width: f32) -> Option<usize> {
        let layout = self.0.scene.borrow().as_ref()?.layout;
        let bounds = layout.bounds([width, layout.height]);
        bounds.bands.pick(x - bounds.origin)
    }
}

pub(super) fn bind(
    owner: El,
    state: &PointState,
    chart: &PointChart<'_>,
    rtl: bool,
    accessible: Vec<String>,
    selected: usize,
) -> El {
    let mut owner = owner
        .label(chart.title.clone())
        .disabled(!chart.enabled)
        .focusable(chart.enabled)
        .dir(if rtl { Direction::Rtl } else { Direction::Ltr });
    let last = chart.points.len() - 1;
    if !chart.enabled || last == 0 {
        owner = super::static_plot(owner, &accessible, None);
        if !chart.enabled {
            return owner;
        }
    } else {
        let step = state.clone();
        let limit = state.clone();
        let set = state.clone();
        // Rune mirrors horizontal steps once. The advertised range and Home/End
        // stay in the caller's data order in both layout directions.
        owner = owner
            .role("slider")
            .range_value(selected as f64, 0., last as f64)
            .range_step(1.)
            .a11y_value(accessible[selected].clone())
            .on_step_handler(StepHandler::any(move |delta, tx| {
                step.input(tx, |s, rest, last| {
                    let current = s.index().unwrap_or(rest);
                    s.select(current.saturating_add_signed(delta as isize).min(last));
                });
            }))
            .on_step_limit_handler(BoolHandler::any(move |end, tx| {
                limit.input(tx, |s, _, last| s.select(if end { last } else { 0 }));
            }))
            .on_set_value_handler(ValueHandler::any(move |value, tx| {
                if value.is_finite() {
                    set.input(tx, |s, _, last| {
                        s.select((value.round() as usize).min(last))
                    });
                }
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
            let pick = pointer.pick(point.x, point.w);
            pointer.input(tx, |s, _, _| {
                if matches!(s.mode, Mode::Idle | Mode::Hover(_)) {
                    s.mode = pick.map_or(Mode::Idle, Mode::Hover);
                }
            });
        })
        .on_hover_change_any(move |inside, tx| {
            if !inside {
                hover.input(tx, |s, _, _| {
                    if matches!(s.mode, Mode::Hover(_)) {
                        s.mode = Mode::Idle;
                    }
                });
            }
        })
        .on_drag_any(move |d, tx| {
            let pick = drag.pick(d.x, d.w);
            // A tap also receives a non-cancelled Up. Remember horizontal travel
            // so a scrub ending on the held interval does not toggle it off.
            if d.phase == Phase::Down {
                d.data = 0.;
            }
            if d.dx.abs() > Space::Space100.dp() {
                d.data = 1.;
            }
            let mut committed = None;
            drag.input(tx, |s, rest, _| {
                if d.cancelled() {
                    s.mode = Mode::Idle;
                    if d.escaped() {
                        s.dismiss();
                    }
                } else if d.phase != Phase::Up {
                    s.mode = pick.map_or(Mode::Idle, Mode::Scrub);
                } else if matches!(s.mode, Mode::Scrub(_)) {
                    let inside = (0.0..d.w).contains(&d.x) && (0.0..d.h).contains(&d.y);
                    s.mode = Mode::Idle;
                    if d.touch()
                        && (inside || d.data != 0.)
                        && let Some(i) = pick
                    {
                        let previous = s.held;
                        s.held = if d.data == 0. && s.held == Some(i) {
                            None
                        } else {
                            Some(i)
                        };
                        if s.held != previous {
                            committed = Some(s.held.unwrap_or(rest));
                        }
                    } else if inside && d.pointer_kind() == PointerKind::Mouse {
                        s.mode = pick.map_or(Mode::Idle, Mode::Hover);
                    }
                }
            });
            if let Some(phrase) = committed.and_then(|i| accessible.get(i)) {
                tx.announce(phrase.clone(), LiveRegion::Polite);
            }
        })
        .touch_drag_axis(true)
        .claims_drag_axis(true)
        .on_focus_change_any(move |focused, tx| {
            let visible = tx.focus_visible();
            focus.input(tx, |s, rest, _| {
                if focused && visible {
                    s.select(s.cursor.or(s.held).unwrap_or(rest));
                } else if !focused && s.keyboard() {
                    s.mode = Mode::Idle;
                }
            });
        })
        .on_window_focus_handler(BoolHandler::any(move |focused, tx| {
            if !focused {
                window.input(tx, |s, _, _| s.mode = Mode::Idle);
            }
        }))
        .on_key_any(move |event, tx| {
            if !event.mods.is_empty() {
                return false;
            }
            match event.key {
                Key::Escape if key.0.inspection.get().index().is_some() => {
                    key.input(tx, |s, _, _| s.dismiss())
                }
                Key::Left | Key::Right | Key::Up | Key::Down | Key::Home | Key::End
                    if last == 0 =>
                {
                    key.input(tx, |s, _, _| s.select(0))
                }
                _ => return false,
            }
            true
        })
}
