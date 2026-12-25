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
//! in [`crate::shape`]. The unclipped parent approximates platform shadows with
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

use rune::{Cx, Direction, El, Spring, TxHandler, el};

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

type Slot<'a, S> = Box<dyn FnOnce(&mut Cx<S>) -> El + 'a>;

/// One segmented row. The constructors distinguish passive and interactive rows
/// so only interactive rows accept activation callbacks. Selection is caller-owned.
///
/// Build slot text with [`crate::text`] and tint icons with [`crate::ContentColor`].
/// Interactive rows expose one target; their slot content is inert. Use a passive
/// row for independently actionable children. For radio navigation, put selectable
/// rows inside a Rune `role("radiogroup").focus_group()` parent.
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
        self.render(cx, state, el().role("listitem"))
    }
}

impl<S: 'static> SegmentedListItem<'_, S, true> {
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
        self.action(cx, state, el(), on_activate)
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
        let mut target = el();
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
            .press_on_return();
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
            slots: [Some(Box::new(content)), None, None, None, None],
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
        self.slots[1] = Some(Box::new(build));
        self
    }

    pub fn trailing(mut self, build: impl FnOnce(&mut Cx<S>) -> El + 'a) -> Self {
        self.slots[2] = Some(Box::new(build));
        self
    }

    pub fn overline(mut self, build: impl FnOnce(&mut Cx<S>) -> El + 'a) -> Self {
        self.slots[3] = Some(Box::new(build));
        self
    }

    pub fn supporting(mut self, build: impl FnOnce(&mut Cx<S>) -> El + 'a) -> Self {
        self.slots[4] = Some(Box::new(build));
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
        let mut height = layout.minimum_height(cx, overline, supporting, self.multiline);
        if INTERACTIVE {
            let minimum = MinimumInteractiveComponentSize::current(cx)
                .dp()
                .max(MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP);
            target = target.min_w(minimum);
            height = height.max(minimum);
        }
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
        target = target
            .motion(Spring::NONE)
            .w_full()
            .min_h(height)
            .items_stretch()
            .disabled(!self.enabled);
        if let Some(direction) = cx.provided::<LayoutDirection>() {
            target = target.dir(match *direction {
                LayoutDirection::Ltr => Direction::Ltr,
                LayoutDirection::Rtl => Direction::Rtl,
            });
        }
        if let Some(label) = self.label.filter(|label| !label.trim().is_empty()) {
            target = target.label(label);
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
        let mut visual = layout
            .slots(cx, self.slots, face.colors, self.padding, alignment)
            .corners(face.corners)
            .clip_corners(face.corners);
        if INTERACTIVE {
            visual = visual.inert();
        }
        let mut target = face.target.child(visual);
        if let Some(overlay) = face.overlay {
            target = target.child(overlay);
        }
        Ok(target)
    }
}
