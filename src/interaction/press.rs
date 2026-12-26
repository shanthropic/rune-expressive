//! Press lifecycles and independent touch-target arbitration for Material indications.

use super::{RippleInteraction, StateLayer};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::{Rc, Weak};

use rune::Provided;

const PRESS_EVENT_CAPACITY: usize = 16;

/// Identity of one press emitted by a [`PressInteractionSource`].
///
/// IDs include their source. Pair each [`PressInteraction::Released`] or
/// [`PressInteraction::Cancelled`] with the ID of its [`PressInteraction::Pressed`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PressId {
    source: u64,
    serial: u64,
    center_on_measure: bool,
}

impl PressId {
    pub(super) fn precedes_or_matches(self, other: Self) -> bool {
        self.source == other.source && self.serial <= other.serial
    }

    /// A keyboard press that began before measurement. Its position is the
    /// center of the first measured visual. The queued coordinates are zero.
    pub fn center_on_measure(self) -> bool {
        self.center_on_measure
    }
}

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
/// `active` includes every physical contact, even if a newer press has already
/// finished its ripple. Use [`super::RippleState::poll_press_source`] for visual recovery.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PressEventBatch {
    pub events: Vec<PressInteraction>,
    pub dropped: u64,
    pub active: Vec<PressInteraction>,
}

impl PressInteraction {
    pub fn id(self) -> PressId {
        match self {
            Self::Pressed { id, .. } | Self::Released { id, .. } | Self::Cancelled { id, .. } => id,
        }
    }
}

impl RippleInteraction {
    /// The interaction kind, independent of whether it contributes a visible layer.
    pub fn layer(self) -> StateLayer {
        self.identity().0
    }

    pub(super) fn identity(self) -> (StateLayer, u64) {
        match self {
            Self::Press(press) => (StateLayer::Pressed, press.id().serial),
            Self::HoverEntered(id) | Self::HoverExited(id) => (StateLayer::Hovered, id),
            Self::Focused(id) | Self::Unfocused(id) => (StateLayer::Focused, id),
            Self::DragStarted(id) | Self::DragStopped(id) | Self::DragCancelled(id) => {
                (StateLayer::Dragged, id)
            }
        }
    }

    fn press(self) -> Option<PressInteraction> {
        if let Self::Press(press) = self {
            Some(press)
        } else {
            None
        }
    }
}

/// Ordered events and final active starts for one independent subscriber.
/// The snapshot is in original start order and includes all held contacts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InteractionBatch {
    pub events: Vec<RippleInteraction>,
    pub dropped: u64,
    pub active: Vec<RippleInteraction>,
}

#[derive(Default)]
struct PressInteractionState {
    // Only the most recent press can sustain a ripple. Releasing it never
    // promotes an older contact that is still in `active`.
    ripple_press: Option<PressId>,
    active: Vec<RippleInteraction>,
    next_sequence: u64,
    events: VecDeque<RippleInteraction>,
    receivers: Vec<Weak<Cell<u64>>>,
    drag_active: Option<PressId>,
}

/// Shared ordered source for press, hover, focus and drag interactions.
/// Pair each terminal with its start ID on the same source.
///
/// Emit events from component input handlers and share this source with the indication. The
/// standard button adapter uses Rune's passive press-ownership observer plus activation callback; custom
/// gesture hosts can use `handle_drag` or the explicit input methods.
// Rune's retained handle gives each source a stable ID even after its storage
// is reused. A delayed terminal must never match the next source's first press.
#[derive(Clone)]
pub struct PressInteractionSource(Provided<RefCell<PressInteractionState>>);

impl Default for PressInteractionSource {
    fn default() -> Self {
        Self(Provided::new(RefCell::default()))
    }
}

/// Independent event cursor for a [`PressInteractionSource`].
///
/// Each indication creates one receiver; polling one receiver does not consume another receiver's
/// events. The source drops events after all live receivers have advanced past them. Create the
/// receiver before feeding input so it observes the initial `Pressed` event.
pub struct PressInteractionReceiver {
    source: PressInteractionSource,
    next_sequence: Rc<Cell<u64>>,
    first_id: u64,
    inherited: [Option<u64>; 2],
    seed_pending: bool,
}

impl PressInteractionSource {
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an independent event cursor for an indication or other observer.
    pub fn subscribe(&self) -> PressInteractionReceiver {
        self.subscribe_with_input(None, None)
    }

    // A new visual on the same target inherits its live hover and focus in
    // original start order. Other observers must not see a second start.
    pub(super) fn subscribe_with_input(
        &self,
        hover: Option<u64>,
        focus: Option<u64>,
    ) -> PressInteractionReceiver {
        let mut state = self.0.borrow_mut();
        let next_sequence = Rc::new(Cell::new(state.next_sequence));
        state.receivers.push(Rc::downgrade(&next_sequence));
        PressInteractionReceiver {
            source: self.clone(),
            next_sequence,
            first_id: state.next_sequence,
            inherited: [hover, focus],
            seed_pending: hover.is_some() || focus.is_some(),
        }
    }

    pub(super) fn same_source(&self, other: &Self) -> bool {
        self.0.ptr_eq(&other.0)
    }

    pub(crate) fn source_id(&self) -> u64 {
        self.0.id()
    }

    /// Tracks all active starts, including kinds suppressed by the current indication.
    pub fn is_active(&self, kind: StateLayer) -> bool {
        self.0
            .borrow()
            .active
            .iter()
            .any(|start| start.layer() == kind)
    }

    /// Active starts in emission order. Choose the newest eligible start for elevation.
    pub fn active_interactions(&self) -> Vec<RippleInteraction> {
        self.0.borrow().active.clone()
    }

    pub fn hover_enter(&self) -> u64 {
        self.begin(RippleInteraction::HoverEntered)
    }
    pub fn hover_exit(&self, id: u64) -> bool {
        self.end(RippleInteraction::HoverExited(id))
    }
    pub fn focus(&self) -> u64 {
        self.begin(RippleInteraction::Focused)
    }
    pub fn unfocus(&self, id: u64) -> bool {
        self.end(RippleInteraction::Unfocused(id))
    }
    pub fn drag_start(&self) -> u64 {
        self.begin(RippleInteraction::DragStarted)
    }
    pub fn drag_stop(&self, id: u64) -> bool {
        self.end(RippleInteraction::DragStopped(id))
    }
    pub fn drag_cancel(&self, id: u64) -> bool {
        self.end(RippleInteraction::DragCancelled(id))
    }

    fn begin(&self, start: impl FnOnce(u64) -> RippleInteraction) -> u64 {
        let mut state = self.0.borrow_mut();
        // The start's sequence number also locates it relative to a receiver's lost prefix.
        let id = state.next_sequence;
        let event = start(id);
        if let RippleInteraction::Press(press) = event {
            state.ripple_press = Some(press.id());
        }
        state.active.push(event);
        Self::emit(&mut state, event);
        id
    }

    fn end(&self, event: RippleInteraction) -> bool {
        let mut state = self.0.borrow_mut();
        let Some(index) = state
            .active
            .iter()
            .position(|start| start.identity() == event.identity())
        else {
            return false;
        };
        state.active.remove(index);
        Self::emit(&mut state, event);
        true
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
        Some(self.start_press(position, false))
    }

    // Keyboard activation can precede the first measurement. Keep its position
    // deferred in the same ordered queue as pointer, hover and focus events.
    pub(super) fn press_before_measurement(&self) -> PressId {
        self.start_press([0.0; 2], true)
    }

    fn start_press(&self, position: [f32; 2], center_on_measure: bool) -> PressId {
        let id = |serial| PressId {
            source: self.0.id(),
            serial,
            center_on_measure,
        };
        id(self.begin(|serial| {
            PressInteraction::Pressed {
                id: id(serial),
                position,
            }
            .into()
        }))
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
        state.ripple_press = None;
        let mut count = 0;
        let active = std::mem::take(&mut state.active);
        for start in active {
            if let RippleInteraction::Press(PressInteraction::Pressed { id, position }) = start {
                Self::emit(
                    &mut state,
                    PressInteraction::Cancelled { id, position }.into(),
                );
                count += 1;
            } else {
                state.active.push(start);
            }
        }
        count
    }

    pub fn is_pressed(&self) -> bool {
        self.is_active(StateLayer::Pressed)
    }

    // Hosts can end a press through the shared source before its input
    // observer sees the terminal event. Another contact may still be active.
    pub(crate) fn has_press(&self, id: PressId) -> bool {
        self.0
            .borrow()
            .active
            .iter()
            .any(|start| start.press().is_some_and(|press| press.id() == id))
    }

    /// Snapshot of active presses, in their start order.
    pub fn active(&self) -> Vec<PressInteraction> {
        self.0
            .borrow()
            .active
            .iter()
            .copied()
            .filter_map(RippleInteraction::press)
            .collect()
    }

    fn finish(&self, id: PressId, cancelled: bool) -> bool {
        let mut state = self.0.borrow_mut();
        let Some(index) = state
            .active
            .iter()
            .position(|start| start.press().is_some_and(|press| press.id() == id))
        else {
            return false;
        };
        if state.drag_active == Some(id) {
            state.drag_active = None;
        }
        if state.ripple_press == Some(id) {
            state.ripple_press = None;
        }
        let RippleInteraction::Press(PressInteraction::Pressed { position, .. }) =
            state.active.remove(index)
        else {
            unreachable!("only active starts are stored")
        };
        let event = if cancelled {
            PressInteraction::Cancelled { id, position }
        } else {
            PressInteraction::Released { id, position }
        };
        Self::emit(&mut state, event.into());
        true
    }

    fn emit(state: &mut PressInteractionState, event: RippleInteraction) {
        state.next_sequence = state
            .next_sequence
            .checked_add(1)
            .expect("interaction sequence exhausted");
        state.events.push_back(event);
        if state.events.len() > PRESS_EVENT_CAPACITY {
            state.events.pop_front();
        }
        Self::prune(state);
    }

    fn prune(state: &mut PressInteractionState) {
        let mut minimum = state.next_sequence;
        state.receivers.retain(|cursor| {
            let Some(cursor) = cursor.upgrade() else {
                return false;
            };
            minimum = minimum.min(cursor.get());
            true
        });
        let first = state.next_sequence - state.events.len() as u64;
        state.events.drain(..minimum.saturating_sub(first) as usize);
    }
}

impl PressInteractionReceiver {
    // A replacement indication can inherit focus or hover with an empty queue.
    pub(super) fn has_pending(&self) -> bool {
        self.seed_pending || self.next_sequence.get() != self.source.0.borrow().next_sequence
    }

    /// Polls only press events. All interaction kinds share the bounded queue.
    pub fn poll(&mut self) -> PressEventBatch {
        let (batch, cursor) = self.snapshot(0);
        self.commit(cursor);
        PressEventBatch {
            dropped: batch.dropped,
            events: batch
                .events
                .into_iter()
                .filter_map(RippleInteraction::press)
                .collect(),
            active: batch
                .active
                .into_iter()
                .filter_map(RippleInteraction::press)
                .collect(),
        }
    }

    /// Polls all kinds, advancing the same cursor as [`Self::poll`].
    pub fn poll_interactions(&mut self) -> InteractionBatch {
        let (batch, next_sequence) = self.peek();
        self.commit(next_sequence);
        batch
    }

    /// Snapshot without consuming. A failed frame can retry the same batch.
    pub(crate) fn peek(&self) -> (InteractionBatch, u64) {
        self.snapshot(self.first_id)
    }

    /// Recover any missing starts before replaying the retained queue. A press
    /// whose start was already delivered can never be restarted by overflow.
    pub(super) fn peek_ripple(&self) -> (InteractionBatch, u64) {
        let (mut batch, cursor) = self.peek();
        if batch.dropped > 0 {
            let start = self.next_sequence.get();
            let missed = start..start + batch.dropped;
            let ripple_press = self.source.0.borrow().ripple_press;
            batch.active.retain(|start| match start {
                RippleInteraction::Press(press) => {
                    Some(press.id()) == ripple_press && missed.contains(&press.id().serial)
                }
                _ => start.identity().1 < missed.end,
            });
        } else if self.seed_pending {
            let inherited = batch
                .active
                .iter()
                .copied()
                .take_while(|start| start.identity().1 < self.first_id);
            batch.events.splice(..0, inherited);
        }
        (batch, cursor)
    }

    // The start may have reached the visual directly, before the receiver
    // advanced at all. The source still knows whether it was superseded or ended.
    pub(super) fn finished_press(&self, id: PressId) -> bool {
        self.source.0.id() == id.source && self.source.0.borrow().ripple_press != Some(id)
    }

    // Press-only callers historically receive all active contacts. Fresh visuals
    // only observe starts since subscription and their own inherited input.
    fn snapshot(&self, first_id: u64) -> (InteractionBatch, u64) {
        let state = self.source.0.borrow();
        let cursor = self.next_sequence.get();
        let first = state.next_sequence - state.events.len() as u64;
        let events = state
            .events
            .iter()
            .skip(cursor.saturating_sub(first) as usize)
            .copied()
            .collect();
        let batch = InteractionBatch {
            events,
            dropped: first.saturating_sub(cursor),
            active: state
                .active
                .iter()
                .copied()
                .filter(|event| {
                    let id = event.identity().1;
                    id >= first_id || self.inherited.contains(&Some(id))
                })
                .collect(),
        };
        (batch, state.next_sequence)
    }

    pub(crate) fn commit(&mut self, next_sequence: u64) {
        self.seed_pending = false;
        self.next_sequence.set(next_sequence);
        PressInteractionSource::prune(&mut self.source.0.borrow_mut());
    }
}

impl Drop for PressInteractionReceiver {
    fn drop(&mut self) {
        self.next_sequence.set(self.source.0.borrow().next_sequence);
        PressInteractionSource::prune(&mut self.source.0.borrow_mut());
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
/// an emitted press. Standard buttons use Rune's `on_pressing_change` notifications;
/// this explicit adapter remains available for host-owned gestures and target arbitration.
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
    /// Candidates are front-to-back, as in [`arbitrate_touch_target`]. Expanded hits keep the
    /// unclamped local press position, which can lie outside the target. The host still forwards
    /// the original input to Rune's normal gesture pipeline.
    pub fn begin(&mut self, point: [f32; 2], candidates: &[TouchPressCandidate]) -> Option<usize> {
        if !point.iter().all(|value| value.is_finite()) {
            return None;
        }
        self.cancel();
        let (index, position) = best_touch_hit(point, candidates.iter().map(|c| c.target))?;
        *self = Self::pending(&candidates[index].interactions, position, index);
        Some(index)
    }

    // A Rune hit has already passed arbitration. Keep the original visual-local
    // position until the tap succeeds or the press delay elapses.
    pub(crate) fn pending(
        source: &PressInteractionSource,
        position: [f32; 2],
        index: usize,
    ) -> Self {
        Self {
            pending: Some(PendingTouch {
                source: source.clone(),
                position,
                candidate: index,
            }),
            active: None,
        }
    }

    pub(crate) fn active_id(&self) -> Option<PressId> {
        self.active.as_ref().map(|(_, id, _)| *id)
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
/// Both constructors take `[left, top, right, bottom]` bounds. Convert Rune rectangles from
/// `[x, y, width, height]` to `[x, y, x + width, y + height]` first. Each target maps window
/// points into a normalized local `[0, 0, width, height]` box. Small targets expand
/// evenly to `minimum_size` in local logical units. Pass candidates front-to-back to
/// [`arbitrate_touch_target`]. Callers must filter targets for hierarchy, clips, transforms,
/// visibility, z-order and modal/inert/disabled state. Material's `minimumInteractiveComponentSize`
/// reserves layout space independently of this input expansion.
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
    /// Returns `None` for non-finite geometry, inverted bounds or a negative minimum size.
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

    /// Uses `[left, top, right, bottom]` only for the local width and height. The supplied
    /// [window-to-local map](Self::with_window_to_local) replaces the translation in [`Self::new`].
    /// For example, `new([10, 20, 30, 40], min)` is equivalent to
    /// `transformed([0, 0, 20, 20], min, [1, 0, -10, 0, 1, -20])`.
    pub fn transformed(
        bounds: [f32; 4],
        minimum_size: [f32; 2],
        window_to_local: [f32; 6],
    ) -> Option<Self> {
        Self::new(bounds, minimum_size)?.with_window_to_local(window_to_local)
    }

    /// The normalized local box `[0, 0, width, height]` before expansion.
    pub const fn bounds(self) -> [f32; 4] {
        self.bounds
    }

    pub const fn minimum_size(self) -> [f32; 2] {
        self.minimum_size
    }

    /// Replaces the entire transform. The matrix `[a, b, tx, c, d, ty]` maps window `(x, y)`
    /// directly to `(a*x + b*y + tx, c*x + d*y + ty)` in the normalized local box.
    /// Its entries and determinant must be finite, with a nonzero determinant.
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

    fn hit_distance_squared(self, [x, y]: [f32; 2]) -> Option<f32> {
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
        let pad_x = ((self.minimum_size[0] - width) * 0.5).max(0.0);
        let pad_y = ((self.minimum_size[1] - height) * 0.5).max(0.0);
        if pad_x == 0.0 && pad_y == 0.0 {
            return None;
        }
        (dx <= pad_x && dy <= pad_y).then_some(dx * dx + dy * dy)
    }
}

#[cfg(test)]
#[path = "press_tests.rs"]
mod tests;

/// Returns the frontmost direct hit, or the nearest expanded hit if none is direct.
///
/// Direct hits exclude the right and bottom edges. Expansion includes its outer edges and
/// ranks candidates by squared distance to the unexpanded box in each target's local units.
/// Candidates must already be filtered and ordered by the caller using the live UI hierarchy,
/// clipping, transforms, visibility, z-order, modal and enabled state. Equal-distance ties keep
/// the earlier candidate. Returns its index in `candidates`, or `None` when the point misses.
pub fn arbitrate_touch_target(point: [f32; 2], candidates: &[TouchTarget]) -> Option<usize> {
    best_touch_hit(point, candidates.iter().copied()).map(|(index, _)| index)
}

fn best_touch_hit(
    point: [f32; 2],
    targets: impl Iterator<Item = TouchTarget>,
) -> Option<(usize, [f32; 2])> {
    let mut best = None;
    let mut best_distance = f32::INFINITY;
    for (index, target) in targets.enumerate() {
        let Some(position) = target.local_point(point) else {
            continue;
        };
        if let Some(distance) = target.hit_distance_squared(position)
            && distance < best_distance
        {
            best = Some((index, position));
            if distance < 0.0 {
                break;
            }
            best_distance = distance;
        }
    }
    best
}
