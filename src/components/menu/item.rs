// Copyright 2022, 2025 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Vertical menu items from AndroidX Material3 1.6.0-alpha03 `Menu.kt` and
//! `MenuDefaults.kt` at `eb1a68925b0b9759246783c594a7533e600dbc8c`.

mod motion;

use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, Ordering};

use rune::{Color, Cx, El, Icon, Spring, Tx, TxHandler, col, el, icon, text};

use super::{
    DropdownMenuPopup, MenuDefaults, MenuItemColors, MenuItemPalette, MenuItemShapes, MenuTrigger,
    SelectableMenuItemColors, text_width,
};
use crate::color::content_color_for;
use crate::components::button::{ButtonInteractions, button_direction, button_label};
use crate::elevation::{AbsoluteTonalElevation, apply_tonal_elevation};
use crate::interaction::{RippleError, RippleLayout, RippleParameters};
use crate::layout::{MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP, MinimumInteractiveComponentSize};
use crate::shape::Shape;
use crate::theme::ThemeValues;
use motion::{ItemMotion, Leading};

/// A button action. The group supplies its position-dependent shape by default.
/// Dismissal is up to the callback.
pub struct DropdownMenuItem<S>(MenuItem<S>);

/// An independent checkbox. Rebuild with the new caller-owned checked state.
pub struct CheckableDropdownMenuItem<S>(MenuItem<S>);

/// A radio choice. The caller owns selection and mutual exclusion.
pub struct SelectableDropdownMenuItem<S>(MenuItem<S>);

impl<S> DropdownMenuItem<S> {
    pub fn new(label: impl Into<String>, on_click: impl Fn(&mut S) + 'static) -> Self {
        Self(MenuItem::new(label.into(), Kind::Action, on_click))
    }

    /// Override the surface and indication outline for this action.
    pub fn shape(mut self, shape: Shape) -> Self {
        self.0.shapes = Some(MenuItemShapes {
            selected_shape: shape.clone(),
            shape,
        });
        self
    }

    pub fn colors(mut self, colors: MenuItemColors) -> Self {
        self.0.colors = Some(Colors::Action(colors));
        self
    }

    /// Use this action as a keyed trigger for another popup. The caller owns
    /// both expansion flags and builds the child popup after its parent.
    pub fn submenu(mut self, popup: &DropdownMenuPopup, anchor_key: &str, expanded: bool) -> Self {
        self.0.submenu = Some(MenuTrigger::new(popup, anchor_key, expanded));
        self
    }
}

impl<S> CheckableDropdownMenuItem<S> {
    /// Activation passes `!checked` to `on_change`.
    pub fn new(
        label: impl Into<String>,
        checked: bool,
        on_change: impl Fn(&mut S, bool) + 'static,
    ) -> Self {
        Self(MenuItem::new(
            label.into(),
            Kind::Check(checked),
            move |s| on_change(s, !checked),
        ))
    }
}

impl<S> SelectableDropdownMenuItem<S> {
    /// Activation calls `on_click` even if the item is already selected.
    pub fn new(
        label: impl Into<String>,
        selected: bool,
        on_click: impl Fn(&mut S) + 'static,
    ) -> Self {
        Self(MenuItem::new(label.into(), Kind::Radio(selected), on_click))
    }
}

macro_rules! item_builder {
    ($name:ident) => {
        impl<S> $name<S> {
            /// Disabled items keep their place and semantics and skip activation and focus.
            pub fn enabled(mut self, enabled: bool) -> Self {
                self.0.enabled = enabled;
                self
            }

            /// Add a `BodyMedium` line below the `LabelLarge` title.
            pub fn supporting_text(mut self, text: impl Into<String>) -> Self {
                self.0.slots.supporting = Some(text.into());
                self
            }

            /// Logical `[start, top, end, bottom]` padding inside the item surface in dp.
            pub fn content_padding(mut self, padding: [f32; 4]) -> Self {
                self.0.slots.padding = padding;
                self
            }

            /// A decorative icon at the logical start of the row.
            pub fn leading_icon(mut self, glyph: &'static Icon) -> Self {
                self.0.slots.leading = Some(glyph);
                self
            }

            /// Use a trailing label, for example a shortcut, in the end slot.
            pub fn trailing_text(mut self, text: impl Into<String>) -> Self {
                self.0.slots.trailing = Some(Trailing::Text(text.into()));
                self
            }

            /// Use a decorative icon in the same end slot as the trailing label.
            pub fn trailing_icon(mut self, glyph: &'static Icon) -> Self {
                self.0.slots.trailing = Some(Trailing::Icon(glyph));
                self
            }

            /// Supply decorative content at the logical end. Rune needs an
            /// intrinsic width in dp before it lays out the popup. The builder
            /// receives the resolved trailing color. Include any essential
            /// information in the item's accessible label or supporting text.
            pub fn trailing_content(
                mut self,
                width_dp: f32,
                build: impl FnOnce(Color) -> El + 'static,
            ) -> Self {
                self.0.slots.trailing = Some(Trailing::Custom(width_dp, Box::new(build)));
                self
            }
        }

        impl<S> From<$name<S>> for MenuItem<S> {
            fn from(item: $name<S>) -> Self {
                item.0
            }
        }
    };
}

macro_rules! choice_builder {
    ($name:ident, $icon:ident) => {
        item_builder!($name);

        impl<S> $name<S> {
            /// Replace the ordinary icon when checked or selected. Without an
            /// ordinary icon this glyph expands and fades into the row.
            pub fn $icon(mut self, glyph: &'static Icon) -> Self {
                self.0.slots.selected_leading = Some(glyph);
                self
            }

            pub fn shapes(mut self, shapes: MenuItemShapes) -> Self {
                self.0.shapes = Some(shapes);
                self
            }

            pub fn colors(mut self, colors: SelectableMenuItemColors) -> Self {
                self.0.colors = Some(Colors::Choice(colors));
                self
            }
        }
    };
}

item_builder!(DropdownMenuItem);
choice_builder!(CheckableDropdownMenuItem, checked_leading_icon);
choice_builder!(SelectableDropdownMenuItem, selected_leading_icon);

#[derive(Clone, Copy)]
enum Kind {
    Action,
    Check(bool),
    Radio(bool),
}

impl Kind {
    fn selected(self) -> bool {
        matches!(self, Self::Check(true) | Self::Radio(true))
    }
}

enum Colors {
    Action(MenuItemColors),
    Choice(SelectableMenuItemColors),
}

enum Trailing {
    Text(String),
    Icon(&'static Icon),
    Custom(f32, Box<dyn FnOnce(Color) -> El>),
}

#[derive(Default)]
struct Slots {
    label: String,
    padding: [f32; 4],
    supporting: Option<String>,
    leading: Option<&'static Icon>,
    selected_leading: Option<&'static Icon>,
    trailing: Option<Trailing>,
}

/// A group entry built from a [`DropdownMenuItem`], [`CheckableDropdownMenuItem`]
/// or [`SelectableDropdownMenuItem`]. Each entry exposes one accessible target.
///
/// Rune measures text at the current system text scale. Icons keep their dp size.
/// The group takes the widest row, including outer padding and the current
/// animated width of any selected-only icon. Live clipping requires a native
/// rounded outline; unsupported shapes return [`RippleError::Shape`].
pub struct MenuItem<S> {
    kind: Kind,
    enabled: bool,
    on_click: Box<dyn Fn(&mut S)>,
    slots: Slots,
    shapes: Option<MenuItemShapes>,
    colors: Option<Colors>,
    submenu: Option<MenuTrigger>,
}

impl<S> MenuItem<S> {
    fn new(label: String, kind: Kind, on_click: impl Fn(&mut S) + 'static) -> Self {
        let x = MenuDefaults::ITEM_HORIZONTAL_PADDING_DP;
        let y = MenuDefaults::ITEM_VERTICAL_PADDING_DP;
        Self {
            kind,
            enabled: true,
            on_click: Box::new(on_click),
            slots: Slots {
                label,
                padding: [x, y, x, y],
                ..Slots::default()
            },
            shapes: None,
            colors: None,
            submenu: None,
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }
}

impl<S: 'static> MenuItem<S> {
    pub(super) fn natural_width(&self, cx: &Cx<S>, state: Option<&MenuItemState>) -> f32 {
        let typography = ThemeValues::current(cx).typography;
        let mut width = text_width(cx, &self.slots.label, typography.label_large);
        if let Some(supporting) = &self.slots.supporting {
            width = width.max(text_width(cx, supporting, typography.body_medium));
        }
        // The outer Box and its spacing stay in the arrangement even while
        // AnimatedVisibility has no visible child.
        if self.slots.leading.is_some() || self.slots.selected_leading.is_some() {
            let motion = state.map(|row| row.motion.borrow());
            let previous = motion.as_deref().and_then(Option::as_ref);
            let leading = Leading::sync(cx, previous, &self.slots, self.kind.selected());
            width += leading.width + MenuDefaults::LEADING_SPACING_DP;
        }
        if let Some(trailing) = &self.slots.trailing {
            let trailing_width = match trailing {
                Trailing::Text(value) => text_width(cx, value, typography.label_large),
                Trailing::Icon(_) => MenuDefaults::TRAILING_ICON_SIZE_DP,
                Trailing::Custom(width, _) => *width,
            };
            width += MenuDefaults::TRAILING_SPACING_DP
                + trailing_width.max(MenuDefaults::TRAILING_ICON_SIZE_DP);
        }
        (width + self.slots.padding[0] + self.slots.padding[2])
            .clamp(
                MenuDefaults::ITEM_MIN_WIDTH_DP,
                MenuDefaults::ITEM_MAX_WIDTH_DP,
            )
            .max(MinimumInteractiveComponentSize::current(cx).dp())
            + 2.0 * MenuDefaults::ITEM_OUTER_HORIZONTAL_PADDING_DP
    }

    pub(super) fn view(
        self,
        cx: &Cx<S>,
        state: &MenuItemState,
        index: usize,
        count: usize,
        width_dp: f32,
        vibrant: bool,
    ) -> Result<El, RippleError> {
        let inset = MenuDefaults::ITEM_OUTER_HORIZONTAL_PADDING_DP;
        let width = width_dp - 2.0 * inset;
        if !width.is_finite()
            || width <= 0.0
            || self
                .slots
                .padding
                .iter()
                .any(|dp| !dp.is_finite() || *dp < 0.0)
            || matches!(&self.slots.trailing, Some(Trailing::Custom(dp, _)) if !dp.is_finite() || *dp < 0.0)
        {
            return Err(RippleError::InvalidSize);
        }
        let selected = self.kind.selected();
        let shapes = self
            .shapes
            .unwrap_or_else(|| MenuDefaults::item_shape(cx, index, count));
        let colors = self.colors.unwrap_or_else(|| match (self.kind, vibrant) {
            (Kind::Action, false) => Colors::Action(MenuDefaults::item_colors(cx)),
            (Kind::Action, true) => Colors::Action(MenuDefaults::item_vibrant_colors(cx)),
            (_, false) => Colors::Choice(MenuDefaults::selectable_item_colors(cx)),
            (_, true) => Colors::Choice(MenuDefaults::selectable_item_vibrant_colors(cx)),
        });
        let palette = match colors {
            Colors::Action(colors) => colors.resolve(self.enabled),
            Colors::Choice(colors) => colors.resolve(self.enabled, selected),
        };
        let size = cx
            .layout_size(&state.key)
            .filter(|size| size.iter().all(|v| v.is_finite() && *v > 0.0))
            .unwrap_or([width, MenuDefaults::ITEM_MIN_HEIGHT_DP]);
        let motion = ItemMotion::sync(
            cx,
            state.motion.borrow().as_ref(),
            shapes,
            selected,
            &self.slots,
            palette,
            size,
        )?;
        let shape = motion.shape.shape();
        let corners = shape
            .rune_element_corners(size)
            .map_err(RippleError::Shape)?;
        // Use Rune's menu-scoped equivalents of Button, Checkbox and
        // RadioButton so both accessibility backends see the menu ownership.
        let mut target = match self.kind {
            Kind::Action => col().role("menuitem"),
            Kind::Check(checked) => col().role("menuitemcheckbox").checked(checked),
            Kind::Radio(selected) => col()
                .role("menuitemradio")
                .checked(selected)
                .focus_selected(selected),
        };
        let minimum = MinimumInteractiveComponentSize::current(cx)
            .dp()
            .max(MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP);
        target = target
            .label(&self.slots.label)
            .focusable(self.enabled)
            .press_on_return()
            .press_on_space_release()
            .disabled(!self.enabled)
            .motion(Spring::NONE)
            .mx(inset)
            .w(width)
            .min_h(minimum)
            .items_stretch()
            .justify_center()
            .corners(corners);
        if self.slots.supporting.is_some() {
            target = target.my(MenuDefaults::ITEM_WITH_SUPPORTING_TEXT_OUTER_VERTICAL_PADDING_DP);
        }
        if let Some(description) = self.slots.description() {
            target = target.description(description);
        }
        let background =
            apply_tonal_elevation(cx, motion.container, AbsoluteTonalElevation::current(cx));
        let mut visual = col()
            .key(&state.key)
            .motion(Spring::NONE)
            .items_stretch()
            .fill(background)
            .corners(corners)
            .child(
                self.slots
                    .row(cx, palette, selected, &motion, width)
                    .clip_corners(corners),
            );
        if self.enabled {
            let outline = shape
                .resolve_outline([0.0, 0.0, size[0], size[1]], button_direction(cx))
                .map_err(RippleError::Shape)?;
            // Surface uses an explicit ripple and resolves its local content
            // color from the animated container before decorating the slots.
            let config = RippleParameters::default().resolve_in(
                cx,
                content_color_for(cx, motion.container),
                &ThemeValues::current(cx).color_scheme,
            );
            state.input.sync(
                cx,
                config,
                RippleLayout {
                    size,
                    bounded_clip: Some(outline.clone()),
                    focus_ring_shape: Some(outline),
                },
            )?;
            target = state
                .input
                .attach::<S>(target.focus_on_press().on_press(self.on_click), true);
            visual = visual.child(state.input.overlay()?);
        } else {
            state.input.clear_with_source();
            // Rune needs a passive handler to block click-through on disabled
            // radio and checkbox targets without registering an action.
            target = target
                .keyboard_focus_only()
                .hit()
                .on_hover_handler(TxHandler::any(|tx| tx.live_only()));
        }
        if motion.needs_retarget() {
            target = target.child(crate::motion::poll_after_build());
        }
        if let Some(trigger) = self.submenu {
            target = trigger.apply(target);
        }
        state.motion.replace(Some(motion));
        Ok(target.child(visual))
    }
}

impl Slots {
    fn description(&self) -> Option<String> {
        let trailing = match &self.trailing {
            Some(Trailing::Text(text)) => Some(text),
            _ => None,
        };
        match (&self.supporting, trailing) {
            (Some(support), Some(end)) => Some(format!("{support}, {end}")),
            (Some(text), None) | (None, Some(text)) => Some(text.clone()),
            (None, None) => None,
        }
    }

    fn row<S: 'static>(
        self,
        cx: &Cx<S>,
        palette: MenuItemPalette,
        selected: bool,
        motion: &ItemMotion,
        width: f32,
    ) -> El {
        let typography = ThemeValues::current(cx).typography;
        let label = |value: String, style, tint| {
            button_label(
                cx,
                text(value).wrap_anywhere().motion(Spring::NONE),
                style,
                tint,
            )
        };
        let [start, top, end, bottom] = self.padding;
        let mut row = el()
            .motion(Spring::NONE)
            .items_center()
            .min_h(MenuDefaults::ITEM_MIN_HEIGHT_DP)
            .pl(start)
            .pt(top)
            .pr(end)
            .pb(bottom);
        let mut remaining = width - start - end;
        if let Some(glyph) = if selected {
            self.selected_leading.or(self.leading)
        } else {
            self.leading.or(self.selected_leading)
        } {
            // expandHorizontally and shrinkHorizontally align the full icon
            // with the logical end of the clipped, changing-width slot.
            let size = MenuDefaults::LEADING_ICON_SIZE_DP;
            let mut slot = el()
                .motion(Spring::NONE)
                .w(motion.leading.width)
                .mr(MenuDefaults::LEADING_SPACING_DP);
            if motion.leading.width > 0.0 {
                slot = slot
                    .h(size)
                    .justify_end()
                    .clip_x()
                    .opacity(motion.leading.alpha)
                    .child(
                        icon(glyph, size)
                            .color(palette.leading_icon)
                            .motion(Spring::NONE),
                    );
            }
            remaining -= motion.leading.width + MenuDefaults::LEADING_SPACING_DP;
            row = row.child(slot);
        }
        let mut labels = col()
            .motion(Spring::NONE)
            .grow(1.0)
            .min_w(0.0)
            .items_stretch()
            .child(label(self.label, typography.label_large, palette.text));
        if let Some(support) = self.supporting {
            labels = labels.child(label(support, typography.body_medium, palette.text));
        }
        row = row.child(labels);
        if let Some(trailing) = self.trailing {
            let size = MenuDefaults::TRAILING_ICON_SIZE_DP;
            let available = (remaining - MenuDefaults::TRAILING_SPACING_DP).max(0.0);
            let content = match trailing {
                Trailing::Text(value) => {
                    label(value, typography.label_large, palette.trailing_content).shrink()
                }
                Trailing::Icon(glyph) => icon(glyph, size)
                    .color(palette.trailing_content)
                    .motion(Spring::NONE),
                Trailing::Custom(width, build) => {
                    build(palette.trailing_content).w(width.min(available))
                }
            };
            row = row.child(
                el().motion(Spring::NONE)
                    .center()
                    .ml(MenuDefaults::TRAILING_SPACING_DP)
                    .min_w(size.min(available))
                    .max_w(available)
                    .child(content),
            );
        }
        row.inert().a11y_hidden()
    }
}

pub(super) struct MenuItemState {
    key: String,
    input: ButtonInteractions,
    motion: RefCell<Option<ItemMotion>>,
}

impl Default for MenuItemState {
    fn default() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self {
            key: format!(
                "material-menu-item-{}",
                NEXT.fetch_add(1, Ordering::Relaxed)
            ),
            input: ButtonInteractions::new(),
            motion: RefCell::default(),
        }
    }
}

impl MenuItemState {
    pub(super) fn poll(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        let mut motion = self.motion.borrow_mut();
        let Some(motion) = motion.as_mut() else {
            return Ok(false);
        };
        self.input.poll(tx)?;
        if !tx.window_visible() {
            return Ok(false);
        }
        motion.poll(tx)
    }

    pub(super) fn clear(&self) {
        self.input.clear_with_source();
        self.motion.take();
    }
}
