// SPDX-License-Identifier: Apache-2.0

use rune::{BoolHandler, El, Key, PointerKind, Tx, TxHandler};

use super::layout::Bounds;
use super::{IntensityGrid, IntensityGridState};
use crate::LayoutDirection;

pub(super) type Position = (usize, usize);

fn available((r, c): Position, bounds: Bounds, mask: Option<&[bool]>) -> bool {
    mask.is_none_or(|mask| mask[r * bounds.columns + c])
}

fn vertical(
    (r, c): Position,
    mut rows: impl Iterator<Item = usize>,
    bounds: Bounds,
    mask: Option<&[bool]>,
) -> Option<Position> {
    for row in rows.by_ref() {
        if available((row, c), bounds, mask) {
            return Some((row, c));
        }
        // A shared column connects the two rows via horizontal arrows. Otherwise
        // cross to the nearest cell before a later same-column match can skip this row.
        let columns = (0..bounds.columns).filter(|&i| available((row, i), bounds, mask));
        if columns.clone().any(|i| available((r, i), bounds, mask)) {
            break;
        }
        if let Some(column) = columns.min_by_key(|&i| i.abs_diff(c)) {
            return Some((row, column));
        }
    }
    rows.map(|i| (i, c)).find(|&p| available(p, bounds, mask))
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Inspection {
    pub cursor: Position,
    hover: Option<Position>,
    keyboard: bool,
    held: bool,
}

impl Inspection {
    pub fn selected(self) -> Option<Position> {
        self.hover
            .or((self.keyboard || self.held).then_some(self.cursor))
    }

    pub fn keyboard(self) -> bool {
        self.keyboard && self.hover.is_none()
    }

    // A partial first week can have no cell at (0, 0). Prefer the earliest
    // populated column, keeping missing observations reachable within it.
    pub fn reconcile(&mut self, bounds: Bounds, mask: Option<&[bool]>) {
        self.hover = self.hover.filter(|&p| available(p, bounds, mask));
        if !available(self.cursor, bounds, mask) {
            self.held = false;
            self.cursor = (0..bounds.columns)
                .flat_map(|c| (0..bounds.rows).map(move |r| (r, c)))
                .find(|&p| available(p, bounds, mask))
                .expect("nonempty grid");
        }
    }

    pub fn remap(&mut self, axes: &[Vec<String>; 2], grid: &IntensityGrid<'_>) {
        let find = |(r, c): Position| {
            Some((
                grid.rows.iter().position(|label| label.key == axes[0][r])?,
                grid.columns
                    .iter()
                    .position(|label| label.key == axes[1][c])?,
            ))
        };
        self.hover = self.hover.and_then(find);
        if let Some(cursor) = find(self.cursor) {
            self.cursor = cursor;
        } else {
            self.cursor = (0, 0);
            self.held = false;
        }
    }

    fn dismiss(&mut self) {
        self.keyboard = false;
        self.held = false;
        self.hover = None;
    }

    fn key(&mut self, key: &Key, bounds: Bounds, mask: Option<&[bool]>) -> bool {
        let (r, c) = self.cursor;
        let rtl = bounds.direction == LayoutDirection::Rtl;
        let next = match key {
            Key::Escape if self.selected().is_some() => {
                self.dismiss();
                return true;
            }
            Key::Up => vertical(self.cursor, (0..r).rev(), bounds, mask),
            Key::Down => vertical(self.cursor, r + 1..bounds.rows, bounds, mask),
            Key::Left | Key::Right => {
                // Raw keys are physical; the data and Home/End are logical.
                if (*key == Key::Right) != rtl {
                    (c + 1..bounds.columns)
                        .map(|i| (r, i))
                        .find(|&p| available(p, bounds, mask))
                } else {
                    (0..c)
                        .rev()
                        .map(|i| (r, i))
                        .find(|&p| available(p, bounds, mask))
                }
            }
            Key::Home => (0..bounds.columns)
                .map(|i| (r, i))
                .find(|&p| available(p, bounds, mask)),
            Key::End => (0..bounds.columns)
                .rev()
                .map(|i| (r, i))
                .find(|&p| available(p, bounds, mask)),
            _ => return false,
        };
        if let Some(next) = next {
            self.cursor = next;
        }
        self.hover = None;
        self.held = false;
        self.keyboard = true;
        true
    }
}

impl IntensityGridState {
    fn inspect(&self, tx: &mut Tx, change: impl FnOnce(&mut Inspection, Bounds, Option<&[bool]>)) {
        if let Some(scene) = self.0.scene.borrow_mut().as_mut() {
            let before = scene.inspection;
            change(&mut scene.inspection, scene.bounds, scene.mask.as_deref());
            // Leaving a hover preview during a scroll must not pull the grid back.
            if scene.inspection.keyboard && !before.keyboard {
                scene.reveal(&self.0.host.key, tx);
            }
            if scene.inspection != before {
                return;
            }
        }
        tx.live_only();
    }

    pub(super) fn bind(&self, owner: El) -> El {
        let pointer = self.clone();
        let leave = self.clone();
        let tap = self.clone();
        let focus = self.clone();
        let window = self.clone();
        let key = self.clone();
        owner
            .on_pointer_move_any(move |point, tx| {
                if point.pointer_kind() != PointerKind::Mouse || point.pressing {
                    tx.live_only();
                    return;
                }
                pointer.inspect(tx, |input, bounds, mask| {
                    input.hover = bounds
                        .layout([point.w, point.h], bounds.scale)
                        .pick(point.x, point.y)
                        .filter(|&p| available(p, bounds, mask));
                });
            })
            .on_hover_change_any(move |inside, tx| {
                if !inside {
                    leave.inspect(tx, |input, _, _| input.hover = None);
                } else {
                    tx.live_only();
                }
            })
            // A completed press leaves drag arbitration and scroll cancellation to Rune.
            .chain_on_background_press(TxHandler::any(move |tx| {
                let Some(point) = tx.press_point() else {
                    tx.live_only();
                    return;
                };
                tap.inspect(tx, |input, bounds, mask| {
                    if let Some(cell) = bounds
                        .layout([point.w, point.h], bounds.scale)
                        .pick(point.x, point.y)
                        .filter(|&p| available(p, bounds, mask))
                    {
                        input.held = !input.held || input.cursor != cell;
                        input.cursor = cell;
                        input.hover = None;
                        input.keyboard = false;
                    }
                });
            }))
            .on_focus_change_any(move |focused, tx| {
                let visible = tx.focus_visible();
                focus.inspect(tx, |input, _, _| {
                    input.keyboard = focused && visible;
                    if input.keyboard {
                        input.hover = None;
                    }
                });
            })
            .on_window_focus_handler(BoolHandler::any(move |focused, tx| {
                if !focused {
                    window.inspect(tx, |input, _, _| input.dismiss());
                } else {
                    tx.live_only();
                }
            }))
            .on_key_any(move |event, tx| {
                if !event.mods.is_empty() {
                    return false;
                }
                let mut slot = key.0.scene.borrow_mut();
                let Some(scene) = slot.as_mut() else {
                    return false;
                };
                let before = scene.inspection;
                let handled = scene
                    .inspection
                    .key(&event.key, scene.bounds, scene.mask.as_deref());
                if handled && scene.inspection.keyboard() {
                    scene.reveal(&key.0.host.key, tx);
                }
                if handled && before == scene.inspection {
                    tx.live_only();
                }
                handled
            })
    }
}
