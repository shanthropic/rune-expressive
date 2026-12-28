// Copyright 2022 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Typed field anchors from AndroidX Material3 1.6.0-alpha03 `ExposedDropdownMenu.kt`.
//! Uses the same vertical groups, viewport, dismissal and motion as other menus.

use std::cell::Cell;
use std::rc::Rc;

use rune::{Cx, El, HasPopup, Key, Tx};

use super::{DropdownMenuGroup, DropdownMenuPopup};
use crate::RippleError;

/// A field has one primary anchor and may also have a trailing button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExposedDropdownMenuAnchorType {
    PrimaryNotEditable,
    PrimaryEditable,
    SecondaryEditable,
}

#[derive(Clone, Copy)]
pub(super) struct FieldAnchor<'a> {
    pub bounds: &'a str,
    pub modal: bool,
    pub match_width: bool,
}

/// Retain one controller per text field. Pass its editor's unique Rune key to
/// [`Self::new`]. Use [`Self::menu_anchor`] or [`Self::filtered_menu_anchor`]
/// on the editor or trigger, then [`Self::bounds`] on the surrounding field.
/// Keep expansion and selection in the app model.
pub struct ExposedDropdownMenuBox {
    popup: DropdownMenuPopup,
    primary: String,
    bounds: String,
    match_width: bool,
    secondary_focus: bool,
    editable: Cell<bool>,
    focus_menu: Rc<Cell<bool>>,
    can_focus_menu: Rc<Cell<bool>>,
}

impl ExposedDropdownMenuBox {
    pub fn new(primary_key: impl Into<String>) -> Self {
        let popup = DropdownMenuPopup::new();
        Self {
            bounds: format!("{}-field", popup.key()),
            popup,
            primary: primary_key.into(),
            match_width: true,
            secondary_focus: false,
            editable: Cell::new(false),
            focus_menu: Rc::default(),
            can_focus_menu: Rc::default(),
        }
    }

    /// By default the popup tracks the whole field, including its icon slots.
    pub fn match_anchor_width(mut self, enabled: bool) -> Self {
        self.match_width = enabled;
        self
    }

    /// Rune does not expose the platform's touch exploration service state.
    /// Set this for hosts that want the trailing button to move focus to the menu.
    pub fn focus_from_secondary(mut self, enabled: bool) -> Self {
        self.secondary_focus = enabled;
        self
    }

    /// Mark the field's container, excluding supporting text. Use a separate
    /// element from the primary anchor so the editor keeps its focus key.
    pub fn bounds(&self, field: El) -> El {
        field.key(&self.bounds)
    }

    /// Whether the requested menu has any rows to show in this build. Use this
    /// for a trailing indicator. Disabled rows count; headings and dividers do not.
    pub fn effective_expanded<S: 'static>(
        &self,
        requested: bool,
        groups: &[DropdownMenuGroup<S>],
    ) -> bool {
        requested && groups.iter().any(|group| !group.is_empty())
    }

    /// Like [`Self::menu_anchor`], but takes the caller's open request and the
    /// current filtered groups. Pass both to each anchor and to [`Self::view`].
    /// With no rows, the anchor reports collapsed. Escape on the focused anchor
    /// cancels the request so returning matches won't reopen the menu.
    pub fn filtered_menu_anchor<S: 'static>(
        &self,
        element: El,
        kind: ExposedDropdownMenuAnchorType,
        requested: bool,
        groups: &[DropdownMenuGroup<S>],
        enabled: bool,
        on_change: impl Fn(&mut S, bool) + 'static,
    ) -> El {
        let expanded = self.effective_expanded(requested, groups);
        if !enabled || !requested || expanded {
            return self.menu_anchor(element, kind, expanded, enabled, on_change);
        }
        // No popup owns Escape. Keep dismissal local to this field so an
        // unanswered request cannot intercept Escape elsewhere in the window.
        let change = Rc::new(on_change);
        let dismiss = change.clone();
        let toggle = move |s: &mut S, open| change(s, open);
        self.menu_anchor(element, kind, expanded, enabled, toggle)
            .chain_on_key_preview(move |s: &mut S, event, tx| {
                if event.key != Key::Escape || !event.mods.is_empty() {
                    return false;
                }
                if !tx.key_repeat() {
                    dismiss(s, false);
                }
                true
            })
    }

    /// Attach expansion, accessibility and keyboard handling. For a list that
    /// can become empty, use [`Self::filtered_menu_anchor`]. `enabled` affects
    /// only menu activation. Preserve ordinary editing and Space input. Rune at
    /// this revision has no Compose initial-pass tap observer for descendant
    /// editors. Attach to the editor itself. Its `on_input_press` hook is used
    /// before native selection handling, so expansion can precede drag cancellation.
    pub fn menu_anchor<S: 'static>(
        &self,
        mut element: El,
        kind: ExposedDropdownMenuAnchorType,
        expanded: bool,
        enabled: bool,
        on_change: impl Fn(&mut S, bool) + 'static,
    ) -> El {
        use ExposedDropdownMenuAnchorType::*;
        if kind != SecondaryEditable {
            self.editable.set(kind == PrimaryEditable);
            element = element.key(&self.primary);
        }
        if !enabled {
            return element;
        }
        element = element.has_popup(HasPopup::Menu).expanded(expanded);
        if expanded {
            element = element.controls(self.popup.key());
        }
        if kind != SecondaryEditable {
            element = element.role("combobox");
        }
        let change = Rc::new(on_change);
        let keyboard = change.clone();
        let menu = self.popup.key().to_owned();
        let focus = self.focus_menu.clone();
        if kind == PrimaryEditable {
            let pointer = change.clone();
            let pointer_focus = self.focus_menu.clone();
            let can_focus = self.can_focus_menu.clone();
            element = element.on_input_press(move |s: &mut S, _, _| {
                pointer_focus.set(false);
                pointer(s, !expanded);
                false
            });
            element = element.chain_on_key_preview(move |s: &mut S, event, tx| match event.key {
                Key::Enter => {
                    if !tx.key_repeat() {
                        focus.set(false);
                        keyboard(s, !expanded);
                    }
                    true
                }
                Key::Down | Key::Up | Key::Tab if expanded && can_focus.get() => {
                    focus.set(true);
                    if event.key == Key::Up {
                        tx.focus_previous_in(&menu, true);
                    } else {
                        tx.focus_next_in(&menu, true);
                    }
                    true
                }
                _ => false,
            });
        } else {
            element = element
                .focusable(true)
                .press_on_return()
                .press_on_space_release();
            element = if kind == SecondaryEditable {
                element.role("button").preserve_focus_on_press(true)
            } else {
                element.focus_on_press()
            };
        }
        let primary = self.primary.clone();
        let focus = self.focus_menu.clone();
        let secondary_focus = self.secondary_focus;
        element.chain_on_press(move |s: &mut S, tx: &mut Tx| {
            if kind == PrimaryEditable && tx.press_point().is_some() {
                tx.live_only();
                return;
            }
            let modal =
                kind == PrimaryNotEditable || (kind == SecondaryEditable && secondary_focus);
            focus.set(modal);
            if !modal && !expanded {
                tx.focus(&primary, false);
            }
            change(s, !expanded);
        })
    }

    /// Append the returned popup at the window root. Continue building through exit.
    /// Pass the same open request as [`Self::filtered_menu_anchor`]. If no group
    /// contains an item, the popup clears immediately without changing the request.
    pub fn view<S: 'static>(
        &self,
        cx: &mut Cx<S>,
        expanded: bool,
        groups: Vec<DropdownMenuGroup<S>>,
        on_dismiss: impl Fn(&mut S) + 'static,
    ) -> Result<Option<El>, RippleError> {
        let field = FieldAnchor {
            bounds: &self.bounds,
            modal: !self.editable.get() || self.focus_menu.get(),
            match_width: self.match_width,
        };
        let expanded = self.effective_expanded(expanded, &groups);
        // Only a mounted menu with enabled rows can accept keyboard focus.
        let has_target = expanded && groups.iter().any(DropdownMenuGroup::has_enabled_item);
        let result =
            self.popup
                .view_inner(cx, expanded, &self.primary, groups, on_dismiss, Some(field));
        self.can_focus_menu
            .set(has_target && matches!(result, Ok(Some(_))));
        if !self.popup.is_mounted() {
            self.focus_menu.set(false);
        }
        result
    }

    pub fn is_mounted(&self) -> bool {
        self.popup.is_mounted()
    }

    pub fn poll(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        self.popup.poll(tx)
    }

    pub fn clear(&self) {
        self.popup.clear();
        self.focus_menu.set(false);
        self.can_focus_menu.set(false);
    }
}
