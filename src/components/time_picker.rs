// Copyright 2023 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Vibrant time pickers from AndroidX Material3 1.6.0-alpha03, `TimePicker.kt`,
//! `TimePickerDialog.kt`, `TimePickerTokens.kt` (41.1.19) and `TimeInputTokens.kt`
//! (v0_210) at `eb1a68925b0b9759246783c594a7533e600dbc8c`.
//!
//! Keep one [`TimePickerState`] in application state. Pass it and a matching
//! mutable accessor to each view, switching views in place. Call
//! [`TimePickerState::poll`] from the window's poll hook. The app owns the
//! display mode, dialog visibility and commit/cancel policy.
//!
//! Rune has no portable system time-format or touch-exploration query. Supply
//! the format explicitly and disable auto-advance for assisted entry. Digits
//! are ASCII and built-in labels are English. Rejected edits use Rune's model
//! amendment and accessibility announcements; there is no platform rejection
//! sound or haptic. Native element corners are required for field outlines.

use rune::{Color, Cx, Direction, El, LineHeightMode, TextStyle, col, el, row, text};

use crate::color::ColorScheme;
use crate::components::button::{
    ButtonDefaults, ButtonFace, ButtonShapes, ButtonSizing, ButtonStyle, button_direction,
};
use crate::components::toggle_button::{
    ToggleButtonDefaults, ToggleButtonShapes, ToggleButtonStyle,
};
use crate::interaction::RippleError;
use crate::shape::{CornerBasedShape, LayoutDirection, Shape, ShapeRole, Shapes};
use crate::theme::{TextStyleScope, ThemeValues};
use crate::typography::TypographyStyle;

mod dial;
mod dialog;
mod input;
mod scroll;
mod state;

pub use dialog::TimePickerDialogDefaults;
pub use dialog::VibrantTimePickerDialog;
pub use state::TimePickerState;

use TimePickerSelectionMode::{Hour, Minute};

/// The component selected for dial or keyboard entry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TimePickerSelectionMode {
    #[default]
    Hour,
    Minute,
}

impl TimePickerSelectionMode {
    fn label(self) -> &'static str {
        match self {
            Hour => "Hour",
            Minute => "Minute",
        }
    }
}

/// Choose a layout explicitly for a picker embedded in a smaller pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimePickerLayoutType {
    Vertical,
    Horizontal,
}

/// Keep this separately from the selected time, e.g. alongside a dialog's open flag.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TimePickerDisplayMode {
    #[default]
    Picker,
    Input,
    Scroll,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TimePickerShapes {
    pub time_field: Shape,
    pub period_selector: Shape,
}

/// Shared palette for the number fields and the AM/PM controls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimeInputColors {
    pub container: Color,
    pub period_selected_container: Color,
    pub period_container: Color,
    pub period_selected_content: Color,
    pub period_content: Color,
    pub selected_container: Color,
    pub field_container: Color,
    pub selected_content: Color,
    pub field_content: Color,
    pub focused_border: Color,
    pub unfocused_border: Color,
    pub error_container: Color,
    pub error: Color,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimePickerColors {
    pub clock_dial: Color,
    pub clock_dial_selected_content: Color,
    pub clock_dial_content: Color,
    pub selector: Color,
    pub input: TimeInputColors,
}

pub struct TimeInputDefaults;

impl TimeInputDefaults {
    pub fn shapes(shapes: &Shapes) -> TimePickerShapes {
        TimePickerDefaults::shapes(shapes)
    }

    pub fn vibrant_colors(scheme: &ColorScheme) -> TimeInputColors {
        TimeInputColors {
            container: scheme.surface_container,
            period_selected_container: scheme.primary_container,
            period_container: scheme.surface_container_lowest,
            period_selected_content: scheme.on_primary_container,
            period_content: scheme.on_surface_variant,
            selected_container: scheme.surface_container_lowest,
            field_container: scheme.surface_container_lowest,
            selected_content: scheme.primary,
            field_content: scheme.on_surface,
            focused_border: scheme.primary,
            unfocused_border: Color::TRANSPARENT,
            error_container: scheme.error_container,
            error: scheme.error,
        }
    }
}

pub struct TimePickerDefaults;

impl TimePickerDefaults {
    pub const FIELD_WIDTH_DP: f32 = 100.0;
    pub const FIELD_HEIGHT_DP: f32 = 120.0;
    pub const UNCONTAINED_FIELD_HEIGHT_DP: f32 = 136.0;
    pub const SEPARATOR_WIDTH_DP: f32 = 16.0;
    pub const CLOCK_DIAL_SIZE_DP: f32 = 256.0;

    pub fn layout_type<S: 'static>(cx: &Cx<S>) -> TimePickerLayoutType {
        let (width, height) = cx.window_size();
        if height < width {
            TimePickerLayoutType::Horizontal
        } else {
            TimePickerLayoutType::Vertical
        }
    }

    pub fn shapes(shapes: &Shapes) -> TimePickerShapes {
        TimePickerShapes {
            time_field: shapes.get(ShapeRole::Large),
            period_selector: shapes.get(ShapeRole::Full),
        }
    }

    pub fn vibrant_colors(scheme: &ColorScheme) -> TimePickerColors {
        TimePickerColors {
            clock_dial: scheme.surface_container_lowest,
            clock_dial_selected_content: scheme.on_primary,
            clock_dial_content: scheme.on_surface,
            selector: scheme.primary,
            input: TimeInputDefaults::vibrant_colors(scheme),
        }
    }
}

/// Clock face and hour/minute selectors. Defaults to landscape on a wide window.
#[derive(Default)]
pub struct TimePicker {
    shapes: Option<TimePickerShapes>,
    colors: Option<TimePickerColors>,
    layout: Option<TimePickerLayoutType>,
    disable_auto_advance: bool,
}

/// Two numeric editors with inline validation and optional side controls.
#[derive(Default)]
pub struct TimeInput {
    shapes: Option<TimePickerShapes>,
    colors: Option<TimeInputColors>,
    toggle: Option<El>,
    disable_auto_advance: bool,
}

/// A wrapping wheel for each unit. Retains the same time as the other modes.
#[derive(Default)]
pub struct TimeScroll {
    shapes: Option<TimePickerShapes>,
    colors: Option<TimePickerColors>,
    toggle: Option<El>,
}

macro_rules! picker_options {
    ($name:ident, $colors:ty) => {
        impl $name {
            pub fn new() -> Self {
                Self::default()
            }

            pub fn shapes(mut self, shapes: TimePickerShapes) -> Self {
                self.shapes = Some(shapes);
                self
            }

            pub fn colors(mut self, colors: $colors) -> Self {
                self.colors = Some(colors);
                self
            }
        }
    };
}

picker_options!(TimePicker, TimePickerColors);
picker_options!(TimeInput, TimeInputColors);
picker_options!(TimeScroll, TimePickerColors);

impl TimePickerDisplayMode {
    /// Render the current mode with vibrant defaults. Use the individual
    /// builders for a layout override or uncontained side button.
    pub fn view<S: 'static>(
        self,
        cx: &Cx<S>,
        state: &TimePickerState,
        access: Access<S>,
    ) -> Result<El, RippleError> {
        match self {
            Self::Picker => TimePicker::new().view(cx, state, access),
            Self::Input => TimeInput::new().view(cx, state, access),
            Self::Scroll => TimeScroll::new().view(cx, state, access),
        }
    }
}

impl TimePicker {
    pub fn layout_type(mut self, layout: TimePickerLayoutType) -> Self {
        self.layout = Some(layout);
        self
    }

    /// Advance from hours to minutes after pointer selection. Keyboard and
    /// accessibility actions always leave the current unit selected.
    pub fn auto_advance(mut self, enabled: bool) -> Self {
        self.disable_auto_advance = !enabled;
        self
    }
}

impl TimeInput {
    /// Supply a mode button to use the taller, uncontained layout.
    pub fn toggle(mut self, toggle: El) -> Self {
        self.toggle = Some(toggle);
        self
    }

    /// Move focus to minutes after a complete, valid hour.
    pub fn auto_advance(mut self, enabled: bool) -> Self {
        self.disable_auto_advance = !enabled;
        self
    }
}

type Access<S> = fn(&mut S) -> &mut TimePickerState;

/// Resolved once per build. The numbers always run left to right; the period
/// column and actions follow the surrounding direction.
struct Fields<'a, S: 'static> {
    cx: &'a Cx<S>,
    state: &'a TimePickerState,
    access: Access<S>,
    theme: ThemeValues,
    shapes: TimePickerShapes,
    colors: TimeInputColors,
    height: f32,
}

impl<'a, S: 'static> Fields<'a, S> {
    fn new(
        cx: &'a Cx<S>,
        state: &'a TimePickerState,
        access: Access<S>,
        theme: ThemeValues,
        shapes: Option<TimePickerShapes>,
        colors: TimeInputColors,
        uncontained: bool,
    ) -> Self {
        Self {
            cx,
            state,
            access,
            colors,
            shapes: shapes.unwrap_or_else(|| TimePickerDefaults::shapes(&theme.shapes)),
            theme,
            height: if uncontained {
                TimePickerDefaults::UNCONTAINED_FIELD_HEIGHT_DP
            } else {
                TimePickerDefaults::FIELD_HEIGHT_DP
            },
        }
    }

    fn font(&self, style: TypographyStyle) -> TextStyle {
        TextStyleScope::current(self.cx)
            .merge(style.as_override())
            .resolve_scaled_font(style.font, self.cx.system_text_scale(), self.cx.env().scale)
            .unwrap_or(style.font)
    }

    fn numbers(&self, hour: El, minute: El) -> El {
        let colon = el()
            .size(TimePickerDefaults::SEPARATOR_WIDTH_DP, self.height)
            .center()
            .pb(8.0)
            .child(
                text(":")
                    .font(self.font(self.theme.typography.display_large))
                    .line_height_mode(LineHeightMode::Absolute)
                    .color(self.theme.color_scheme.on_surface)
                    .single_line()
                    .shrink_by(0.0),
            )
            .a11y_hidden()
            .inert();
        row()
            .dir(Direction::Ltr)
            .items_start()
            .w_fit()
            .h_fit()
            .child(hour)
            .child(colon)
            .child(minute)
    }

    fn with_side_controls(
        &self,
        numbers: El,
        toggle: Option<El>,
        gap: f32,
    ) -> Result<El, RippleError> {
        let mut display = row().items_start().w_fit().h_fit().child(numbers);
        if let Some(toggle) = toggle {
            let mut side = col().size(48.0, 140.0);
            let y = if self.state.is_24_hour() {
                84.0
            } else {
                side = side.child(self.period_group(col(), [40.0, 40.0])?.absolute(0.0, -4.0));
                92.0
            };
            display = display.gap(4.0).child(
                side.child(
                    el().absolute(0.0, y)
                        .size(48.0, 48.0)
                        .center()
                        .child(toggle),
                ),
            );
        } else if !self.state.is_24_hour() {
            display = display
                .gap(gap)
                .child(self.period_group(col().gap(8.0), [56.0, 56.0])?);
        }
        Ok(display)
    }

    fn period_group(&self, group: El, size: [f32; 2]) -> Result<El, RippleError> {
        Ok(group
            .w_fit()
            .h_fit()
            .role("radiogroup")
            .focus_group()
            .label("Period")
            .child(self.period(false, size)?)
            .child(self.period(true, size)?))
    }

    fn period(&self, pm: bool, [w, h]: [f32; 2]) -> Result<El, RippleError> {
        let checked = pm == self.state.is_pm();
        let name = if pm { "PM" } else { "AM" };
        let mut style = self.font(self.theme.typography.title_medium);
        let colors = self.colors;
        let (bg, fg) = if checked {
            style.weight = 700.0;
            (
                colors.period_selected_container,
                colors.period_selected_content,
            )
        } else {
            (colors.period_container, colors.period_content)
        };
        // Side buttons use the title style directly, as in SideControlItem.
        if w > 40.0 {
            style = self.period_font(name, style, w - 8.0, h);
        }
        let access = self.access;
        // Use the same face as ToggleButton, with the time-specific fixed
        // height and horizontal padding that regular button sizes don't have.
        let square = CornerBasedShape::rounded(12.0).as_shape();
        let shapes = ToggleButtonShapes {
            shape: self.shapes.period_selector.clone(),
            pressed_shape: square.clone(),
            checked_shape: square,
        };
        let target = el()
            .size(w.max(48.0), h.max(48.0))
            .key(self.state.key(name))
            .label(name)
            .on_press(move |s: &mut S| access(s).set_pm(pm));
        let face = ButtonFace {
            enabled: true,
            colors: (bg, fg),
            shapes: shapes.resolve(checked),
            elevation: ToggleButtonDefaults::elevation(ToggleButtonStyle::Filled),
            border: None,
            size: [w, h],
            direction: button_direction(self.cx),
            optical: None,
            checked: Some(checked),
            sizing: ButtonSizing::ExactWidth,
        };
        Ok(face
            .view(
                self.cx,
                Some(&self.state.buttons[usize::from(pm)]),
                target,
                el().size(w, h).px(4.0),
                text(name)
                    .font(style)
                    .line_height_mode(LineHeightMode::Absolute)
                    .color(fg)
                    .nowrap()
                    .a11y_hidden(),
            )?
            .role("radio"))
    }

    // Largest fitting one-sp step, down to a minimum of 6 sp. Re-resolve
    // the line height at the chosen size to keep it aligned to device pixels.
    fn period_font(&self, label: &str, max: TextStyle, width: f32, height: f32) -> TextStyle {
        let options =
            rune::text::RichLayoutOptions::new().line_height_mode(LineHeightMode::Absolute);
        let fits = |font: TextStyle| {
            font.line_px() <= height
                && rune::text::measure_with(label, &[], font, None, options).0 <= width
        };
        let mut token = self.theme.typography.title_medium;
        let mut high = token.font.size as u32;
        if high <= 6 || fits(max) {
            return max;
        }
        token.font.weight = max.weight;
        let sized = |size: u32| {
            let mut style = token;
            style.font.size = size as f32;
            style.font.line_height *= style.font.size / token.font.size;
            self.font(style)
        };
        let mut low = 6;
        while low < high {
            let mid = low + (high - low).div_ceil(2);
            if fits(sized(mid)) {
                low = mid;
            } else {
                high = mid - 1;
            }
        }
        sized(low)
    }

    fn selector(&self, unit: TimePickerSelectionMode, width: f32) -> Result<El, RippleError> {
        let selected = self.state.selection() == unit;
        let colors = self.colors;
        let (bg, fg) = if selected {
            (colors.selected_container, colors.selected_content)
        } else {
            (colors.field_container, colors.field_content)
        };
        let value = self.state.display_value(unit);
        let access = self.access;
        let dial_key = self.state.key("dial");
        let target = el()
            .size(width, self.height)
            .key(self.state.key(unit.label()))
            .checked(selected)
            .label(format!("{}: {value:02}", unit.label()))
            .on_press(move |s: &mut S, tx: &mut rune::Tx| {
                access(s).select_dial(unit, tx);
                tx.focus(&dial_key, true);
            });
        let shape = self.shapes.time_field.clone();
        let face = ButtonFace {
            enabled: true,
            colors: (bg, fg),
            shapes: ButtonShapes {
                shape: shape.clone(),
                pressed_shape: shape,
            },
            elevation: ButtonDefaults::elevation(ButtonStyle::Text),
            border: selected.then_some((2.0, colors.focused_border)),
            size: [width, self.height],
            direction: LayoutDirection::Ltr,
            optical: None,
            checked: None,
            sizing: ButtonSizing::ExactWidth,
        };
        let content = text(format!("{value:02}"))
            .nowrap()
            .font(self.font(self.theme.typography.display_large))
            .line_height_mode(LineHeightMode::Absolute)
            .color(fg)
            .a11y_hidden();
        Ok(face
            .view(
                self.cx,
                Some(&self.state.buttons[2 + unit as usize]),
                target,
                el().size(width, self.height),
                content,
            )?
            .role("radio"))
    }
}
