// Copyright 2022 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Vertical menus from AndroidX Material3 1.6.0-alpha03, `Menu.kt` and
//! `MenuDefaults.kt`. A [`DropdownMenuPopup`] owns a temporary, focusable
//! overlay. [`DropdownMenuGroup`] supplies the surface around related items.
//!
//! Keep expansion, checked values and selection in the application model. An
//! action closes the popup only if its callback changes that model. Build the
//! popup alongside the **window root's** content, outside any clipping scroll
//! viewport. Connect a focusable control with [`DropdownMenuPopup::trigger`].
//!
//! ```text
//! let mut root = root.child(s.popup.trigger(button, "options", s.open));
//! let actions = DropdownMenuGroup::new()
//!     .item(DropdownMenuItem::new("Save", |s: &mut State| {
//!         s.save();
//!         s.open = false;
//!     }))
//!     .item(CheckableDropdownMenuItem::new("Show hints", s.hints,
//!         |s: &mut State, checked| s.hints = checked));
//! if let Some(menu) = s.popup.view(cx, s.open, "options", vec![actions], |s| s.open = false)? {
//!     root = root.child(menu);
//! }
//! ```
//!
//! Rune tracks scrolled and sticky anchor layout in window points. Ancestor
//! paint transforms such as zoom are absent from `Cx::window_layout`. Use an
//! untransformed trigger. For RTL, provide [`crate::LayoutDirection::Rtl`]
//! when building the popup and apply Rune's RTL direction at the root.

mod defaults;
mod exposed;
mod group;
mod item;
mod position;

pub use defaults::MenuDefaults;
pub use defaults::MenuGroupShapes;
pub use defaults::MenuItemColors;
pub use defaults::MenuItemPalette;
pub use defaults::MenuItemShapes;
pub use defaults::SelectableMenuItemColors;
pub use exposed::ExposedDropdownMenuAnchorType;
pub use exposed::ExposedDropdownMenuBox;
pub use group::DropdownMenuGroup;
pub use item::CheckableDropdownMenuItem;
pub use item::DropdownMenuItem;
pub use item::MenuItem;
pub use item::SelectableDropdownMenuItem;
pub use position::DropdownMenuPopupPositionProvider;
pub use position::MenuAnchorPosition;
pub use position::MenuPlacement;
pub use position::MenuPositionScope;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use rune::text::RichLayoutOptions;
use rune::{
    Align, Anim, Cx, El, HasPopup, LineHeightMode, Live, PointerButton, Side, Transition, Tx,
    TxHandler, col,
};

use super::button::button_direction;
use crate::motion::ScalarMotion;
use crate::{
    MotionRole, MotionSpec, RippleError, ScrollViewport, TextStyleScope, ThemeValues,
    TypographyStyle,
};
use group::MenuGroupState;
use position::MenuViewport;

const CLOSED_SCALE: f32 = 0.8;

fn text_width<S: 'static>(cx: &Cx<S>, value: &str, style: TypographyStyle) -> f32 {
    let merged = TextStyleScope::current(cx).merge(style.as_override());
    let Ok(font) = merged.resolve_scaled_font(style.font, cx.system_text_scale(), cx.env().scale)
    else {
        return 0.0;
    };
    let options = RichLayoutOptions::new().line_height_mode(LineHeightMode::Absolute);
    rune::text::measure_with(value, &[], font, None, options).0
}

struct MenuTrigger {
    anchor: String,
    controls: Option<String>,
}

impl MenuTrigger {
    fn new(popup: &DropdownMenuPopup, anchor: &str, expanded: bool) -> Self {
        Self {
            anchor: anchor.to_owned(),
            controls: expanded.then(|| popup.key.clone()),
        }
    }

    fn apply(self, button: El) -> El {
        let trigger = button
            .key(self.anchor)
            .focus_on_press()
            .press_on_return()
            .press_on_space_release()
            .has_popup(HasPopup::Menu)
            .expanded(self.controls.is_some());
        if let Some(key) = self.controls {
            trigger.controls(key)
        } else {
            trigger
        }
    }
}

/// A retained vertical popup. Give each trigger its own controller. Keep the
/// groups and their rows in stable logical order while the popup is mounted.
pub struct DropdownMenuPopup {
    key: String,
    position: DropdownMenuPopupPositionProvider,
    focusable: bool,
    dismiss_on_click_outside: bool,
    state: RefCell<Option<PopupState>>,
}

impl Default for DropdownMenuPopup {
    fn default() -> Self {
        Self::new()
    }
}

impl DropdownMenuPopup {
    /// Prefers the space below the anchor. Escape, platform back and an
    /// outside press request dismissal. Focus returns to the trigger on close.
    pub fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let id = NEXT
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .expect("menu keys exhausted");
        Self {
            key: format!("material-menu-{id}"),
            position: DropdownMenuPopupPositionProvider::default(),
            focusable: true,
            dismiss_on_click_outside: true,
            state: RefCell::new(None),
        }
    }

    /// The stable Rune key of the overlay, for the trigger's `controls` relation.
    pub fn key(&self) -> &str {
        &self.key
    }

    /// Connect a button to the popup. The button's handler still owns opening
    /// it. Use the same unique `anchor_key` and `expanded` in [`Self::view`].
    /// Take focus on pointer press so Rune can restore the trigger on dismissal
    /// even if the user switches from pointer to keyboard inside the menu.
    pub fn trigger(&self, button: El, anchor_key: &str, expanded: bool) -> El {
        MenuTrigger::new(self, anchor_key, expanded).apply(button)
    }

    /// Changes placement, including the origin for the popup's scale motion.
    pub fn position_provider(mut self, provider: DropdownMenuPopupPositionProvider) -> Self {
        self.position = provider;
        self
    }

    /// By default Rune traps focus and blocks background input. Set this to
    /// `false` to keep the parent interactive, for example in a cascading menu.
    /// In that mode outside presses also reach the elements underneath, and
    /// Escape and platform back remain with the enclosing focus scope. The
    /// popup still shields its entire surface, including headings and gaps.
    pub fn focusable(mut self, focusable: bool) -> Self {
        self.focusable = focusable;
        self
    }

    /// Whether a click outside the menu requests dismissal.
    pub fn dismiss_on_click_outside(mut self, dismiss: bool) -> Self {
        self.dismiss_on_click_outside = dismiss;
        self
    }

    /// Includes the exit transition and any Back swipe still in progress.
    /// Rune routes each phase independently, so a host forwarding predictive
    /// Back must send the final commit or cancellation to release the trap.
    /// When both this and the caller's `expanded` flag are false, the caller
    /// can skip constructing the groups entirely.
    pub fn is_mounted(&self) -> bool {
        self.state.borrow().is_some()
    }

    /// Builds a popup in window coordinates. Supply the groups through exit;
    /// removing all items or the anchor clears the popup immediately.
    /// The widest group sets the width. Tall menus scroll as a single column
    /// within the visible viewport, clear of safe areas and the keyboard.
    /// On mobile web, observing this viewport opts the mounted menu into
    /// Rune's manual keyboard positioning under `KeyboardShift::Auto`.
    /// Rune manages pointer capture, focus, vertical roving and type selection.
    pub fn view<S: 'static>(
        &self,
        cx: &mut Cx<S>,
        expanded: bool,
        anchor_key: &str,
        groups: Vec<DropdownMenuGroup<S>>,
        on_dismiss: impl Fn(&mut S) + 'static,
    ) -> Result<Option<El>, RippleError> {
        self.view_inner(cx, expanded, anchor_key, groups, on_dismiss, None)
    }

    fn view_inner<S: 'static>(
        &self,
        cx: &mut Cx<S>,
        expanded: bool,
        anchor_key: &str,
        groups: Vec<DropdownMenuGroup<S>>,
        on_dismiss: impl Fn(&mut S) + 'static,
        exposed: Option<exposed::FieldAnchor<'_>>,
    ) -> Result<Option<El>, RippleError> {
        // A matched field width can be nonzero even when filtering removed every row.
        if groups.iter().all(DropdownMenuGroup::is_empty) {
            self.clear();
            return Ok(None);
        }
        // DropdownMenuPopup mounts while either the current or target state
        // is expanded. Interrupting an entrance releases focus immediately.
        if !expanded {
            let can_exit = self
                .state
                .borrow()
                .as_ref()
                .is_some_and(|state| state.entered);
            if !can_exit || cx.is_reduced_motion() {
                self.clear();
                return Ok(None);
            }
        }
        let Some(anchor) = cx.window_layout(exposed.map_or(anchor_key, |field| field.bounds))
        else {
            self.clear();
            return Ok(None);
        };
        let viewport = MenuViewport::current(cx);
        let [w, h] = viewport.size();
        let [max_width, max_height] = if exposed.is_some() {
            [w, viewport.exposed_height(anchor)]
        } else {
            // On very short windows the preferred margins would leave less than
            // one target. Let the position provider center the oversize viewport.
            let minimum = crate::layout::MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP;
            let [width, height] = self.position.max_size([w, h]);
            [width.max(w.min(minimum)), height.max(h.min(minimum))]
        };
        let width = if exposed.is_some_and(|field| field.match_width) {
            anchor[2].min(max_width)
        } else {
            let retained = self.state.borrow();
            let previous = retained.as_ref().map_or(&[][..], |state| &state.groups);
            groups
                .iter()
                .enumerate()
                .map(|(index, group)| group.natural_width(cx, previous.get(index)))
                .fold(0.0, f32::max)
                .min(max_width)
        };
        if width <= 2.0 * MenuDefaults::ITEM_OUTER_HORIZONTAL_PADDING_DP || max_height <= 0.0 {
            self.clear();
            return Ok(None);
        }

        let theme = ThemeValues::current(cx);
        let spatial = theme.motion(MotionRole::FastSpatial);
        let effects = theme.motion(MotionRole::FastEffects);
        spatial.validate()?;
        effects.validate()?;
        let mut retained = self.state.borrow_mut();
        let state = retained.get_or_insert_with(|| PopupState::new(spatial, effects));
        let count = groups.len();
        if count < state.groups.len() {
            for removed in state.groups.drain(count..) {
                removed.clear();
            }
        }
        state.groups.resize_with(count, MenuGroupState::default);
        let mut content = col()
            .key(&state.content_key)
            .w(width)
            .h_fit()
            .shrink_by(0.0)
            .gap(MenuDefaults::GROUP_SPACING_DP);
        let modal = exposed.map_or(self.focusable, |field| field.modal);
        let preserve_editor_focus = exposed.is_some() && !modal;
        for (index, group) in groups.into_iter().enumerate() {
            let prefix = format!("{}-{index}", state.content_key);
            content = content.child(group.view(
                cx,
                &state.groups[index],
                (index, count),
                width,
                &prefix,
                preserve_editor_focus,
            )?);
        }

        // The content height settles during Rune's layout read pass. Only clip
        // when scrolling is needed so the group shadows can extend past the box.
        let height = cx
            .layout_size(&state.content_key)
            .map_or(0.0, |size| size[1]);
        let placement = self.position.resolve_in(
            anchor,
            viewport,
            [width, height.min(max_height)],
            button_direction(cx),
            cx.env().scale,
            exposed.is_some(),
        );
        let mut body = if height > max_height {
            state
                .viewport
                .view(cx, content)
                .h(max_height)
                .scroll_mouse_drag(true)
        } else {
            col().h_fit().child(content)
        };
        state.expanded = expanded;
        state.spatial = spatial;
        state.effects = effects;
        if cx.is_reduced_motion() {
            state.snap_open();
        } else if state.needs_retarget() {
            body = body.child(crate::motion::poll_after_build());
        }
        let [ox, oy] = placement.origin;
        let body = body
            .w(width)
            .origin(ox, oy)
            .live_scale(&state.scale_live)
            .live_opacity(&state.alpha_live);
        // Rune's accessibility mask follows keyed anchors, not explicit
        // rectangles. Anchor the menu to its trigger at the boundary origin.
        // The outer boundary supplies Material's exact window position, also
        // visible to window_layout when a row anchors another popup.
        let bounds_key = format!("{}-bounds", self.key);
        let bounds = col()
            .key(&bounds_key)
            .w(width)
            .h(height.min(max_height))
            .anchored_rect(
                [placement.x, placement.y, width, 0.0],
                Side::Bottom,
                Align::Start,
                0.0,
            )
            .anchored_scope(anchor_key)
            .unmirrored()
            .anchored_flip(false)
            .anchored_flip_align(false)
            .anchored_shift(false)
            .frame_motion(Anim::INSTANT)
            .transition(Transition::none());
        let mut popup = col()
            .key(&self.key)
            .w(width)
            .h_fit()
            .anchored_backdrop(anchor_key)
            .anchored_in(bounds_key)
            .frame_motion(Anim::INSTANT)
            .transition(Transition::none())
            .role("menu")
            .labelled_by(anchor_key)
            .focus_group()
            .preserve_focus_on_press(true)
            .no_focus_follows();
        if !modal {
            // Rune needs a primary handler as well as `hit` on a menu. Keep
            // the space between rows passive, including while the body exits.
            popup = popup
                .hit()
                .on_hover_handler(TxHandler::any(|tx| tx.live_only()));
        }
        let body = if expanded {
            body
        } else {
            body.inert().a11y_hidden()
        };
        let field = exposed.map(|_| {
            [
                anchor[0] - placement.x,
                anchor[1] - placement.y,
                anchor[2],
                anchor[3],
            ]
        });
        let popup = self.bind_dismissal(
            popup.child(body),
            state,
            anchor_key,
            on_dismiss,
            modal,
            field,
        );
        Ok(Some(bounds.child(popup)))
    }

    fn bind_dismissal<S: 'static>(
        &self,
        mut popup: El,
        state: &PopupState,
        anchor_key: &str,
        on_dismiss: impl Fn(&mut S) + 'static,
        modal: bool,
        field: Option<[f32; 4]>,
    ) -> El {
        // More than one Back commit can reach the same handler before Rune
        // rebuilds. A fresh expanded view permits another dismissal request.
        let requested = Cell::new(false);
        let dismiss = Rc::new(move |s: &mut S| {
            if !requested.replace(true) {
                on_dismiss(s);
            }
        });
        let expanded = state.expanded;
        if modal {
            // Rune routes each phase separately, before the app and Escape.
            // Keep a swipe begun during exit here through its terminal event.
            let active = state.back_active.clone();
            let back = dismiss.clone();
            popup = popup
                .focus_return(anchor_key)
                .on_back_gesture(move |s: &mut S, event, tx| {
                    active.set(event.edge().is_some());
                    if expanded && event.is_commit() {
                        back(s);
                    } else {
                        tx.live_only();
                        if !expanded && !active.get() {
                            tx.request_poll();
                        }
                    }
                    true
                });
            if !expanded {
                return popup.modal_trap();
            }
            let request = dismiss.clone();
            popup = popup
                .modal(self.dismiss_on_click_outside, move |s: &mut S| request(s))
                .modal_secondary_repost(false);
        } else {
            state.back_active.set(false);
            if !expanded {
                return popup.a11y_hidden();
            }
            if field.is_some() {
                let back = dismiss.clone();
                let escape = dismiss.clone();
                popup = popup
                    .on_back_gesture(move |s: &mut S, event, tx| {
                        if event.is_commit() {
                            back(s);
                        } else {
                            tx.live_only();
                        }
                        true
                    })
                    .on_escape(move |s: &mut S, _| escape(s));
            }
        }
        if !self.dismiss_on_click_outside {
            return popup;
        }
        // Rune modals already handle primary and secondary outside presses.
        // The passive observer fills in middle clicks and non-modal dismissal.
        popup.on_any_press(move |s: &mut S, button, p, tx| {
            if (!modal || button == PointerButton::Middle)
                && (p.x < 0.0 || p.y < 0.0 || p.x >= p.w || p.y >= p.h)
                && !field
                    .is_some_and(|[x, y, w, h]| p.x >= x && p.x < x + w && p.y >= y && p.y < y + h)
            {
                dismiss(s);
            } else {
                tx.live_only();
            }
        })
    }

    /// Advance the popup, groups and items from the application's poll hook.
    /// Rebuild when this returns `true`. Scale and opacity update directly.
    pub fn poll(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        let mut retained = self.state.borrow_mut();
        let Some(state) = retained.as_mut() else {
            return Ok(false);
        };
        let mut rebuild = false;
        for group in &state.groups {
            rebuild |= group.poll(tx)?;
        }
        // Items must still cancel held contacts and keys on suspension.
        if !tx.window_visible() {
            state.back_active.set(false);
            return Ok(rebuild);
        }
        if !state.advance(tx)? && !state.expanded && !state.back_active.get() {
            *retained = None;
            return Ok(true);
        }
        Ok(rebuild)
    }

    /// Cancel retained interactions before removing the popup or changing
    /// the identity or order of actions at existing indices.
    pub fn clear(&self) {
        *self.state.borrow_mut() = None;
    }
}

struct PopupState {
    content_key: String,
    groups: Vec<MenuGroupState>,
    viewport: ScrollViewport,
    back_active: Rc<Cell<bool>>,
    // Keep the last completed state across repeated exit/entry reversals.
    entered: bool,
    expanded: bool,
    spatial: MotionSpec,
    effects: MotionSpec,
    scale: ScalarMotion,
    alpha: ScalarMotion,
    scale_live: Live<f32>,
    alpha_live: Live<f32>,
}

impl PopupState {
    fn new(spatial: MotionSpec, effects: MotionSpec) -> Self {
        // A fresh path after clear() prevents an old press from activating a
        // replacement action at the same index.
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        Self {
            content_key: format!("material-menu-content-{id}"),
            groups: Vec::new(),
            viewport: ScrollViewport::new(),
            back_active: Rc::default(),
            entered: false,
            expanded: true,
            spatial,
            effects,
            scale: ScalarMotion::Rest(CLOSED_SCALE),
            alpha: ScalarMotion::Rest(0.0),
            scale_live: Live::new(CLOSED_SCALE),
            alpha_live: Live::new(0.0),
        }
    }

    fn snap_open(&mut self) {
        self.entered = true;
        self.scale = ScalarMotion::Rest(1.0);
        self.alpha = ScalarMotion::Rest(1.0);
        self.scale_live.snap(1.0);
        self.alpha_live.snap(1.0);
    }

    fn needs_retarget(&self) -> bool {
        self.alpha.target() != f32::from(self.expanded)
    }

    fn settled(&self) -> bool {
        // A spring can cross its target before both tracks finish.
        !self.needs_retarget()
            && matches!(
                (self.scale, self.alpha),
                (ScalarMotion::Rest(_), ScalarMotion::Rest(_))
            )
    }

    fn advance(&mut self, tx: &mut Tx) -> Result<bool, RippleError> {
        if self.settled() {
            return Ok(false);
        }
        // Stage both lanes before publishing. ScalarMotion retains velocity
        // across reversals and accepts finite native curve overrides.
        let now = Duration::try_from_secs_f64(tx.t()).map_err(|_| RippleError::InvalidTime)?;
        let scale = self.scale.retarget(
            if self.expanded { 1.0 } else { CLOSED_SCALE },
            self.spatial,
            now,
            false,
        )?;
        let alpha = self
            .alpha
            .retarget(f32::from(self.expanded), self.effects, now, false)?;
        let (s, _) = scale.sample(now)?;
        let (a, _) = alpha.sample(now)?;
        let running = scale.running(now) || alpha.running(now);
        self.scale = if running {
            scale
        } else {
            ScalarMotion::Rest(s)
        };
        self.alpha = if running {
            alpha
        } else {
            ScalarMotion::Rest(a)
        };
        self.scale_live.snap(s.max(0.0));
        self.alpha_live.snap(a.clamp(0.0, 1.0));
        if running {
            tx.wake_after(Duration::ZERO);
        } else if self.expanded {
            self.entered = true;
        }
        Ok(running)
    }
}

impl Drop for PopupState {
    fn drop(&mut self) {
        for group in &self.groups {
            group.clear();
        }
    }
}
