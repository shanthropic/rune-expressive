//! Press lifecycles and independent touch-target arbitration for Material indications.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::{Rc, Weak};

const PRESS_EVENT_CAPACITY: usize = 16;

/// Identity of one press emitted by a [`PressInteractionSource`].
///
/// IDs are local to their source. Pair each [`PressInteraction::Released`] or
/// [`PressInteraction::Cancelled`] with the ID of its [`PressInteraction::Pressed`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PressId(u64);

/// One press lifecycle event, matching Compose's `PressInteraction` pairing contract.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PressInteraction {
    Pressed { id: PressId, position: [f32; 2] },
    Released { id: PressId, position: [f32; 2] },
    Cancelled { id: PressId, position: [f32; 2] },
}

/// Explicit component input for a [`PressInteractionSource`].
///
/// The button component wires ordinary activation automatically. Use this type when a host or
/// custom gesture owns press targeting, scroll handoff, modal capture, unmount, Escape, or pointer
/// cancellation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PressInput {
    Down([f32; 2]),
    Up(PressId),
    Cancel(PressId),
    CancelAll,
}

/// Bounded events and a recovery snapshot from one receiver poll.
///
/// When `dropped` is nonzero, `events` starts after lost entries; reconcile the indication with
/// `active` before applying those events.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PressEventBatch {
    pub events: Vec<PressInteraction>,
    pub dropped: u64,
    pub active: Vec<PressInteraction>,
}

struct QueuedPress {
    sequence: u64,
    interaction: PressInteraction,
}

#[derive(Default)]
struct PressInteractionState {
    next_id: u64,
    active: Vec<(PressId, [f32; 2])>,
    next_sequence: u64,
    events: VecDeque<QueuedPress>,
    next_receiver_id: u64,
    receivers: Vec<(u64, Weak<Cell<u64>>)>,
    drag_active: Option<PressId>,
}

/// Cloneable per-component press state and ordered interaction event source.
///
/// Emit events from component input handlers and share this source with the indication. The
/// standard button adapter uses Rune's passive press observer plus activation callback; custom
/// gesture hosts can use `handle_drag` or the explicit input methods.
#[derive(Clone, Default)]
pub struct PressInteractionSource(Rc<RefCell<PressInteractionState>>);

/// Independent event cursor for a [`PressInteractionSource`].
///
/// Each indication creates one receiver; polling one receiver does not consume another receiver's
/// events. The source drops events after all live receivers have advanced past them. Create the
/// receiver before feeding input so it observes the initial `Pressed` event.
pub struct PressInteractionReceiver {
    source: PressInteractionSource,
    next_sequence: Rc<Cell<u64>>,
    receiver_id: u64,
}

impl PressInteractionSource {
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an independent event cursor for an indication or other observer.
    pub fn subscribe(&self) -> PressInteractionReceiver {
        let mut state = self.0.borrow_mut();
        let next_sequence = Rc::new(Cell::new(state.next_sequence));
        let receiver_id = state.next_receiver_id;
        state.next_receiver_id = state
            .next_receiver_id
            .checked_add(1)
            .expect("press receiver identity exhausted");
        state
            .receivers
            .push((receiver_id, Rc::downgrade(&next_sequence)));
        PressInteractionReceiver {
            source: self.clone(),
            next_sequence,
            receiver_id,
        }
    }

    /// Applies an explicit host/component input event.
    pub fn input(&self, input: PressInput) -> Option<PressId> {
        match input {
            PressInput::Down(position) => self.press(position),
            PressInput::Up(id) => self.release(id).then_some(id),
            PressInput::Cancel(id) => self.cancel(id).then_some(id),
            PressInput::CancelAll => {
                self.cancel_all();
                None
            }
        }
    }

    /// Begins a press at finite component-local coordinates, returning its matching identity.
    /// Invalid coordinates are rejected without changing the source.
    pub fn press(&self, position: [f32; 2]) -> Option<PressId> {
        if !position.iter().all(|value| value.is_finite()) {
            return None;
        }
        let mut state = self.0.borrow_mut();
        let id = PressId(state.next_id);
        state.next_id = state
            .next_id
            .checked_add(1)
            .expect("press identity exhausted");
        state.active.push((id, position));
        Self::emit(&mut state, PressInteraction::Pressed { id, position });
        Some(id)
    }

    /// Ends exactly `id` as a release. Returns `false` if it is not active.
    pub fn release(&self, id: PressId) -> bool {
        self.finish(id, false)
    }

    /// Ends exactly `id` as a cancellation. Returns `false` if it is not active.
    pub fn cancel(&self, id: PressId) -> bool {
        self.finish(id, true)
    }

    /// Feeds the `Down`/`Move`/`Up` phases from a Rune `on_drag` handler.
    ///
    /// Rune sends a cancelled `Phase::Up` when its drag is taken by scrolling, an axis claim,
    /// focus loss, a modal, Escape, or pointer cancellation. This adapter makes those terminal
    /// paths emit [`PressInteraction::Cancelled`]. Use a dedicated source per element's existing
    /// Rune drag; attaching `on_drag` solely for this method changes touch arbitration because
    /// Rune treats every `on_drag` element as draggable.
    pub fn handle_drag(&self, drag: &rune::Drag) -> Option<PressId> {
        match drag.phase {
            rune::Phase::Down => {
                let previous = {
                    let mut state = self.0.borrow_mut();
                    state.drag_active.take()
                };
                if let Some(previous) = previous {
                    self.cancel(previous);
                }
                let id = self.press([drag.x, drag.y])?;
                self.0.borrow_mut().drag_active = Some(id);
                Some(id)
            }
            rune::Phase::Move => self.0.borrow().drag_active,
            rune::Phase::Up => {
                let id = {
                    let mut state = self.0.borrow_mut();
                    state.drag_active.take()
                }?;
                if drag.cancelled() {
                    self.cancel(id);
                } else {
                    self.release(id);
                }
                Some(id)
            }
        }
    }

    /// Cancels every active press, preserving start order in the event queue.
    pub fn cancel_all(&self) -> usize {
        let mut state = self.0.borrow_mut();
        state.drag_active = None;
        let active = std::mem::take(&mut state.active);
        let count = active.len();
        for (id, position) in active {
            Self::emit(&mut state, PressInteraction::Cancelled { id, position });
        }
        count
    }

    /// Whether this source currently has at least one active press.
    pub fn is_pressed(&self) -> bool {
        !self.0.borrow().active.is_empty()
    }

    /// Snapshot of active presses, in their start order.
    pub fn active(&self) -> Vec<PressInteraction> {
        self.0
            .borrow()
            .active
            .iter()
            .map(|&(id, position)| PressInteraction::Pressed { id, position })
            .collect()
    }

    fn finish(&self, id: PressId, cancelled: bool) -> bool {
        let mut state = self.0.borrow_mut();
        let Some(index) = state.active.iter().position(|(active, _)| *active == id) else {
            return false;
        };
        if state.drag_active == Some(id) {
            state.drag_active = None;
        }
        let (_, position) = state.active.remove(index);
        Self::emit(
            &mut state,
            if cancelled {
                PressInteraction::Cancelled { id, position }
            } else {
                PressInteraction::Released { id, position }
            },
        );
        true
    }

    fn emit(state: &mut PressInteractionState, interaction: PressInteraction) {
        let sequence = state.next_sequence;
        state.next_sequence = state
            .next_sequence
            .checked_add(1)
            .expect("press event sequence exhausted");
        state.events.push_back(QueuedPress {
            sequence,
            interaction,
        });
        if state.events.len() > PRESS_EVENT_CAPACITY {
            state.events.pop_front();
        }
        Self::prune(state);
    }

    fn prune(state: &mut PressInteractionState) {
        state
            .receivers
            .retain(|(_, receiver)| receiver.strong_count() != 0);
        let Some(minimum) = state
            .receivers
            .iter()
            .filter_map(|(_, receiver)| receiver.upgrade())
            .map(|cursor| cursor.get())
            .min()
        else {
            state.events.clear();
            return;
        };
        while state
            .events
            .front()
            .is_some_and(|event| event.sequence < minimum)
        {
            state.events.pop_front();
        }
    }
}

impl PressInteractionReceiver {
    /// Polls all events emitted since this receiver's previous poll.
    pub fn poll(&mut self) -> PressEventBatch {
        let mut state = self.source.0.borrow_mut();
        let cursor = self.next_sequence.get();
        let first = state
            .events
            .front()
            .map_or(state.next_sequence, |event| event.sequence);
        let dropped = first.saturating_sub(cursor);
        let events = state
            .events
            .iter()
            .filter(|event| event.sequence >= cursor)
            .map(|event| event.interaction)
            .collect();
        let active = state
            .active
            .iter()
            .map(|&(id, position)| PressInteraction::Pressed { id, position })
            .collect();
        self.next_sequence.set(state.next_sequence);
        PressInteractionSource::prune(&mut state);
        PressEventBatch {
            events,
            dropped,
            active,
        }
    }
}

impl Drop for PressInteractionReceiver {
    fn drop(&mut self) {
        let mut state = self.source.0.borrow_mut();
        state.receivers.retain(|(id, _)| *id != self.receiver_id);
        PressInteractionSource::prune(&mut state);
    }
}

/// Eligible rectangular hit geometry paired with an indication source.
///
/// Callers must already filter targets for Rune-presented visibility, clipping, z-order, modal,
/// inert, and disabled eligibility. This is lifecycle observation only; it does not dispatch or
/// consume Rune input.
#[derive(Clone)]
pub struct TouchPressCandidate {
    pub target: TouchTarget,
    pub interactions: PressInteractionSource,
}

impl TouchPressCandidate {
    pub fn new(target: TouchTarget, interactions: PressInteractionSource) -> Self {
        Self {
            target,
            interactions,
        }
    }
}

struct PendingTouch {
    source: PressInteractionSource,
    position: [f32; 2],
    candidate: usize,
}

/// Caller-fed touch indication lifecycle for one contact, without changing Rune gesture dispatch.
///
/// Begin with eligible touch candidates at down. On the host's tap-indication timeout call
/// `press_timeout_elapsed`; on a scroll handoff call `scroll_claimed`; then call `release` or
/// `cancel` at termination. A quick tap before the delay emits Pressed and Released together;
/// cancellation before the delay emits nothing. Keep one adapter per contact. Dropping it cancels
/// an emitted press. Rune itself does not expose these ordinary click-cancellation notifications.
#[derive(Default)]
pub struct TouchPressAdapter {
    pending: Option<PendingTouch>,
    active: Option<(PressInteractionSource, PressId, usize)>,
}

impl TouchPressAdapter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Selects a source by target arbitration and records a pending press.
    ///
    /// Candidate indices are front-to-back. The return only identifies which indication source to
    /// update; the host still forwards the original input to Rune's normal gesture pipeline.
    pub fn begin(&mut self, point: [f32; 2], candidates: &[TouchPressCandidate]) -> Option<usize> {
        if !point.iter().all(|value| value.is_finite()) {
            return None;
        }
        self.cancel();
        let mut best = None;
        let mut best_distance = f32::INFINITY;
        for (index, candidate) in candidates.iter().enumerate() {
            if let Some(distance) = candidate.target.hit_distance_squared(point)
                && distance < best_distance
            {
                best = Some(index);
                best_distance = distance;
            }
        }
        let index = best?;
        let target = &candidates[index];
        let position = target.target.local_point(point)?;
        self.pending = Some(PendingTouch {
            source: target.interactions.clone(),
            position,
            candidate: index,
        });
        Some(index)
    }

    /// Commits a pending press after the caller's tap-indication delay.
    pub fn press_timeout_elapsed(&mut self) -> Option<PressId> {
        let pending = self.pending.take()?;
        let id = pending.source.press(pending.position)?;
        self.active = Some((pending.source, id, pending.candidate));
        Some(id)
    }

    /// Ends a tap; a release before the delay emits a paired Pressed/Released immediately.
    pub fn release(&mut self) -> Option<PressId> {
        if let Some((source, id, _)) = self.active.take() {
            source.release(id);
            return Some(id);
        }
        let pending = self.pending.take()?;
        let id = pending.source.press(pending.position)?;
        pending.source.release(id);
        Some(id)
    }

    /// Cancels pending recognition or emits Cancelled for an already emitted press.
    pub fn cancel(&mut self) -> bool {
        let pending = self.pending.take().is_some();
        if let Some((source, id, _)) = self.active.take() {
            source.cancel(id);
            true
        } else {
            pending
        }
    }

    /// Records Rune's scroll recognizer taking the touch; it does not change Rune's scroll.
    pub fn scroll_claimed(&mut self) -> bool {
        self.cancel()
    }

    /// Candidate selected at down while this contact is still pending or pressed.
    pub fn candidate(&self) -> Option<usize> {
        self.active
            .as_ref()
            .map(|(_, _, index)| *index)
            .or_else(|| self.pending.as_ref().map(|pending| pending.candidate))
    }
}

impl Drop for TouchPressAdapter {
    fn drop(&mut self) {
        self.cancel();
    }
}

/// Rectangular touch-target geometry, independent of the element's painted shape.
///
/// Construction bounds and pointer coordinates use the same logical window units; the target
/// stores a local `[0, 0, width, height]` box and maps input points into it. Small targets expand
/// evenly to `minimum_size` in local logical units. Pass candidates front-to-back to
/// [`arbitrate_touch_target`]. This host-fed helper prefers direct hits over expanded hits, then
/// chooses the nearest expanded rectangle. It is not a full Compose/Rune tree hit test: callers
/// must supply targets already filtered for hierarchy, clips, transforms, visibility, z-order,
/// modal/inert/disabled state. Material's `minimumInteractiveComponentSize` is a separate layout
/// reservation, not this input expansion.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TouchTarget {
    bounds: [f32; 4],
    minimum_size: [f32; 2],
    /// Affine map `[a, b, tx, c, d, ty]` from input coordinates to local points.
    window_to_local: [f32; 6],
}

impl TouchTarget {
    /// Creates a translated target from input-space `[left, top, right, bottom]` bounds and a
    /// minimum local `[width, height]`.
    /// Returns `None` for non-finite, inverted, or negative geometry.
    pub fn new(bounds: [f32; 4], minimum_size: [f32; 2]) -> Option<Self> {
        (bounds.iter().all(|value| value.is_finite())
            && bounds[2] >= bounds[0]
            && bounds[3] >= bounds[1]
            && (bounds[2] - bounds[0]).is_finite()
            && (bounds[3] - bounds[1]).is_finite()
            && minimum_size
                .iter()
                .all(|value| value.is_finite() && *value >= 0.0))
        .then_some(Self {
            bounds: [0.0, 0.0, bounds[2] - bounds[0], bounds[3] - bounds[1]],
            minimum_size,
            window_to_local: [1.0, 0.0, -bounds[0], 0.0, 1.0, -bounds[1]],
        })
    }

    /// Creates a transformed target from local bounds and an input-to-local affine map.
    pub fn transformed(
        local_bounds: [f32; 4],
        minimum_size: [f32; 2],
        window_to_local: [f32; 6],
    ) -> Option<Self> {
        Self::new(local_bounds, minimum_size)?.with_window_to_local(window_to_local)
    }

    pub const fn bounds(self) -> [f32; 4] {
        self.bounds
    }

    pub const fn minimum_size(self) -> [f32; 2] {
        self.minimum_size
    }

    /// Replaces the default translation with an affine input-to-local transform.
    /// Bounds remain in the transformed component-local coordinate space.
    pub fn with_window_to_local(mut self, matrix: [f32; 6]) -> Option<Self> {
        let determinant = matrix[0] * matrix[4] - matrix[1] * matrix[3];
        (matrix.iter().all(|value| value.is_finite())
            && determinant.is_finite()
            && determinant != 0.0)
            .then(|| {
                self.window_to_local = matrix;
                self
            })
    }

    fn local_point(self, point: [f32; 2]) -> Option<[f32; 2]> {
        if !point.iter().all(|value| value.is_finite()) {
            return None;
        }
        let [a, b, tx, c, d, ty] = self.window_to_local;
        let local = [
            a * point[0] + b * point[1] + tx,
            c * point[0] + d * point[1] + ty,
        ];
        local.iter().all(|value| value.is_finite()).then_some(local)
    }

    fn hit_distance_squared(self, point: [f32; 2]) -> Option<f32> {
        let [x, y] = self.local_point(point)?;
        let [left, top, right, bottom] = self.bounds;
        if x >= left && x < right && y >= top && y < bottom {
            return Some(-1.0);
        }
        let width = right - left;
        let height = bottom - top;
        if width >= self.minimum_size[0] && height >= self.minimum_size[1] {
            return None;
        }
        let dx = if x < left {
            left - x
        } else if x >= right {
            x - right
        } else {
            0.0
        };
        let dy = if y < top {
            top - y
        } else if y >= bottom {
            y - bottom
        } else {
            0.0
        };
        let pad_x = ((self.minimum_size[0] - (right - left)) * 0.5).max(0.0);
        let pad_y = ((self.minimum_size[1] - (bottom - top)) * 0.5).max(0.0);
        if pad_x == 0.0 && pad_y == 0.0 {
            return None;
        }
        (dx <= pad_x && dy <= pad_y).then(|| dx.hypot(dy))
    }
}

#[cfg(test)]
#[path = "press_tests.rs"]
mod tests;

/// Returns the frontmost direct hit, or the nearest expanded hit if none is direct.
///
/// Candidates must already be filtered and ordered by the caller using the live UI hierarchy,
/// clipping, transforms, visibility, z-order, modal and enabled state. Equal-distance ties keep
/// the earlier candidate. Returns its index in `candidates`, or `None` when the point misses.
pub fn arbitrate_touch_target(point: [f32; 2], candidates: &[TouchTarget]) -> Option<usize> {
    let mut best = None;
    let mut best_distance = f32::INFINITY;
    for (index, &target) in candidates.iter().enumerate() {
        if let Some(distance) = target.hit_distance_squared(point)
            && distance < best_distance
        {
            best = Some(index);
            best_distance = distance;
        }
    }
    best
}
