// Copyright 2023-2026 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! In-layout and modal bottom sheets from AndroidX Material3 1.6.0-alpha03,
//! `BottomSheet.kt`, `ModalBottomSheet.kt`, `SheetDefaults.kt` and tokens 41.1.19.
//!
//! Retain one [`SheetState`] and [`BottomSheetScope`] per sheet. Mount the view
//! as the last child of a bounded container. It fills that container out of flow;
//! the sheet measures its content and moves relative to the container's top.
//! Call [`SheetState::poll`] and [`BottomSheetScope::poll`] while mounted and
//! rebuild if either returns `true`.
//! Consume [`SheetState::take_dismissed`] for user dismissals. A programmatic
//! [`SheetState::hide`] releases modal input without sending a dismissal event.
//! A hidden sheet can stay mounted for a later [`SheetState::show`]. Its host
//! retains the measured height and unmounts the handle and content, including
//! nested modals. Keep application state outside the content subtree. Showing
//! the sheet measures the content again. While waiting for a nonempty layout,
//! load data from the host since the content may have no mounted elements.
//! On removal call [`SheetState::clear`] to rearm automatic modal entrance.
//!
//! Rune's visual clip leaves partially covered controls in the Tab order.
//! Keyboard navigation into the content requests expansion, even for a control
//! already in view. If expansion is vetoed, visible controls keep focus. Rune
//! steps past fully clipped controls one commit at a time, using the last
//! presented bounds. Collapsing with content focused returns focus to the
//! handle or, when unavailable, the panel.
//!
//! Rune owns scrolling and gesture arbitration. Supply a shrinkable, bounded
//! scroll viewport for long content. The host has no Compose nested pre-scroll
//! or residual-fling handoff. Rounded shapes use Rune's native clip and shadow;
//! cut, custom and oversized shapes retain their fill with a rectangular content
//! clip and no shadow. Provide [`crate::LayoutDirection`] alongside Rune's
//! direction for standalone paths and asymmetric physical insets.

mod state;
mod view;

pub use state::*;
pub use view::BottomSheetScope;

use rune::{Color, Cx, El};

use crate::color::material_copy_alpha;
use crate::elevation::Elevation;
use crate::shape::{Shape, ShapeRole};
use crate::theme::ThemeValues;

/// Shared Material defaults, in logical points.
pub struct BottomSheetDefaults;

impl BottomSheetDefaults {
    pub const SHEET_MAX_WIDTH_DP: f32 = 640.0;
    pub const ELEVATION_DP: f32 = Elevation::Level1.dp();
    pub const DRAG_HANDLE_WIDTH_DP: f32 = 32.0;
    pub const DRAG_HANDLE_HEIGHT_DP: f32 = 4.0;
    pub const DRAG_HANDLE_VERTICAL_PADDING_DP: f32 = 22.0;
    pub const SCRIM_OPACITY: f32 = 0.32;

    pub fn expanded_shape<S: 'static>(cx: &Cx<S>) -> Shape {
        ThemeValues::current(cx).shape(ShapeRole::ExtraLargeTop)
    }

    pub fn hidden_shape<S: 'static>(cx: &Cx<S>) -> Shape {
        ThemeValues::current(cx).shape(ShapeRole::None)
    }

    pub fn container_color<S: 'static>(cx: &Cx<S>) -> Color {
        ThemeValues::current(cx).color_scheme.surface_container_low
    }

    pub fn scrim_color<S: 'static>(cx: &Cx<S>) -> Color {
        material_copy_alpha(
            ThemeValues::current(cx).color_scheme.scrim,
            Self::SCRIM_OPACITY,
        )
    }

    /// Physical `[top, right, bottom, left]` safe drawing insets, including
    /// any software keyboard overlay that did not resize the viewport.
    pub fn standard_window_insets<S: 'static>(cx: &Cx<S>) -> [f32; 4] {
        [0.0, 0.0, cx.safe_area()[2].max(cx.keyboard_inset()), 0.0]
    }

    /// The modal consumes the part of the top inset above its current offset.
    pub fn modal_window_insets<S: 'static>(cx: &Cx<S>) -> [f32; 4] {
        let mut insets = Self::standard_window_insets(cx);
        insets[0] = cx.safe_area()[0];
        insets
    }
}

/// A sheet in its parent's layout. Other controls stay interactive outside it.
/// A hidden sheet waits for [`SheetState::show`] or [`SheetState::expand`].
#[derive(Clone)]
pub struct BottomSheet {
    sheet: Sheet,
}

/// A raised, focus-trapping sheet. Mount at the window root for a full-window
/// scrim. Rune uses a same-window modal, so ancestor clips still apply.
/// An initially hidden sheet requests entry after its first nonempty measurement.
/// The scrim and focus trap appear only on accepted entry and stay through
/// dismissal. Rune restores focus when the dialog unmounts on hiding or removal.
///
/// A partial modal initially focuses the handle or, when omitted, the panel.
/// The panel then serves as a safe Tab stop for native focus recovery.
/// An expanded modal uses Rune's normal focus order, including caller autofocus.
#[derive(Clone)]
pub struct ModalBottomSheet {
    sheet: Sheet,
}

#[derive(Clone)]
struct Sheet {
    label: String,
    handle_label: String,
    max_width: Option<f32>,
    gestures: bool,
    back: bool,
    handle: bool,
    insets: Option<[f32; 4]>,
    shape: Option<Shape>,
    container: Option<Color>,
    content: Option<Color>,
    tonal: f32,
    shadow: f32,
    modal: Option<Modal>,
}

#[derive(Clone)]
struct Modal {
    scrim: Option<Color>,
    outside: bool,
    focus_return: Option<String>,
}

impl Default for Sheet {
    fn default() -> Self {
        Self {
            label: "Bottom sheet".into(),
            handle_label: "Drag handle".into(),
            max_width: Some(BottomSheetDefaults::SHEET_MAX_WIDTH_DP),
            gestures: true,
            back: true,
            handle: true,
            insets: None,
            shape: None,
            container: None,
            content: None,
            tonal: BottomSheetDefaults::ELEVATION_DP,
            shadow: 0.0,
            modal: None,
        }
    }
}

impl BottomSheet {
    pub fn new() -> Self {
        Self {
            sheet: Sheet::default(),
        }
    }

    /// Handle Escape and platform Back while visible with an enabled lower
    /// destination. Otherwise the event passes through. Defaults to `true`.
    pub fn back_handler_enabled(mut self, enabled: bool) -> Self {
        self.sheet.back = enabled;
        self
    }

    /// Rune approximates elevation with a soft box shadow on native outlines.
    pub fn shadow_elevation(mut self, dp: f32) -> Self {
        self.sheet.shadow = nonnegative(dp);
        self
    }
}

impl ModalBottomSheet {
    pub fn new() -> Self {
        Self {
            sheet: Sheet {
                tonal: 0.0,
                modal: Some(Modal {
                    scrim: None,
                    outside: true,
                    focus_return: None,
                }),
                ..Sheet::default()
            },
        }
    }

    /// Override the resolved scrim color, including its resting opacity.
    pub fn scrim_color(mut self, color: Color) -> Self {
        self.sheet.modal.as_mut().unwrap().scrim = Some(color);
        self
    }

    /// Back and Escape collapse an expanded sheet before dismissing it when
    /// partial expansion is enabled. Disabling this still blocks Back and
    /// Escape from reaching the background. Defaults to `true`.
    pub fn dismiss_on_back_press(mut self, enabled: bool) -> Self {
        self.sheet.back = enabled;
        self
    }

    /// An outside click dismisses directly. Disabling it keeps the scrim and
    /// input isolation in place. Defaults to `true`.
    pub fn dismiss_on_click_outside(mut self, enabled: bool) -> Self {
        self.sheet.modal.as_mut().unwrap().outside = enabled;
        self
    }

    /// Explicit keyed trigger for focus return, e.g. a pointer-only opener.
    pub fn focus_return(mut self, key: impl Into<String>) -> Self {
        self.sheet.modal.as_mut().unwrap().focus_return = Some(key.into());
        self
    }
}

macro_rules! sheet_api {
    ($type:ident) => {
        impl Default for $type {
            fn default() -> Self {
                Self::new()
            }
        }

        impl $type {
            /// Accessible name of the sheet.
            pub fn label(mut self, label: impl Into<String>) -> Self {
                self.sheet.label = label.into();
                self
            }

            /// Maximum width in dp. Pass `None` for the full available width.
            pub fn max_width(mut self, dp: impl Into<Option<f32>>) -> Self {
                self.sheet.max_width = dp.into().filter(|w| w.is_finite() && *w > 0.0);
                self
            }

            /// Disables drag input and the handle's additional accessibility
            /// actions. As in Material, the handle's ordinary click still works.
            pub fn gestures_enabled(mut self, enabled: bool) -> Self {
                self.sheet.gestures = enabled;
                self
            }

            /// Omitting the handle removes its target and vertical space.
            pub fn drag_handle(mut self, visible: bool) -> Self {
                self.sheet.handle = visible;
                self
            }

            pub fn drag_handle_label(mut self, label: impl Into<String>) -> Self {
                self.sheet.handle_label = label.into();
                self
            }

            /// Physical `[top, right, bottom, left]` padding in dp. Pass zeros
            /// when the parent already accounts for system bars and the IME.
            pub fn content_window_insets(mut self, insets: [f32; 4]) -> Self {
                self.sheet.insets = Some(insets.map(nonnegative));
                self
            }

            pub fn shape(mut self, shape: Shape) -> Self {
                self.sheet.shape = Some(shape);
                self
            }

            pub fn container_color(mut self, color: Color) -> Self {
                self.sheet.container = Some(color);
                self
            }

            pub fn content_color(mut self, color: Color) -> Self {
                self.sheet.content = Some(color);
                self
            }

            /// Local contribution to the surface's accumulated tonal elevation.
            pub fn tonal_elevation(mut self, dp: f32) -> Self {
                self.sheet.tonal = nonnegative(dp);
                self
            }

            /// Build content in the sheet's surface scope, below its handle.
            pub fn view<S: 'static>(
                self,
                cx: &mut Cx<S>,
                state: &SheetState,
                scope: &BottomSheetScope,
                content: impl FnOnce(&mut Cx<S>) -> El,
            ) -> El {
                self.view_with_drag_handle(
                    cx,
                    state,
                    scope,
                    |cx| BottomSheetDefaults::drag_handle(cx),
                    content,
                )
            }

            /// Supply a decorative handle in place of the default marker. The
            /// sheet provides its button semantics, tooltip and hit target.
            pub fn view_with_drag_handle<S: 'static>(
                self,
                cx: &mut Cx<S>,
                state: &SheetState,
                scope: &BottomSheetScope,
                handle: impl FnOnce(&mut Cx<S>) -> El,
                content: impl FnOnce(&mut Cx<S>) -> El,
            ) -> El {
                self.sheet.view(cx, state, scope, handle, content)
            }
        }
    };
}

sheet_api!(BottomSheet);
sheet_api!(ModalBottomSheet);

fn nonnegative(dp: f32) -> f32 {
    if dp.is_finite() { dp.max(0.0) } else { 0.0 }
}
