// Copyright 2025 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Action overflow from Material3 1.6.0-alpha03 `AppBarRow.kt`, `AppBarColumn.kt`
//! and `AppBarDsl.kt`. Both orientations use the Expressive vertical popup.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use rune::{Color, Cx, El, Spring, Transition, Tx, col, el, row};

use super::{layout_scale, pixels};
use crate::components::button::ButtonInteractions;
use crate::components::icon_button::{IconButton, IconToggleButton};
use crate::components::menu::{
    CheckableDropdownMenuItem, DropdownMenuGroup, DropdownMenuItem, DropdownMenuPopup, MenuItem,
};
use crate::interaction::RippleError;
use crate::layout::{MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP, MinimumInteractiveComponentSize};

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct ActionSpace {
    pub vertical: bool,
    pub extent: f32,
    pub interactive: bool,
    pub focusable: bool,
}

/// One retained controller per action strip. Clones share the popup and button
/// interactions. Poll from the application hook, including during menu exit.
/// Call [`Self::clear`] on removal or before reordering or replacing actions.
#[derive(Clone, Default)]
pub struct AppBarMenuState(Rc<State>);

#[derive(Default)]
struct State {
    generation: Cell<u64>,
    identity: Cell<u64>,
    showing: Cell<bool>,
    visible: Cell<usize>,
    count: Cell<usize>,
    buttons: RefCell<Vec<ButtonInteractions>>,
    indicator: ButtonInteractions,
    popup: DropdownMenuPopup,
}

impl AppBarMenuState {
    /// Apply `.overlay_target(AppBarMenuState::OVERLAY_TARGET)` once at the
    /// window root so menus escape bar clips and scroll viewports.
    pub const OVERLAY_TARGET: &'static str = "material-action-menus";

    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_showing(&self) -> bool {
        self.0.showing.get()
    }

    pub fn show(&self) {
        self.0.showing.set(true);
    }

    pub fn dismiss(&self) {
        self.0.showing.set(false);
    }

    /// Visible actions, excluding the indicator.
    pub fn visible_item_count(&self) -> usize {
        self.0.visible.get()
    }

    pub fn overflow_count(&self) -> usize {
        self.0.count.get() - self.visible_item_count()
    }

    pub fn poll(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        let mut changed = ButtonInteractions::poll_all(&self.0.buttons.borrow(), tx)?;
        changed |= self.0.indicator.poll_button(tx)?;
        changed |= self.0.popup.poll(tx)?;
        Ok(changed)
    }

    /// Cancel interactions and give the next strip a fresh Rune path, so a
    /// release over a replacement at the same index cannot activate it.
    pub fn clear(&self) {
        self.0.identity.set(self.0.identity.get().wrapping_add(1));
        self.dismiss();
        self.0.count.set(0);
        self.0.visible.set(0);
        for button in self.0.buttons.take() {
            button.clear();
        }
        self.0.indicator.clear();
        self.0.popup.clear();
    }

    fn attach(&self, strip: El) -> El {
        let generation = self.0.generation.get().wrapping_add(1);
        self.0.generation.set(generation);
        let state = self.clone();
        strip.on_unmount_any(move |tx| {
            tx.live_only();
            if state.0.generation.get() == generation {
                state.clear();
            }
        })
    }
}

type Icon<'a> = Box<dyn FnOnce(Color, f32) -> El + 'a>;
type Toggle<S> = Box<dyn Fn(&mut S, bool)>;
type Inline<'a, S> = Box<dyn FnOnce(&mut Cx<S>) -> El + 'a>;

enum Action<'a, S: 'static> {
    Click {
        label: String,
        icon: Icon<'a>,
        press: Box<dyn Fn(&mut S)>,
    },
    Toggle {
        label: String,
        icon: Icon<'a>,
        checked: bool,
        change: Toggle<S>,
    },
    Custom {
        extent: f32,
        inline: Inline<'a, S>,
        menu: Box<dyn FnOnce(AppBarMenuState) -> MenuItem<S> + 'a>,
    },
}

impl<S: 'static> Action<'_, S> {
    fn inline(
        self,
        cx: &mut Cx<S>,
        button: &ButtonInteractions,
        enabled: bool,
    ) -> Result<El, RippleError> {
        Ok(match self {
            Self::Click { label, icon, press } => IconButton::new(&label)
                .enabled(enabled)
                .view_with_interactions(cx, button, icon, press)?
                .help(label)
                .help_above(),
            Self::Toggle {
                label,
                icon,
                checked,
                change,
            } => IconToggleButton::new(&label, checked)
                .enabled(enabled)
                .view_with_interactions(cx, button, icon, change)?
                .help(label)
                .help_above(),
            Self::Custom { inline, .. } => inline(cx),
        })
    }

    fn menu(self, state: AppBarMenuState, enabled: bool) -> MenuItem<S> {
        match self {
            Self::Click { label, press, .. } => DropdownMenuItem::new(label, move |s| {
                press(s);
                state.dismiss();
            })
            .enabled(enabled)
            .into(),
            Self::Toggle {
                label,
                checked,
                change,
                ..
            } => CheckableDropdownMenuItem::new(label, checked, move |s, value| {
                change(s, value);
                state.dismiss();
            })
            .enabled(enabled)
            .into(),
            Self::Custom { menu, .. } => menu(state),
        }
    }
}

/// A logical sequence of actions with a trailing overflow menu. The first
/// item that does not fit and all following items move to the menu. The
/// indicator reserves one slot unless the final action can take its place.
///
/// Top app bars and floating toolbars supply a bounded main axis automatically
/// when this is the only action strip. Elsewhere it fills and measures the
/// available axis, or wraps its contents under an explicit [`Self::available_extent`].
/// Give it at least one full hit target. For a vertical toolbar use
/// [`Self::view_vertical`]. Install [`AppBarMenuState::OVERLAY_TARGET`] at the root.
pub struct AppBarRow<'a, S: 'static> {
    items: Vec<(Action<'a, S>, bool)>,
    max: usize,
    available: Option<f32>,
    more_label: String,
    indicator: Option<(f32, El)>,
}

impl<S: 'static> Default for AppBarRow<'_, S> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a, S: 'static> AppBarRow<'a, S> {
    pub fn new() -> Self {
        Self {
            items: vec![],
            max: usize::MAX,
            available: None,
            more_label: "More options".into(),
            indicator: None,
        }
    }

    /// Total slots including overflow. The default has no count limit.
    /// A zero cap still leaves the menu reachable.
    pub fn max_item_count(mut self, count: usize) -> Self {
        self.max = count.max(1);
        self
    }

    /// Additional cap in dp, useful to reserve title space in a top bar.
    pub fn available_extent(mut self, dp: f32) -> Self {
        self.available = dp.is_finite().then_some(dp.max(0.0));
        self
    }

    pub fn clickable_item(
        mut self,
        label: impl Into<String>,
        icon: impl FnOnce(Color, f32) -> El + 'a,
        on_click: impl Fn(&mut S) + 'static,
    ) -> Self {
        self.items.push((
            Action::Click {
                label: label.into(),
                icon: Box::new(icon),
                press: Box::new(on_click),
            },
            true,
        ));
        self
    }

    pub fn toggleable_item(
        mut self,
        label: impl Into<String>,
        checked: bool,
        icon: impl FnOnce(Color, f32) -> El + 'a,
        on_change: impl Fn(&mut S, bool) + 'static,
    ) -> Self {
        self.items.push((
            Action::Toggle {
                label: label.into(),
                checked,
                icon: Box::new(icon),
                change: Box::new(on_change),
            },
            true,
        ));
        self
    }

    /// Set the last built-in item's availability in both presentations.
    pub fn item_enabled(mut self, enabled: bool) -> Self {
        if let Some((_, value)) = self.items.last_mut() {
            *value = enabled;
        }
        self
    }

    /// Rune has no pre-layout intrinsic size query for arbitrary elements.
    /// Supply the inline width (vertical: height) including margins. Only the
    /// active presentation is built. Custom content owns enabling, interactions
    /// and dismissal; capture the supplied state and call `dismiss()` as needed.
    pub fn custom_item<M: Into<MenuItem<S>>>(
        mut self,
        extent: f32,
        inline: impl FnOnce(&mut Cx<S>) -> El + 'a,
        menu: impl FnOnce(AppBarMenuState) -> M + 'a,
    ) -> Self {
        self.items.push((
            Action::Custom {
                extent,
                inline: Box::new(inline),
                menu: Box::new(move |state| menu(state).into()),
            },
            true,
        ));
        self
    }

    pub fn overflow_label(mut self, label: impl Into<String>) -> Self {
        self.more_label = label.into();
        self
    }

    /// Replace the default vertical dots. Supply a focusable control that
    /// calls `show()` and its occupied width (vertical: height) in dp. The
    /// popup installs its own key, expansion and focus-return semantics.
    pub fn overflow_indicator(mut self, extent: f32, control: El) -> Self {
        self.indicator = Some((extent, control));
        self
    }

    pub fn view(self, cx: &mut Cx<S>, state: &AppBarMenuState) -> Result<El, RippleError> {
        self.build(cx, state, false)
    }

    /// Column placement from top to bottom for vertical floating toolbars.
    pub fn view_vertical(self, cx: &mut Cx<S>, state: &AppBarMenuState) -> Result<El, RippleError> {
        self.build(cx, state, true)
    }

    fn build(
        self,
        cx: &mut Cx<S>,
        state: &AppBarMenuState,
        vertical: bool,
    ) -> Result<El, RippleError> {
        let scale = layout_scale(cx);
        let id = format!("{}-{}", state.0.popup.key(), state.0.identity.get());
        let key = format!("{id}-strip");
        let mut strip = if vertical { col() } else { row() }
            .key(&key)
            .motion(Spring::NONE)
            .transition(Transition::none())
            .items_start();
        let space = cx
            .provided::<ActionSpace>()
            .filter(|s| s.vertical == vertical);
        if space.as_ref().is_some_and(|s| !s.interactive) {
            // Portals inherit the owner's inertness. Never leave an inert
            // modal mounted while a toolbar hides its content.
            state.dismiss();
            state.0.popup.clear();
        }
        let focusable = space.as_ref().is_none_or(|s| s.focusable);
        let limit = space.map(|s| s.extent).or(self.available);
        let available = if let Some(limit) = limit {
            strip = strip.w_fit().h_fit();
            limit.min(self.available.unwrap_or(limit))
        } else {
            strip = if vertical {
                strip.h_full().w_fit()
            } else {
                strip.w_full().h_fit()
            };
            cx.layout_with(&key, move |r| r[2 + usize::from(vertical)])
                .unwrap_or_else(|| {
                    if vertical {
                        cx.window_height()
                    } else {
                        cx.window_width()
                    }
                })
        };
        let target = MinimumInteractiveComponentSize::current(cx)
            .dp()
            .max(MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP);
        let count = self.items.len();
        let reserve = pixels(self.indicator.as_ref().map_or(target, |i| i.0), scale);
        if reserve == 0.0 {
            return Err(RippleError::InvalidSize);
        }
        let mut space = (pixels(available, scale) - reserve).max(0.0);
        let mut occupied = 0.0;
        let mut visible = 0;
        for (item, _) in &self.items {
            let last = visible + 1 == count;
            let size = pixels(
                match item {
                    Action::Custom { extent, .. } => *extent,
                    _ => target,
                },
                scale,
            );
            if size == 0.0 {
                return Err(RippleError::InvalidSize);
            }
            if (!last && visible + 1 == self.max) || size > space + if last { reserve } else { 0.0 }
            {
                break;
            }
            visible += 1;
            occupied += size;
            space -= size;
        }
        if limit.is_some() {
            // The action count already determines the intrinsic extent. In
            // particular it must not shrink to the size of a FAB reveal clip.
            if visible < count {
                occupied += reserve;
            }
            let length = occupied / scale;
            strip = if vertical {
                strip.h(length)
            } else {
                strip.w(length)
            }
            .shrink_by(0.0);
        }
        let retained = &state.0;
        if retained.visible.get() != visible || retained.count.get() != count {
            // A different suffix changes the identity of every menu row.
            retained.popup.clear();
            retained.visible.set(visible);
            retained.count.set(count);
        }
        let mut buttons = retained.buttons.borrow_mut();
        for removed in buttons.iter().skip(visible) {
            removed.clear();
        }
        buttons.resize_with(visible, ButtonInteractions::new);
        let mut actions = self.items.into_iter();
        for (i, (item, enabled)) in actions.by_ref().take(visible).enumerate() {
            let action = item.inline(cx, &buttons[i], enabled)?;
            let wrapper = if vertical { col() } else { row() };
            strip = strip.child(
                wrapper
                    .key(format!("{id}-item-{i}"))
                    .transition(Transition::none())
                    .w_fit()
                    .h_fit()
                    .child(if focusable {
                        action
                    } else {
                        action.focusable(false)
                    }),
            );
        }
        drop(buttons);
        if visible == count {
            state.dismiss();
            retained.indicator.clear();
            return Ok(state.attach(strip));
        }
        let anchor = format!("{id}-more");
        let trigger = if let Some((_, custom)) = self.indicator {
            retained.indicator.clear();
            custom
        } else {
            let open = state.clone();
            IconButton::new(&self.more_label)
                .view_with_interactions(cx, &retained.indicator, more_icon, move |_| {
                    if open.is_showing() {
                        open.dismiss()
                    } else {
                        open.show()
                    }
                })?
                .help(self.more_label)
                .help_above()
        };
        let showing = state.is_showing();
        let trigger = retained
            .popup
            .trigger(trigger, &anchor, showing)
            .transition(Transition::none());
        strip = strip.child(if focusable {
            trigger
        } else {
            trigger.focusable(false)
        });
        if showing || retained.popup.is_mounted() {
            let group = actions.fold(DropdownMenuGroup::new(), |group, (action, enabled)| {
                group.item(action.menu(state.clone(), enabled))
            });
            let close = state.clone();
            if let Some(popup) =
                retained
                    .popup
                    .view(cx, showing, &anchor, vec![group], move |_| close.dismiss())?
            {
                strip = strip.portal(AppBarMenuState::OVERLAY_TARGET, popup);
            }
        }
        Ok(state.attach(strip))
    }
}

fn more_icon(tint: Color, size: f32) -> El {
    let d = size / 6.0;
    col()
        .size(size, size)
        .center()
        .gap(d * 0.5)
        .children((0..3).map(|_| el().size(d, d).radius(d / 2.0).fill(tint)))
}
