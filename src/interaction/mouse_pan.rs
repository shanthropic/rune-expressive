//! Promote a primary mouse drag to Rune's touch input at the host boundary.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use rune::machine::Effects;
use rune::{El, Mods, Phase, PointerButton, PointerInput, Runtime, TouchPhase};

// Rune 40da3c0, runtime/input/touch_machine.rs. The first move must cross
// Rune's own threshold immediately so a stationary mouse never arms a hold.
const TOUCH_SLOP: f32 = 8.0;

#[derive(Clone, Copy, Debug)]
struct Sample {
    point: [f32; 2],
    time: f64,
}

#[derive(Clone, Copy, Debug, Default)]
enum State {
    #[default]
    Idle,
    Pressed(Sample),
    Panning(Sample),
}

impl State {
    fn cancel(&mut self) -> Effects<(TouchPhase, Sample)> {
        match std::mem::take(self) {
            Self::Panning(last) => Effects::one((TouchPhase::Cancelled, last)),
            _ => Effects::none(),
        }
    }
}

fn step(
    state: &mut State,
    event: PointerInput,
    time: f64,
    axes: [bool; 2],
) -> Effects<(TouchPhase, Sample)> {
    let (phase, point) = match event {
        PointerInput::Down {
            x,
            y,
            button: PointerButton::Primary,
            mods,
        } if mods == Mods::default() => (Phase::Down, [x, y]),
        PointerInput::Move { x, y } => (Phase::Move, [x, y]),
        PointerInput::Up {
            x,
            y,
            button: PointerButton::Primary,
            ..
        } => (Phase::Up, [x, y]),
        // The mouse remains captured even outside the viewport.
        PointerInput::Leave | PointerInput::Wheel { .. } => return Effects::none(),
        _ => return state.cancel(),
    };
    if !time.is_finite() || !point.into_iter().all(f32::is_finite) {
        return state.cancel();
    }
    let current = Sample { point, time };
    match (*state, phase) {
        (State::Idle, Phase::Down) if axes != [false; 2] => {
            *state = State::Pressed(current);
        }
        (State::Pressed(origin), Phase::Move) => {
            let dx = point[0] - origin.point[0];
            let dy = point[1] - origin.point[1];
            let distance = dx.hypot(dy);
            if distance <= TOUCH_SLOP {
                return Effects::none();
            }
            // A drag on an unsupported axis stays with its original owner.
            let axis = usize::from(dy.abs() >= dx.abs());
            if !distance.is_finite() || !axes[axis] {
                return state.cancel();
            }
            *state = State::Panning(current);
            return Effects::two((TouchPhase::Started, origin), (TouchPhase::Moved, current));
        }
        (State::Panning(_), Phase::Move) => {
            *state = State::Panning(current);
            return Effects::one((TouchPhase::Moved, current));
        }
        (State::Panning(_), Phase::Up) => {
            *state = State::Idle;
            return Effects::one((TouchPhase::Ended, current));
        }
        _ => return state.cancel(),
    }
    Effects::none()
}

#[derive(Clone, Debug, Default)]
struct Region(Arc<()>);

#[derive(Debug, Default)]
struct Inner {
    region: Region,
    axes: Cell<[bool; 2]>,
    state: Cell<State>,
}

/// Optional mouse panning for a host that dispatches input to a [`Runtime`].
/// Retain one per scroll viewport. Clones share the binding and gesture.
///
/// Call [`Self::bind`] when building the viewport and [`Self::handle`] before
/// dispatching mouse input. Ordinary clicks, holds and small movements stay
/// mouse input. Once a drag crosses Rune's touch slop on an overflowing axis,
/// Rune takes over scrolling, fling velocity, resistance and spring-back.
///
/// Use on content with release-activated actions. A mouse down can already
/// have fired `press_on_down`, started a selection or grabbed a drag handle.
/// Exclude those presses at the host. The stock `rune::App` has no mutable
/// runtime input hook at this revision. The web playground uses [`Self::translate`]
/// at the canvas boundary instead.
#[derive(Clone, Debug, Default)]
pub struct MousePan(Rc<Inner>);

impl MousePan {
    pub fn new() -> Self {
        Self::default()
    }

    /// Observe the current scroll range without taking Rune's drag handler or
    /// requesting view rebuilds. Pass the viewport itself, after configuring it.
    #[must_use]
    pub fn bind(&self, viewport: El) -> El {
        let inner = self.0.clone();
        viewport
            .data(inner.region.clone())
            .chain_scroll_offset(move |pos| {
                inner
                    .axes
                    .set(pos.max.map(|max| max.is_finite() && max > 0.0));
            })
    }

    /// Filter mouse events in Rune view points, with monotonic times in seconds.
    /// Dispatch the original event only when this returns `false`. Keep mouse
    /// capture through release, even outside the viewport. Send `PointerInput::Cancel`
    /// on capture loss, focus loss or before a real touch takes over. Reserve
    /// touch ID `u64::MAX` for this adapter.
    #[must_use]
    pub fn handle<S: 'static>(&self, rt: &mut Runtime<S>, event: PointerInput, time: f64) -> bool {
        let state = self.0.state.get();
        if matches!(state, State::Idle) && !matches!(event, PointerInput::Down { .. }) {
            return false;
        }
        if !matches!(state, State::Panning(_)) {
            if rt.touching() || rt.pointer_locked() || rt.is_app_dragging() {
                self.0.state.set(State::Idle);
                return false;
            }
            if let PointerInput::Down { x, y, .. } = event {
                self.0.state.set(State::Idle);
                if self.0.axes.get() == [false; 2]
                    || !x.is_finite()
                    || !y.is_finite()
                    || !rt.element_at(x, y).is_some_and(|hit| {
                        hit.data::<Region>()
                            .is_some_and(|r| Arc::ptr_eq(&r.0, &self.0.region.0))
                    })
                {
                    return false;
                }
            }
        }
        self.translate(event, time, |phase, [x, y], t| {
            if phase == TouchPhase::Started {
                rt.cancel_pointer();
            }
            rt.touch(u64::MAX, phase, x, y, t);
            if phase == TouchPhase::Ended {
                rt.pointer_move(x, y);
            }
        })
    }

    /// Host bridge for an event loop that owns the runtime. Supply the captured
    /// mouse stream starting inside the bound viewport, in view points and seconds.
    /// Cancel the mouse press immediately before forwarding `Started`. Forward
    /// events synchronously in order with one contact ID. `true` consumes the
    /// mouse event. See [`Self::handle`] for cancellation and capture requirements.
    #[must_use]
    pub fn translate(
        &self,
        event: PointerInput,
        time: f64,
        mut send: impl FnMut(TouchPhase, [f32; 2], f64),
    ) -> bool {
        let mut state = self.0.state.get();
        let effects = step(&mut state, event, time, self.0.axes.get());
        self.0.state.set(state);
        let consumed = !effects.is_empty();
        for (phase, sample) in effects {
            send(phase, sample.point, sample.time);
        }
        consumed
    }
}
