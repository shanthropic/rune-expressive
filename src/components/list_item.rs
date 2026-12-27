// Copyright 2022, 2025 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Segmented list items from AndroidX Material3 1.6.0-alpha03, `ListItem.kt`.
//!
//! Use [`ListItemDefaults::segmented_shapes`] for each visible position and put
//! [`ListItemDefaults::SEGMENTED_GAP_DP`] between rows. Each [`ListItemState`]
//! retains a unique measurement key and slot scopes. Interactive items also own
//! motion and indication. Poll them from the application poll hook.
//!
//! The inner grid fills the row and reserves the side slots before wrapping the
//! text column. Oversized side slots share the constrained width in Rune; Compose
//! measures them sequentially. Keyed layout reads refine the minimum and alignment
//! during layout. For an arbitrary supporting tree without baseline information,
//! use [`SegmentedListItem::supporting_multiline`] to override height inference.
//!
//! Rune mirrors logical padding and corners. Provide [`crate::LayoutDirection`]
//! for the physical ripple mask as well. Native clips have the limits described
//! in [`ListItemShapes`]. The unclipped visual approximates platform shadows with
//! Rune blur and raises itself among siblings while elevated. Translucent or
//! dimmed casters can lose asymmetric shadow corners. No tonal overlay is added.

mod defaults;
mod layout;
mod motion;
mod state;

pub use defaults::ListItemColors;
pub use defaults::ListItemDefaults;
pub use defaults::ListItemElevation;
pub use defaults::ListItemShapes;
pub use state::ListItemState;

use std::rc::Rc;

use rune::{Cx, Direction, El, Spring, TxHandler, col};

use crate::interaction::RippleError;
use crate::layout::{MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP, MinimumInteractiveComponentSize};
use crate::shape::LayoutDirection;

/// Align each side slot and the stacked text as three independent blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListItemVerticalAlignment {
    Top,
    Center,
    Bottom,
}

#[derive(Clone, Copy)]
enum Kind {
    Passive,
    Clickable,
    Selectable(bool),
    Toggleable(bool),
}

type Slot<'a, S> = Box<dyn FnOnce(&mut Cx<S>) -> Result<El, RippleError> + 'a>;

fn slot<'a, S: 'static>(build: impl FnOnce(&mut Cx<S>) -> El + 'a) -> Slot<'a, S> {
    Box::new(move |cx| Ok(build(cx)))
}

/// One segmented row. The constructors distinguish passive and interactive rows
/// so only interactive rows accept activation callbacks. Selection is caller-owned.
///
/// Build slot text with [`crate::text`] and tint icons with [`crate::ContentColor`].
/// Interactive rows expose one target unless you opt into a separate
/// `leading_action` or `trailing_action`. For radio navigation, put selectable
/// rows inside a Rune `role("radiogroup").focus_group()` parent. The root control
/// of each action slot stays a separate Tab stop. Apply `.focus_group_item(false)`
/// to each focusable descendant if the slot builds a container of controls.
///
/// Rendering requires native rounded clips. Unsupported shapes return
/// [`RippleError::Shape`]; see [`ListItemShapes`].
pub struct SegmentedListItem<'a, S: 'static, const INTERACTIVE: bool = false> {
    kind: Kind,
    enabled: bool,
    shapes: ListItemShapes,
    colors: Option<ListItemColors>,
    elevation: ListItemElevation,
    padding: [f32; 4],
    alignment: Option<ListItemVerticalAlignment>,
    multiline: Option<bool>,
    label: Option<String>,
    long_label: Option<String>,
    actions: [bool; 2],
    configure: Option<Box<dyn FnOnce(El) -> El + 'a>>,
    slots: [Option<Slot<'a, S>>; 5],
}

impl<'a, S: 'static> SegmentedListItem<'a, S> {
    /// A passive row with immediate colors and resting shape and elevation.
    pub fn new(shapes: ListItemShapes, content: impl FnOnce(&mut Cx<S>) -> El + 'a) -> Self {
        Self::build(Kind::Passive, shapes, content)
    }

    /// A row with an ordinary button action.
    pub fn clickable(
        shapes: ListItemShapes,
        content: impl FnOnce(&mut Cx<S>) -> El + 'a,
    ) -> SegmentedListItem<'a, S, true> {
        SegmentedListItem::build(Kind::Clickable, shapes, content)
    }

    /// A single choice in a caller-managed set.
    pub fn selectable(
        shapes: ListItemShapes,
        selected: bool,
        content: impl FnOnce(&mut Cx<S>) -> El + 'a,
    ) -> SegmentedListItem<'a, S, true> {
        SegmentedListItem::build(Kind::Selectable(selected), shapes, content)
    }

    /// An independently checked choice. Invert the caller's value on activation.
    pub fn toggleable(
        shapes: ListItemShapes,
        checked: bool,
        content: impl FnOnce(&mut Cx<S>) -> El + 'a,
    ) -> SegmentedListItem<'a, S, true> {
        SegmentedListItem::build(Kind::Toggleable(checked), shapes, content)
    }

    pub fn view(self, cx: &mut Cx<S>, state: &ListItemState) -> Result<El, RippleError> {
        self.render(cx, state, col().role("listitem"))
    }
}

impl<'a, S: 'static> SegmentedListItem<'a, S, true> {
    /// Build an independent control in the leading slot. See [`Self::trailing_action`].
    pub fn leading_action(
        mut self,
        build: impl FnOnce(&mut Cx<S>) -> Result<El, RippleError> + 'a,
    ) -> Self {
        self.actions[0] = true;
        self.slots[1] = Some(Box::new(build));
        self
    }

    /// Build an independently named and focusable trailing control. Give the
    /// control its own enabled state and poll its retained interactions separately.
    /// Use [`Self::trailing`] for a decorative indicator instead.
    ///
    /// With an action slot, the returned element groups sibling targets. Apply
    /// list keys to the group and use [`Self::configure_primary`] for properties
    /// of the main control. Siblings keep both controls in Rune's web accessibility
    /// tree and prevent a hold on this action from triggering the row's handler.
    pub fn trailing_action(
        mut self,
        build: impl FnOnce(&mut Cx<S>) -> Result<El, RippleError> + 'a,
    ) -> Self {
        self.actions[1] = true;
        self.slots[2] = Some(Box::new(build));
        self
    }

    /// Configure the primary target, for example with a description, expanded
    /// state or drag payload. Preserve existing handlers when adding your own.
    pub fn configure_primary(mut self, configure: impl FnOnce(El) -> El + 'a) -> Self {
        self.configure = Some(Box::new(configure));
        self
    }

    /// Opt into a named custom accessibility action for the pointer hold.
    /// Rune has no dedicated long-press accessibility action. Blank or omitted
    /// labels leave it unregistered; availability depends on the host adapter.
    pub fn on_long_press_label(mut self, label: impl Into<String>) -> Self {
        self.long_label = Some(label.into());
        self
    }

    pub fn view_with_state(
        self,
        cx: &mut Cx<S>,
        state: &ListItemState,
        on_activate: impl Fn(&mut S) + 'static,
    ) -> Result<El, RippleError> {
        self.action(cx, state, col(), on_activate)
    }

    /// Rune suppresses ordinary activation after a successful pointer hold.
    /// Space and Return activate normally; Rune has no hold timer for these keys.
    pub fn view_with_state_and_long_press(
        mut self,
        cx: &mut Cx<S>,
        state: &ListItemState,
        on_activate: impl Fn(&mut S) + 'static,
        on_long_press: impl Fn(&mut S) + 'static,
    ) -> Result<El, RippleError> {
        let mut target = col();
        if self.enabled {
            let hold = Rc::new(on_long_press);
            if let Some(label) = self.long_label.take() {
                let action = hold.clone();
                target = target.a11y_action("long_press", label, move |s, _| action(s));
            }
            target = target.on_long_press(move |s, _, _| hold(s));
        }
        self.action(cx, state, target, on_activate)
    }

    fn action(
        self,
        cx: &mut Cx<S>,
        state: &ListItemState,
        target: El,
        on_activate: impl Fn(&mut S) + 'static,
    ) -> Result<El, RippleError> {
        let mut target = match self.kind {
            Kind::Selectable(selected) => target
                .role("radio")
                .checked(selected)
                .focus_selected(selected),
            Kind::Toggleable(checked) => target.role("checkbox").checked(checked),
            _ => target.role("button"),
        };
        target = target
            .focusable(self.enabled)
            .keyboard_focus_only()
            .press_on_return()
            .press_on_space_release();
        if self.enabled {
            target = target.on_press(on_activate);
            if !matches!(self.kind, Kind::Clickable) {
                target = state.defer_selection::<S>(target);
            }
        } else {
            // For radio and checkbox roles a hit rectangle alone doesn't block
            // activation of a control underneath the disabled row.
            target = target
                .hit()
                .on_hover_handler(TxHandler::any(|tx| tx.live_only()));
        }
        self.render(cx, state, target)
    }
}

impl<'a, S: 'static, const INTERACTIVE: bool> SegmentedListItem<'a, S, INTERACTIVE> {
    fn build(
        kind: Kind,
        shapes: ListItemShapes,
        content: impl FnOnce(&mut Cx<S>) -> El + 'a,
    ) -> Self {
        Self {
            kind,
            shapes,
            enabled: true,
            colors: None,
            elevation: ListItemDefaults::elevation(),
            padding: ListItemDefaults::CONTENT_PADDING_DP,
            alignment: None,
            multiline: None,
            label: None,
            long_label: None,
            actions: [false; 2],
            configure: None,
            slots: [Some(slot(content)), None, None, None, None],
        }
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// An explicit accessible name. Interactive rows otherwise use the slot text.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn leading(mut self, build: impl FnOnce(&mut Cx<S>) -> El + 'a) -> Self {
        self.actions[0] = false;
        self.slots[1] = Some(slot(build));
        self
    }

    pub fn trailing(mut self, build: impl FnOnce(&mut Cx<S>) -> El + 'a) -> Self {
        self.actions[1] = false;
        self.slots[2] = Some(slot(build));
        self
    }

    pub fn overline(mut self, build: impl FnOnce(&mut Cx<S>) -> El + 'a) -> Self {
        self.slots[3] = Some(slot(build));
        self
    }

    pub fn supporting(mut self, build: impl FnOnce(&mut Cx<S>) -> El + 'a) -> Self {
        self.slots[4] = Some(slot(build));
        self
    }

    /// Supply the supporting text's multiline classification when known. Otherwise
    /// the row infers it from measured height exceeding 30 scaled text points.
    pub fn supporting_multiline(mut self, multiline: bool) -> Self {
        self.multiline = Some(multiline);
        self
    }

    pub fn colors(mut self, colors: ListItemColors) -> Self {
        self.colors = Some(colors);
        self
    }

    pub fn elevation(mut self, elevation: ListItemElevation) -> Self {
        self.elevation = elevation;
        self
    }

    /// Logical `[start, top, end, bottom]` in dp.
    pub fn content_padding(mut self, padding: [f32; 4]) -> Self {
        self.padding = padding;
        self
    }

    /// Overrides automatic centering below 60 dp of inner height and top alignment above it.
    pub fn vertical_alignment(mut self, alignment: ListItemVerticalAlignment) -> Self {
        self.alignment = Some(alignment);
        self
    }

    fn render(
        self,
        cx: &mut Cx<S>,
        state: &ListItemState,
        mut target: El,
    ) -> Result<El, RippleError> {
        let scale = cx.env().scale;
        if !scale.is_finite() || scale <= 0.0 {
            return Err(RippleError::InvalidScale);
        }
        if !self.padding.iter().all(|p| p.is_finite() && *p >= 0.0) {
            return Err(RippleError::InvalidSize);
        }
        let layout = state.layout();
        let [_, leading, trailing, overline, supporting] =
            self.slots.each_ref().map(Option::is_some);
        let height = layout.minimum_height(cx, overline, supporting, self.multiline);
        let size = cx
            .layout_size(&layout.key)
            .filter(|size| size.iter().all(|v| v.is_finite() && *v > 0.0))
            .unwrap_or([height; 2]);
        let alignment = self.alignment.unwrap_or_else(|| {
            let inner = size[1] - self.padding[1] - self.padding[3];
            if (inner * scale).round()
                >= (ListItemDefaults::VERTICAL_ALIGNMENT_BREAKPOINT_DP * scale).round()
            {
                ListItemVerticalAlignment::Top
            } else {
                ListItemVerticalAlignment::Center
            }
        });
        let separate = self.actions.contains(&true);
        target = target.motion(Spring::NONE).disabled(!self.enabled);
        if let Some(label) = self.label.filter(|label| !label.trim().is_empty()) {
            target = target.label(label);
        } else if separate {
            target = target.labelled_by(format!("{}-label", layout.key));
        } else if INTERACTIVE {
            target = target.labelled_by(&layout.key);
        }
        let style = state::Style {
            enabled: self.enabled,
            selected: matches!(self.kind, Kind::Selectable(true) | Kind::Toggleable(true)),
            shapes: self.shapes,
            colors: self
                .colors
                .unwrap_or_else(|| ListItemDefaults::segmented_colors(cx)),
            elevation: self.elevation,
            present: [true, true, leading, trailing, overline, supporting],
        };
        let face = state.prepare(cx, target, style, INTERACTIVE, size)?;
        let mut grid = layout
            .slots(
                cx,
                self.slots,
                face.colors,
                self.padding,
                alignment,
                self.actions,
            )?
            .min_h(height)
            .corners(face.corners)
            .clip_corners(face.corners);
        if INTERACTIVE && !separate {
            grid = grid.inert();
        }
        let mut visual = face.visual.child(grid);
        if let Some(overlay) = face.overlay {
            visual = visual.child(overlay);
        }
        let primary = match self.configure {
            Some(configure) => configure(face.target),
            None => face.target,
        };
        // Nested controls can hide their parent in Rune's web accessibility tree.
        // Put the primary hit area behind the grid when it contains other actions.
        let mut row = if separate {
            let edge = Some(0.0);
            col()
                .motion(Spring::NONE)
                .child(primary.pin(edge, edge, edge, edge))
        } else {
            primary
        };
        if INTERACTIVE {
            let minimum = MinimumInteractiveComponentSize::current(cx)
                .dp()
                .max(MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP);
            row = row.min_w(minimum).min_h(minimum);
        }
        if let Some(direction) = cx.provided::<LayoutDirection>() {
            row = row.dir(match *direction {
                LayoutDirection::Ltr => Direction::Ltr,
                LayoutDirection::Rtl => Direction::Rtl,
            });
        }
        if face.elevated {
            row = row.paint_order(1);
        }
        // Keep the measured, painted grid centered in any extra reservation.
        // ButtonInteractions maps outer press coordinates into this visual.
        Ok(row
            .w_full()
            .items_stretch()
            .justify_center()
            .corners(face.corners)
            .child(visual))
    }
}
