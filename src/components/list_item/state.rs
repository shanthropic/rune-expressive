// Copyright 2025 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Retained row feedback and the bridge from Rune's input to ListItem.kt.

use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use rune::{Color, Cx, El, RetainedRegion, Spring, Tx, col};

use super::layout::Layout;
use super::motion::{ListMotion, Targets};
use super::{ListItemColors, ListItemElevation, ListItemShapes};
use crate::color::material_copy_alpha;
use crate::components::button::{ButtonInteractions, button_direction};
use crate::interaction::{
    PressInteractionSource, RippleError, RippleInteraction, RippleLayout, RippleParameters,
    StateLayer,
};
use crate::theme::ThemeValues;

/// Per-row measurement, slot scopes and interaction state. Clones share one row.
/// Keep identity stable across builds and call [`Self::clear`] on removal.
#[derive(Clone, Default)]
pub struct ListItemState(Rc<Inner>);

#[derive(Default)]
struct Inner {
    layout: Layout,
    region: OnceCell<RetainedRegion>,
    interactions: OnceCell<ButtonInteractions>,
    active: RefCell<Option<Active>>,
    released_in: Cell<Option<u64>>,
}

struct Active {
    style: Style,
    motion: ListMotion,
    size: [f32; 2],
}

pub(super) struct Style {
    pub enabled: bool,
    pub selected: bool,
    pub shapes: ListItemShapes,
    pub colors: ListItemColors,
    pub elevation: ListItemElevation,
    pub present: [bool; 6],
}

impl Style {
    fn targets(&self, source: &PressInteractionSource) -> Targets {
        let dragged = source.is_active(StateLayer::Dragged);
        let shape = self.shapes.shape_for(
            source.is_pressed(),
            dragged,
            self.selected,
            source.is_active(StateLayer::Focused),
            source.is_active(StateLayer::Hovered),
        );
        Targets {
            shape: shape.clone(),
            elevation: if dragged {
                self.elevation.dragged_elevation
            } else {
                self.elevation.elevation
            },
            colors: self.colors.resolve(self.enabled, self.selected, dragged),
            present: self.present,
        }
    }
}

pub(super) struct Face {
    pub target: El,
    pub visual: El,
    pub elevated: bool,
    pub corners: [f32; 4],
    pub colors: [Color; 6],
    pub overlay: Option<El>,
}

impl ListItemState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Build one row inside Rune's [`El::virtual_rows`] callback using a fresh
    /// context with the enclosing providers. Enable Rune's `virtual-list` feature
    /// in the app. Keep one state per stable item key across layout retries.
    ///
    /// Rune invokes `build` for rows in its layout window. A retained host may
    /// cause a root rebuild when that window changes. Poll mounted rows only;
    /// use `on_mount` and `on_unmount` on this host to maintain a set of keys
    /// and call [`Self::clear`] on removal. Keep selection in the app model.
    pub fn deferred<S: 'static>(
        &self,
        build: impl Fn(&S, &mut Cx<S>, &Self) -> El + 'static,
    ) -> El {
        let region = self.0.region.get_or_init(RetainedRegion::new);
        let row = self.clone();
        col()
            .w_full()
            .h_fit()
            .retained(region, move |s, cx| build(s, cx, &row))
    }

    pub(super) fn layout(&self) -> &Layout {
        &self.0.layout
    }

    fn interactions(&self) -> &ButtonInteractions {
        self.0.interactions.get_or_init(ButtonInteractions::new)
    }

    /// Shared interaction source. A drag owner pairs `drag_start` with `drag_stop`
    /// or `drag_cancel` and schedules a poll. The row never claims a drag gesture.
    /// Disabling the action preserves a caller-owned drag's shape and elevation
    /// with disabled colors. [`Self::clear`] cancels outstanding drags.
    /// With Rune's `app-drag` feature, attach `drag_payload` and the payload drag
    /// callbacks to the primary target (use `configure_primary` for rows with
    /// action slots). Key the returned row by item identity, retain this state
    /// across moves, and update the caller's order on drop.
    pub fn press_source(&self) -> &PressInteractionSource {
        self.interactions().press_source()
    }

    /// Call when the host intercepts a key release before it reaches Rune.
    pub fn cancel_keyboard(&self, tx: &mut Tx) {
        if let Some(input) = self.0.interactions.get() {
            input.cancel_keyboard(tx);
        }
    }

    /// Advances indication, shape, elevation and color. Only a change to layout,
    /// shadow or slot styling requires a rebuild; live paint redraws directly.
    pub fn poll(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        let mut active = self.0.active.borrow_mut();
        let Some(active) = active.as_mut() else {
            return Ok(false);
        };
        let input = self.interactions();
        input.poll(tx)?;
        if !tx.window_visible() || self.0.released_in.get() == Some(rune::commit_generation()) {
            return Ok(false);
        }
        let targets = active.style.targets(input.press_source());
        active.motion.poll(tx, &targets, active.size)
    }

    /// Polls every retained row, even after a previous row requested a rebuild.
    pub fn poll_all(items: &[Self], tx: &mut Tx) -> Result<bool, RippleError> {
        let mut changed = false;
        for item in items {
            changed |= item.poll(tx)?;
        }
        Ok(changed)
    }

    /// Detach input and discard motion before removing or reusing this row.
    pub fn clear(&self) {
        self.0.active.take();
        self.0.released_in.set(None);
        if let Some(input) = self.0.interactions.get() {
            input.clear();
            let source = input.press_source();
            // ButtonInteractions cancels owned input. Also end hoisted states,
            // which otherwise survive an item being removed during a drag.
            for start in source.active_interactions() {
                match start {
                    RippleInteraction::DragStarted(id) => source.drag_cancel(id),
                    RippleInteraction::HoverEntered(id) => source.hover_exit(id),
                    RippleInteraction::Focused(id) => source.unfocus(id),
                    _ => continue,
                };
            }
        }
    }

    pub(super) fn defer_selection<S: 'static>(&self, target: El) -> El {
        let weak = Rc::downgrade(&self.0);
        target.chain_on_press(move |_: &mut S, tx: &mut Tx| {
            // A poll may run between pointer release and the caller's selection
            // commit. Keep the pressed shape until that commit supplies the target.
            if tx.press_point().is_some()
                && let Some(inner) = weak.upgrade()
            {
                inner.released_in.set(Some(rune::commit_generation()));
                tx.wake_after(Duration::ZERO);
            }
        })
    }

    pub(super) fn prepare<S: 'static>(
        &self,
        cx: &Cx<S>,
        mut target: El,
        style: Style,
        interactive: bool,
        size: [f32; 2],
    ) -> Result<Face, RippleError> {
        let levels = style.elevation;
        if !levels.elevation.is_finite() || !levels.dragged_elevation.is_finite() {
            return Err(RippleError::InvalidSize);
        }
        let mut overlay = None;
        let mut visual = col().motion(Spring::NONE).items_stretch();
        let (corners, colors, elevation) = if interactive {
            let input = self.interactions();
            if !style.enabled
                && self
                    .0
                    .active
                    .borrow()
                    .as_ref()
                    .is_some_and(|a| a.style.enabled)
            {
                input.clear();
            }
            let targets = style.targets(input.press_source());
            let previous = self.0.active.borrow();
            // ListItemShapes.shapeForInteraction keys only the shape animation
            // by the entire set, including currently inactive interaction shapes.
            let same_shapes = previous
                .as_ref()
                .is_some_and(|a| a.style.shapes == style.shapes);
            let motion = ListMotion::sync(
                previous.as_ref().map(|a| &a.motion),
                same_shapes,
                cx,
                &targets,
            )?;
            drop(previous);
            let shape = motion.shape();
            let corners = shape
                .rune_element_corners(size)
                .map_err(RippleError::Shape)?;
            let colors = motion.colors();
            let elevation = motion.elevation();
            if style.enabled {
                let outline = shape
                    .resolve_outline([0.0, 0.0, size[0], size[1]], button_direction(cx))
                    .map_err(RippleError::Shape)?;
                // InteractiveListItem explicitly requests a bounded ripple. Resolve
                // the two ripple scopes with the animated main content foreground.
                let configuration = RippleParameters::default().resolve_in(
                    cx,
                    colors[1],
                    &ThemeValues::current(cx).color_scheme,
                );
                input.sync(
                    cx,
                    configuration,
                    RippleLayout {
                        size,
                        bounded_clip: Some(outline.clone()),
                        focus_ring_shape: Some(outline),
                    },
                )?;
                target = input.attach::<S>(target, true);
                overlay = Some(input.overlay()?);
            }
            if motion.needs_retarget(&targets) {
                target = target.child(ButtonInteractions::poll_after_build());
            }
            visual = visual.live_fill(motion.fill());
            self.0.active.replace(Some(Active {
                style,
                motion,
                size,
            }));
            (corners, colors, elevation)
        } else {
            let corners = style
                .shapes
                .shape
                .rune_element_corners(size)
                .map_err(RippleError::Shape)?;
            if self.0.active.borrow().is_some() {
                self.clear();
            }
            let colors = style.colors.resolve(style.enabled, false, false);
            visual = visual.fill(colors[0]);
            (corners, colors, levels.elevation)
        };
        self.0.released_in.set(None);
        visual = visual.corners(corners);
        if elevation > 0.0 {
            visual = visual.shadow(
                elevation,
                2.0 * elevation,
                material_copy_alpha(Color::BLACK, 0.24),
            );
        }
        Ok(Face {
            target,
            visual,
            elevated: elevation > 0.0,
            corners,
            colors,
            overlay,
        })
    }
}
