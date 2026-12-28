// Copyright 2023 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

use std::rc::Rc;

use rune::{BackGestureEvent, Color, Cx, El, Icon, Spring, Transition, col, el, icon, row};

use super::{TimePickerDisplayMode, TimePickerState};
use crate::color::material_copy_alpha;
use crate::components::icon_button::IconButton;
use crate::elevation::Elevation;
use crate::interaction::RippleError;
use crate::shape::{Shape, ShapeRole};
use crate::theme::ThemeValues;

pub struct TimePickerDialogDefaults;

impl TimePickerDialogDefaults {
    /// For switchable dial/input dialogs use input alone at or below this height.
    pub const MIN_HEIGHT_FOR_TIME_PICKER_DP: f32 = 300.0;

    pub fn vibrant_shape<S: 'static>(cx: &Cx<S>) -> Shape {
        ThemeValues::current(cx).shape(ShapeRole::ExtraLarge)
    }

    pub fn vibrant_container_color<S: 'static>(cx: &Cx<S>) -> Color {
        ThemeValues::current(cx).color_scheme.surface_container
    }

    /// Switch between the dial and keyboard. The callback receives the destination mode.
    pub fn display_mode_toggle<S: 'static>(
        cx: &Cx<S>,
        mode: TimePickerDisplayMode,
        change: impl Fn(&mut S, TimePickerDisplayMode) + 'static,
    ) -> Result<El, RippleError> {
        let next = if mode == TimePickerDisplayMode::Picker {
            TimePickerDisplayMode::Input
        } else {
            TimePickerDisplayMode::Picker
        };
        toggle(cx, next, change)
    }

    /// Switch between the scroll fields and keyboard. Also suitable for the
    /// side column of an uncontained picker.
    pub fn scroll_display_mode_toggle<S: 'static>(
        cx: &Cx<S>,
        mode: TimePickerDisplayMode,
        change: impl Fn(&mut S, TimePickerDisplayMode) + 'static,
    ) -> Result<El, RippleError> {
        let next = if mode == TimePickerDisplayMode::Scroll {
            TimePickerDisplayMode::Input
        } else {
            TimePickerDisplayMode::Scroll
        };
        toggle(cx, next, change)
    }
}

fn toggle<S: 'static>(
    cx: &Cx<S>,
    next: TimePickerDisplayMode,
    change: impl Fn(&mut S, TimePickerDisplayMode) + 'static,
) -> Result<El, RippleError> {
    static CLOCK: Icon = Icon {
        name: "time-dial",
        view: 24.0,
        body: r#"<g stroke="currentColor" stroke-width="2" fill="none"><circle cx="12" cy="12" r="9"/><path d="M12 6v6l4 3"/></g>"#,
    };
    static KEYBOARD: Icon = Icon {
        name: "time-keys",
        view: 24.0,
        body: r#"<g stroke="currentColor" stroke-width="2" fill="none"><rect x="2" y="5" width="20" height="14" rx="2"/><path d="M5 9h2m2 0h2m2 0h2m2 0h2M5 12h2m2 0h2m2 0h2m2 0h2M8 15.5h8"/></g>"#,
    };
    static WHEEL: Icon = Icon {
        name: "time-wheel",
        view: 24.0,
        body: r#"<path stroke="currentColor" stroke-width="2" fill="none" d="M7 8l5-5 5 5M7 16l5 5 5-5M5 12h14"/>"#,
    };
    let (name, glyph) = match next {
        TimePickerDisplayMode::Input => ("Switch to keyboard input", &KEYBOARD),
        TimePickerDisplayMode::Picker => ("Switch to clock dial", &CLOCK),
        TimePickerDisplayMode::Scroll => ("Switch to scrolling", &WHEEL),
    };
    let tint = ThemeValues::current(cx).color_scheme.on_surface_variant;
    Ok(IconButton::standard(name)
        .view(
            cx,
            |_, size| icon(glyph, size).color(tint),
            move |s| change(s, next),
        )?
        .help(name)
        .help_above())
}

/// Title-free modal. Mount as a final child at the window root. Caller-owned
/// button slots keep confirmation, validation and dismissal independent.
/// The panel is a Rune modal with a scrim, not a separate native window.
pub struct VibrantTimePickerDialog {
    confirm: El,
    dismiss: Option<El>,
    toggle: Option<El>,
    shape: Option<Shape>,
    container: Option<Color>,
    label: String,
    focus_return: Option<String>,
    dismiss_outside: bool,
    dismiss_back: bool,
}

impl VibrantTimePickerDialog {
    pub fn new(confirm_button: El) -> Self {
        Self {
            confirm: confirm_button,
            dismiss: None,
            toggle: None,
            shape: None,
            container: None,
            label: "Select time".to_owned(),
            focus_return: None,
            dismiss_outside: true,
            dismiss_back: true,
        }
    }

    pub fn dismiss_button(mut self, button: El) -> Self {
        self.dismiss = Some(button);
        self
    }

    pub fn mode_toggle_button(mut self, button: El) -> Self {
        self.toggle = Some(button);
        self
    }

    pub fn shape(mut self, shape: Shape) -> Self {
        self.shape = Some(shape);
        self
    }

    pub fn container_color(mut self, color: Color) -> Self {
        self.container = Some(color);
        self
    }

    pub fn label(mut self, name: impl Into<String>) -> Self {
        self.label = name.into();
        self
    }

    pub fn focus_return(mut self, key: impl Into<String>) -> Self {
        self.focus_return = Some(key.into());
        self
    }

    pub fn dismiss_on_click_outside(mut self, enabled: bool) -> Self {
        self.dismiss_outside = enabled;
        self
    }

    pub fn dismiss_on_back_press(mut self, enabled: bool) -> Self {
        self.dismiss_back = enabled;
        self
    }

    /// `on_dismiss_request` handles outside, Escape and Back. Buttons invoke
    /// their own actions. Use the same retained state inside `content`.
    pub fn view<S: 'static>(
        self,
        cx: &mut Cx<S>,
        state: &TimePickerState,
        on_dismiss_request: impl Fn(&mut S) + 'static,
        content: impl FnOnce(&mut Cx<S>) -> Result<El, RippleError>,
    ) -> Result<El, RippleError> {
        let theme = ThemeValues::current(cx);
        let color = self
            .container
            .unwrap_or(theme.color_scheme.surface_container);
        let shape = self
            .shape
            .unwrap_or_else(|| theme.shape(ShapeRole::ExtraLarge));
        let (width, height) = cx.window_size();
        let key = state.key("dialog");
        let (body, background) =
            state
                .surface
                .provide(cx, color, None, Elevation::Level3.dp(), |cx, bg| {
                    (content(cx), bg)
                });
        let body = body?;
        let landscape = state.dial.get().is_some_and(|dial| dial.horizontal);
        let padding = if landscape { 24.0 } else { 12.0 };
        // First build uses the smallest content frame. Percentage corners are
        // re-resolved against the measured panel on subsequent builds.
        let size = cx
            .layout_size(&key)
            .filter(|[w, h]| *w > 0.0 && *h > 0.0)
            .unwrap_or([240.0, 204.0]);
        let corners = shape
            .rune_element_corners(size)
            .map_err(RippleError::Shape)?;
        let mut actions = row()
            .items_center()
            .gap(8.0)
            .w_full()
            .h_fit()
            .shrink_by(0.0);
        if let Some(toggle) = self.toggle {
            actions = actions.child(toggle);
        }
        actions = actions.child(el().grow(1.0));
        if let Some(dismiss) = self.dismiss {
            actions = actions.child(dismiss);
        }
        actions = actions.child(self.confirm);
        let request = Rc::new(on_dismiss_request);
        let back = request.clone();
        let dismiss_back = self.dismiss_back;
        // In landscape, center the body and actions together in the bounded
        // height. Let only the scroll viewport shrink after the row measures.
        let frame = if landscape {
            col().h(height).justify_center()
        } else {
            col().h_fit()
        };
        let mut panel = frame
            .key(key)
            .role("dialog")
            .label(self.label)
            .no_window_drag()
            .w_fit()
            .max_w(width)
            .max_h(height)
            .px(padding)
            .py(12.0)
            .gap(padding)
            .corners(corners)
            .fill(background)
            .clip_corners(corners)
            .motion(Spring::NONE)
            .modal(self.dismiss_outside, move |s: &mut S| request(s))
            .on_back_gesture(move |s: &mut S, event, _| {
                if dismiss_back && matches!(event, BackGestureEvent::Committed) {
                    back(s);
                }
                true
            })
            .child(
                col()
                    .w_fit()
                    .h_fit()
                    .max_w((width - 2.0 * padding).max(1.0))
                    .min_h(0.0)
                    .shrink()
                    .scroll_xy()
                    .child(body),
            )
            .child(actions);
        if !self.dismiss_back {
            panel = panel.on_escape::<S>(|_, _| {});
        }
        if let Some(trigger) = self.focus_return {
            panel = panel.focus_return(trigger);
        }
        Ok(el()
            .absolute(0.0, 0.0)
            .size(width, height)
            .center()
            .raise()
            .motion(Spring::NONE)
            .transition(Transition::none())
            .fill(material_copy_alpha(theme.color_scheme.scrim, 0.32))
            .child(panel))
    }
}
