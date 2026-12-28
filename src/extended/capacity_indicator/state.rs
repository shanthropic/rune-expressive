// SPDX-License-Identifier: Apache-2.0

use super::geometry::{Frame, Style};
use super::{CapacityIndicatorError as Error, CapacitySegment};
use crate::extended::visualization::{
    Host,
    motion::{Clock, Transition, mix},
};
use crate::{ChipState, MotionRole, MotionScheme};
use rune::{BoolHandler, El, Key, KeyEvent, PointerEvent, PointerKind, Tx, TxHandler};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

/// Retain one state per mounted view. Clones share the same plot and controls.
#[derive(Clone, Default)]
pub struct CapacityIndicatorState(pub(super) Rc<Inner>);

#[derive(Default)]
pub(super) struct Inner {
    pub host: Host,
    pub chips: RefCell<HashMap<String, LegendChip>>,
    inspection: RefCell<Inspection>,
    pub scene: RefCell<Option<Scene>>,
}

pub(super) struct LegendChip {
    pub state: ChipState,
    pub target: String,
}

#[derive(Clone, Default)]
pub(super) struct Inspection {
    pub pin: Option<String>,
    hover: Option<String>,
    focus: Option<String>,
    pointer: Option<PointerEvent>,
    dismissed_at: Option<[f32; 2]>,
}

impl Inspection {
    pub fn selected(&self) -> Option<&str> {
        self.hover
            .as_deref()
            .or(self.focus.as_deref())
            .or(self.pin.as_deref())
    }

    fn dismiss(&mut self) {
        self.dismissed_at = self.pointer.map(|p| [p.window_x, p.window_y]);
        self.pointer = None;
        self.pin = None;
        self.hover = None;
        self.focus = None;
    }

    fn toggle(&mut self, key: &str) {
        if self.pin.as_deref() == Some(key) {
            self.dismiss();
        } else {
            if self.hover.as_deref() != Some(key) {
                self.hover = None;
                self.pointer = None;
            }
            if self.focus.as_deref() != Some(key) {
                self.focus = None;
            }
            self.pin = Some(key.to_owned());
        }
    }
}

pub(super) struct Scene {
    keys: Vec<String>,
    style: Style,
    frame: Transition<Frame>,
    emphasis: Transition<Vec<f32>>,
    selection: Option<(usize, bool)>,
    scheme: MotionScheme,
    lanes: usize,
    stagger: Duration,
}

impl Scene {
    pub fn draw(&self, buffer: rune::Shape, size: [f32; 2], scale: f32) -> rune::Shape {
        self.style.draw(
            buffer,
            size,
            scale,
            &self.frame.current,
            &self.emphasis.current,
            self.selection,
        )
    }

    fn compatible(&self, style: &Style, segments: &[CapacitySegment]) -> bool {
        self.style.layout == style.layout && self.keys.iter().eq(segments.iter().map(|s| &s.key))
    }

    fn pick(&self, point: PointerEvent) -> Option<&str> {
        let owner = self
            .style
            .pick([point.w, point.h], &self.frame.current, point.x, point.y)?;
        self.keys.get(owner).map(String::as_str)
    }

    fn update(
        &mut self,
        style: Style,
        frame: Frame,
        emphasis: Vec<f32>,
        selection: Option<(usize, bool)>,
        reduced: bool,
    ) -> bool {
        let mut redraw = self.style != style || self.selection != selection;
        self.selection = selection;
        self.style = style;
        if self.frame.target != frame {
            self.lanes = self.frame.current.lanes(&frame);
            self.stagger =
                Duration::from_millis((8 * self.lanes.saturating_sub(1)).min(144) as u64);
            self.frame.retarget(frame, MotionRole::DefaultSpatial);
            if self.frame.target == self.frame.current {
                self.frame.finish();
            }
        }
        if self.emphasis.target != emphasis {
            self.emphasis.retarget(emphasis, MotionRole::FastEffects);
            if self.emphasis.current == self.emphasis.target {
                self.emphasis.finish();
            }
        }
        if reduced {
            redraw |= self.frame.current != self.frame.target
                || self.emphasis.current != self.emphasis.target;
            self.frame.finish();
            self.emphasis.finish();
        }
        redraw
    }
}

impl CapacityIndicatorState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Release data, selection and child interaction state when removing the view.
    pub fn clear(&self) {
        self.0.host.clear();
        self.0.scene.take();
        self.0.inspection.take();
        for chip in self.0.chips.take().into_values() {
            chip.state.clear();
        }
    }

    /// Advance plot and chip feedback. Return the combined rebuild flag to Rune.
    pub fn poll(&self, tx: &mut Tx) -> Result<bool, Error> {
        let host = &self.0.host;
        if !host.visible(tx) {
            return Ok(false);
        }
        let mut scene = self.0.scene.borrow_mut();
        let Some(s) = scene.as_mut() else {
            return Ok(false);
        };
        let clock = Clock::new(tx, &s.scheme)?;
        let frame = clock.staggered(&s.frame, tx, s.lanes, s.stagger, Frame::interpolate)?;
        let dim = clock.tween(&s.emphasis, tx, |a, b, t| {
            a.iter().zip(b).map(|(a, b)| mix(a, b, t)).collect()
        })?;
        let mut rebuild = false;
        for chip in self.0.chips.borrow().values() {
            rebuild |= chip.state.poll(tx)?;
        }
        host.poll(tx, &s.scheme)?;
        if frame.is_some() || dim.is_some() {
            s.frame.publish(frame, clock.now.saturating_sub(s.stagger));
            s.emphasis.publish(dim, clock.now);
            host.revision.bump();
            let mut inspection = self.0.inspection.borrow_mut();
            if let Some(point) = inspection.pointer {
                let key = s.pick(point);
                if inspection.hover.as_deref() != key {
                    inspection.hover = key.map(str::to_owned);
                    rebuild = true;
                }
            }
        }
        Ok(rebuild)
    }

    // A resting mouse can cross a moving boundary without a new pointer
    // event. Resolve it against the frame this build will actually display.
    pub(super) fn inspection(
        &self,
        segments: &[CapacitySegment],
        enabled: bool,
        style: &Style,
        target: &Frame,
        reduced: bool,
    ) -> Inspection {
        if !enabled || segments.is_empty() {
            return Inspection::default();
        }
        let mut input = self.0.inspection.borrow().clone();
        for key in [&mut input.pin, &mut input.focus, &mut input.hover] {
            if key
                .as_ref()
                .is_some_and(|k| !segments.iter().any(|s| s.key == *k))
            {
                *key = None;
            }
        }
        if let Some(p) = input.pointer {
            let scene = self.0.scene.borrow();
            // Pointer coordinates belong to the previous layout. A pin and
            // keyboard focus, unlike the hit rectangle, survive by key.
            let Some(current) = scene.as_ref().filter(|s| {
                s.compatible(style, segments) && segments.iter().any(|segment| segment.count > 0)
            }) else {
                input.pointer = None;
                input.hover = None;
                return input;
            };
            let frame = if reduced {
                target
            } else {
                &current.frame.current
            };
            input.hover = style
                .pick([p.w, p.h], frame, p.x, p.y)
                .map(|i| segments[i].key.clone());
        }
        input
    }

    pub(super) fn synchronize(
        &self,
        segments: &[CapacitySegment],
        style: Style,
        frame: Frame,
        inspection: Inspection,
        scheme: MotionScheme,
        reduced: bool,
    ) -> bool {
        let selected = segments
            .iter()
            .position(|s| Some(s.key.as_str()) == inspection.selected());
        let keyboard = inspection.focus.is_some() && inspection.hover.is_none();
        let selection = selected.map(|index| (index, keyboard));
        let emphasis = (0..=segments.len())
            .map(|i| f32::from(selected.is_some_and(|j| i != j) && i < segments.len()))
            .collect();
        let mut scene = self.0.scene.borrow_mut();
        let redraw =
            if let Some(current) = scene.as_mut().filter(|s| s.compatible(&style, segments)) {
                current.scheme = scheme;
                current.update(style, frame, emphasis, selection, reduced)
            } else {
                *scene = Some(Scene {
                    keys: segments.iter().map(|s| s.key.clone()).collect(),
                    style,
                    frame: Transition::new(frame),
                    emphasis: Transition::new(emphasis),
                    selection,
                    scheme,
                    lanes: 1,
                    stagger: Duration::ZERO,
                });
                true
            };
        self.0.inspection.replace(inspection);
        if redraw {
            self.0.host.revision.bump();
        }
        scene
            .as_ref()
            .is_some_and(|s| s.frame.pending() || s.emphasis.pending())
    }

    pub(super) fn toggle(&self, key: &str) {
        self.0.inspection.borrow_mut().toggle(key);
    }

    pub(super) fn bind_chip(&self, chip: El, key: &str) -> El {
        let hover = self.clone();
        let focus = self.clone();
        let hover_key = key.to_owned();
        let focus_key = key.to_owned();
        // FilterChip normally takes keyboard focus only. A pointer activation
        // here also needs the legend's local Escape handler.
        let chip = chip.focus_on_press();
        chip.chain_on_hover_change_handler(BoolHandler::any(move |inside, _| {
            let mut i = hover.0.inspection.borrow_mut();
            if inside {
                i.pointer = None;
                i.hover = Some(hover_key.clone());
            } else if i.hover.as_ref() == Some(&hover_key) && i.pointer.is_none() {
                i.hover = None;
            }
        }))
        .chain_on_focus_change_handler(BoolHandler::any(move |focused, tx| {
            let mut i = focus.0.inspection.borrow_mut();
            if focused && tx.focus_visible() {
                i.hover = None;
                i.pointer = None;
                i.focus = Some(focus_key.clone());
            } else if i.focus.as_ref() == Some(&focus_key) {
                i.focus = None;
            }
        }))
    }

    pub(super) fn bind_plot(&self, plot: El) -> El {
        let press = self.clone();
        let hover = self.clone();
        let leave = self.clone();
        plot.on_background_press(TxHandler::any(move |tx| {
            let scene = press.0.scene.borrow();
            if let Some(point) = tx.press_point()
                && let Some(key) = scene.as_ref().and_then(|s| s.pick(point))
            {
                press.toggle(key);
                // Route keys to the same control as a chip tap. The read-only
                // plot stays out of the Tab order and hover never moves focus.
                if let Some(chip) = press.0.chips.borrow().get(key) {
                    tx.focus(&chip.target, false);
                }
            } else {
                tx.live_only();
            }
        }))
        .on_pointer_move_any(move |p, tx| {
            let mut i = hover.0.inspection.borrow_mut();
            if p.pointer_kind() != PointerKind::Mouse
                || p.pressing
                || i.dismissed_at == Some([p.window_x, p.window_y])
            {
                tx.live_only();
                return;
            }
            i.dismissed_at = None;
            i.pointer = Some(p);
            let scene = hover.0.scene.borrow();
            let key = scene.as_ref().and_then(|s| s.pick(p));
            if key == i.hover.as_deref() {
                tx.live_only();
            } else {
                i.hover = key.map(str::to_owned);
            }
        })
        .on_hover_change_any(move |inside, tx| {
            let mut i = leave.0.inspection.borrow_mut();
            if !inside {
                i.dismissed_at = None;
                if i.pointer.take().is_some() && i.hover.take().is_some() {
                    return;
                }
            }
            tx.live_only();
        })
    }

    fn escape(&self, event: &KeyEvent) -> bool {
        let mut inspection = self.0.inspection.borrow_mut();
        if event.key != Key::Escape || !event.mods.is_empty() || inspection.selected().is_none() {
            return false;
        }
        inspection.dismiss();
        true
    }

    pub(super) fn bind_legend(&self, legend: El) -> El {
        let focus = self.clone();
        let key = self.clone();
        legend
            .on_window_focus_handler(BoolHandler::any(move |focused, tx| {
                if focused {
                    tx.live_only();
                    return;
                }
                let mut i = focus.0.inspection.borrow_mut();
                i.hover = None;
                i.focus = None;
                i.pointer = None;
            }))
            .on_key_any(move |event, _| key.escape(event))
    }
}
