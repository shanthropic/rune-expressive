// Copyright 2024 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Expressive search from AndroidX Material3 1.6.0-alpha03 `SearchBar.kt`,
//! `SearchBarTokens.kt` and `SearchViewTokens.kt`.
//!
//! Build one [`SearchBar`] per frame. Its [`SearchBar::view`] occupies the
//! anchor in the page. Add the matching expanded view last at the unpadded
//! window root, outside scrolling and clipping ancestors. Only one editor
//! mounts at a time; the anchor reserves its space while the dialog owns it.
//! Retain [`SearchBarState`] and call [`SearchBarState::poll`] in the app poll hook.
//!
//! Rune uses a window-local modal instead of a platform popup or dialog.
//! `Cx::window_layout` omits ancestor paint transforms. Keep the anchor at
//! window zoom. IME visibility follows host support for `InputMode::None`;
//! a host may restart composition when the editor moves between parents.
//! On Windows only a direct tap in the editor requests the touch keyboard.
//! Tapping padding opens search but may require a second tap in the editor.
//! Rune has no global touch-mode flag, so pointer kind comes from activation.
//! The input uses Rune's native scrolling, selection and undo. Multiline
//! height follows the mounted editor, bounded to leave room for suggestions.
//! Arbitrary output transformations with a separate cursor map are unavailable.
//! Single-line queries use the same display replacements as plain text fields.
//! Rune strips line separators on paste. The placeholder follows the model's
//! display, including preedit and concealment. `configure_input` changes only
//! the editor and cannot inform the surrounding decorations.
//! Custom path fills retain rectangular clipping and hit testing in Rune.

mod expanded;
mod state;

pub use expanded::ExpandedDockedSearchBarWithGap;
pub use expanded::ExpandedFullScreenContainedSearchBar;
pub use state::SearchBarState;
pub use state::SearchBarValue;
pub use state::remember_contained_search_bar_state;
pub use state::remember_search_bar_with_gap_state;

use std::rc::Rc;

use rune::{
    Align, Anim, AutoComplete, Color, Cx, El, EnterKeyHint, HasPopup, InputMode, Key,
    LineHeightMode, TextStyle, Transition, Tx, col, el, row, text,
};

use super::button::button_direction;
use super::text_field::{TextFieldDefaults, TextFieldLineLimits, TextFieldModel, plain_input};
use crate::color::material_copy_alpha;
use crate::interaction::{ResolvedRippleFocus, RippleParameters};
use crate::layout::MinimumInteractiveComponentSize;
use crate::{
    ColorScheme, LayoutDirection, Shape, ShapeRole, TextStyleOverride, TextStyleScope, ThemeValues,
    TypographyRole,
};

/// Search dimensions in logical points. The default surfaces have zero tonal
/// and shadow elevation.
pub struct SearchBarDefaults;

impl SearchBarDefaults {
    pub const INPUT_FIELD_HEIGHT_DP: f32 = 56.0;
    pub const MIN_WIDTH_DP: f32 = 360.0;
    pub const MAX_WIDTH_DP: f32 = 720.0;
    /// SearchViewTokens.ContainedDockedBarResultsGap (Space25).
    pub const DOCKED_DROPDOWN_GAP_DP: f32 = 2.0;
    pub const DOCKED_DROPDOWN_RADIUS_DP: f32 = 12.0;
    pub const DOCKED_SCRIM_OPACITY: f32 = 0.32;
    pub const DOCKED_MAX_HEIGHT_FRACTION: f32 = 0.5;
    pub const FULL_SCREEN_HORIZONTAL_PADDING_DP: f32 = 8.0;
    pub const FULL_SCREEN_TOP_PADDING_DP: f32 = 4.0;
    pub const FULL_SCREEN_RESULTS_GAP_DP: f32 = 8.0;
    pub const ICON_SIZE_DP: f32 = TextFieldDefaults::ICON_SIZE_DP;
    pub const HORIZONTAL_PADDING_DP: f32 = 16.0;

    /// The input keeps its own container over the lighter or darker full-screen surface.
    pub fn colors(scheme: &ColorScheme) -> SearchBarColors {
        SearchBarColors {
            container: scheme.surface_container_high,
            full_screen_container: scheme.surface_container_low,
            scrim: material_copy_alpha(scheme.scrim, Self::DOCKED_SCRIM_OPACITY),
            text: scheme.on_surface,
            placeholder: scheme.on_surface_variant,
            leading_icon: scheme.on_surface,
            trailing_icon: scheme.on_surface_variant,
            affix: scheme.on_surface_variant,
            cursor: scheme.primary,
            disabled: material_copy_alpha(scheme.on_surface, 0.38),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SearchBarColors {
    pub container: Color,
    pub full_screen_container: Color,
    pub scrim: Color,
    pub text: Color,
    pub placeholder: Color,
    pub leading_icon: Color,
    pub trailing_icon: Color,
    pub affix: Color,
    pub cursor: Color,
    pub disabled: Color,
}

type Binding<S> = fn(&mut S) -> &mut SearchBarState;
type Slot<'a, S> = Box<dyn Fn(&mut Cx<S>, Color) -> El + 'a>;
type Submit<S> = Rc<dyn Fn(&mut S, String, &mut Tx)>;
type Change<S> = Rc<dyn Fn(&mut S, &mut Tx)>;

/// Configuration shared by the collapsed anchor and expanded editor. Slot
/// closures receive the current theme color and can return interactive content.
pub struct SearchBar<'a, S> {
    state: &'a SearchBarState,
    bind: Binding<S>,
    submit: Submit<S>,
    change: Option<Change<S>>,
    label: String,
    suggestions: String,
    dismiss: String,
    placeholder: String,
    leading: Option<Slot<'a, S>>,
    trailing: Option<Slot<'a, S>>,
    prefix: Option<Slot<'a, S>>,
    suffix: Option<Slot<'a, S>>,
    enabled: bool,
    read_only: bool,
    style: TextStyleOverride,
    shape: Option<Shape>,
    colors: Option<SearchBarColors>,
    tonal: f32,
    shadow: f32,
    mode: InputMode,
    limits: TextFieldLineLimits,
    configure: Option<Box<dyn Fn(El) -> El + 'a>>,
    width: Option<f32>,
}

impl<'a, S: 'static> SearchBar<'a, S> {
    /// `bind` must select the same state as `state`. Submission receives the
    /// current query and leaves dismissal and result selection to the caller.
    pub fn new(
        state: &'a SearchBarState,
        bind: Binding<S>,
        on_search: impl Fn(&mut S, String, &mut Tx) + 'static,
    ) -> Self {
        Self {
            state,
            bind,
            submit: Rc::new(on_search),
            change: None,
            label: "Search".into(),
            suggestions: "Suggestions available".into(),
            dismiss: "Dismiss search".into(),
            placeholder: String::new(),
            leading: None,
            trailing: None,
            prefix: None,
            suffix: None,
            enabled: true,
            read_only: false,
            style: TextStyleOverride::default(),
            shape: None,
            colors: None,
            tonal: 0.0,
            shadow: 0.0,
            mode: InputMode::Search,
            limits: TextFieldLineLimits::SingleLine,
            configure: None,
            width: None,
        }
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    pub fn suggestions_description(mut self, description: impl Into<String>) -> Self {
        self.suggestions = description.into();
        self
    }

    pub fn dismiss_label(mut self, label: impl Into<String>) -> Self {
        self.dismiss = label.into();
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    pub fn leading_icon(mut self, build: impl Fn(&mut Cx<S>, Color) -> El + 'a) -> Self {
        self.leading = Some(Box::new(build));
        self
    }

    pub fn trailing_icon(mut self, build: impl Fn(&mut Cx<S>, Color) -> El + 'a) -> Self {
        self.trailing = Some(Box::new(build));
        self
    }

    pub fn prefix(mut self, build: impl Fn(&mut Cx<S>, Color) -> El + 'a) -> Self {
        self.prefix = Some(Box::new(build));
        self
    }

    pub fn suffix(mut self, build: impl Fn(&mut Cx<S>, Color) -> El + 'a) -> Self {
        self.suffix = Some(Box::new(build));
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    pub fn text_style(mut self, style: TextStyleOverride) -> Self {
        self.style = style;
        self
    }

    pub fn shape(mut self, shape: Shape) -> Self {
        self.shape = Some(shape);
        self
    }

    pub fn colors(mut self, colors: SearchBarColors) -> Self {
        self.colors = Some(colors);
        self
    }

    /// Accumulate tonal elevation for the input and result surfaces.
    pub fn tonal_elevation(mut self, dp: f32) -> Self {
        self.tonal = dp;
        self
    }

    /// Optional Rune shadow approximation on native rounded surfaces.
    pub fn shadow_elevation(mut self, dp: f32) -> Self {
        if dp >= 0.0 && (dp * 2.0).is_finite() {
            self.shadow = dp;
        }
        self
    }

    /// Override keyboard layout. The action remains Search.
    pub fn input_mode(mut self, mode: InputMode) -> Self {
        self.mode = mode;
        self
    }

    /// Defaults to one horizontally scrolling line. A multiline query wraps
    /// and scrolls vertically at its maximum; plain Return still submits.
    pub fn line_limits(mut self, limits: TextFieldLineLimits) -> Self {
        self.limits = limits;
        self
    }

    /// Configure Rune editing options such as `max_len`, autocorrection or
    /// paste filtering, before binding the shared editor and its actions.
    pub fn configure_input(mut self, configure: impl Fn(El) -> El + 'a) -> Self {
        self.configure = Some(Box::new(configure));
        self
    }

    /// Request a specific width. By default the bar fills up to 720 dp and
    /// yields to parent constraints narrower than the preferred 360 dp minimum.
    pub fn width(mut self, width_dp: f32) -> Self {
        if width_dp.is_finite() {
            self.width = Some(width_dp.clamp(
                SearchBarDefaults::MIN_WIDTH_DP,
                SearchBarDefaults::MAX_WIDTH_DP,
            ));
        }
        self
    }

    /// Runs after user edits. Use `TextEdit::amend_text` here for input filtering.
    pub fn on_query_change(mut self, change: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.change = Some(Rc::new(change));
        self
    }

    fn palette(&self, cx: &Cx<S>) -> SearchBarColors {
        self.colors
            .unwrap_or_else(|| SearchBarDefaults::colors(&ThemeValues::current(cx).color_scheme))
    }

    fn input_shape(&self, cx: &Cx<S>) -> Shape {
        self.shape
            .clone()
            .unwrap_or_else(|| ThemeValues::current(cx).shape(ShapeRole::Full))
    }

    fn font(&self, cx: &Cx<S>) -> TextStyle {
        let body = ThemeValues::current(cx)
            .text_style(TypographyRole::BodyLarge)
            .font;
        TextStyleScope::current(cx)
            .merge(self.style)
            .resolve_scaled_font(body, cx.system_text_scale(), cx.env().scale)
            .unwrap_or(body)
    }

    /// The in-flow anchor. Keep it in the tree throughout expansion and dismissal.
    pub fn view(&self, cx: &mut Cx<S>) -> El {
        self.state.sync(cx);
        let line = self.font(cx).line_px();
        let text_height = match self.limits {
            TextFieldLineLimits::SingleLine => line,
            TextFieldLineLimits::MultiLine { min, max } => {
                let min = min.max(1);
                let max = max.unwrap_or(usize::MAX).max(min);
                let measured = cx
                    .layout_size(self.state.input_key())
                    .map_or(line, |size| size[1]);
                measured.clamp(line * min as f32, line * max as f32)
            }
        };
        let mut height = SearchBarDefaults::INPUT_FIELD_HEIGHT_DP
            .max(text_height + 2.0 * TextFieldDefaults::PADDING_DP);
        if self.leading.is_some() || self.trailing.is_some() {
            height = height.max(MinimumInteractiveComponentSize::current(cx).dp());
        }
        let mut target = el().h(height).shrink_by(0.0).frame_motion(Anim::INSTANT);
        target = if let Some(width) = self.width {
            target.w(width).max_w_frac(1.0)
        } else {
            target.w_full().max_w(SearchBarDefaults::MAX_WIDTH_DP)
        };
        let mut anchor = el()
            .key(&self.state.anchor)
            .w_full()
            .h_full()
            .frame_motion(Anim::INSTANT);
        if self.state.is_mounted() {
            anchor = anchor.inert().a11y_hidden();
        } else {
            let width = cx
                .layout_size(&self.state.anchor)
                .map_or(SearchBarDefaults::MIN_WIDTH_DP, |size| size[0]);
            let shape = self.input_shape(cx);
            let mut input = self.input(cx, [width, height], shape, false);
            if self.state.touch.get() {
                let bind = self.bind;
                input = input.on_mount(move |s: &mut S, tx| bind(s).collapsed_mounted(tx));
            }
            anchor = anchor.child(input);
        }
        target = target.child(anchor);
        if self.state.needs_start() {
            target = target.child(crate::motion::poll_after_build());
        }
        target
    }

    fn input(&self, cx: &mut Cx<S>, size: [f32; 2], shape: Shape, expanded: bool) -> El {
        let mut palette = self.palette(cx);
        self.state.input_surface.provide(
            cx,
            palette.container,
            None,
            self.tonal,
            |cx, background| {
                palette.container = background;
                self.decorate(cx, size, shape, expanded, palette)
            },
        )
    }

    fn decorate(
        &self,
        cx: &mut Cx<S>,
        size: [f32; 2],
        shape: Shape,
        expanded: bool,
        palette: SearchBarColors,
    ) -> El {
        let color = |value| {
            if self.enabled {
                value
            } else {
                palette.disabled
            }
        };
        let bind = self.bind;
        let icon_size = MinimumInteractiveComponentSize::current(cx)
            .dp()
            .max(SearchBarDefaults::ICON_SIZE_DP);
        let icon_padding = (SearchBarDefaults::HORIZONTAL_PADDING_DP
            - (icon_size - SearchBarDefaults::ICON_SIZE_DP) * 0.5)
            .max(0.0);
        let mut body = row()
            .w_full()
            .h_full()
            .center_y()
            .frame_motion(Anim::INSTANT)
            .pl(if self.leading.is_some() {
                icon_padding
            } else {
                SearchBarDefaults::HORIZONTAL_PADDING_DP
            })
            .pr(if self.trailing.is_some() {
                icon_padding
            } else {
                SearchBarDefaults::HORIZONTAL_PADDING_DP
            });
        let icon = |slot| {
            row()
                .size(icon_size, icon_size)
                .shrink_by(0.0)
                .center()
                .child(slot)
        };
        if let Some(leading) = &self.leading {
            body = body.child(icon(leading(cx, color(palette.leading_icon))));
        }
        let affix = if self.enabled {
            palette.affix
        } else {
            material_copy_alpha(palette.affix, 0.38)
        };
        if let Some(prefix) = &self.prefix {
            body = body.child(
                row()
                    .w_fit()
                    .pr(TextFieldDefaults::AFFIX_GAP_DP)
                    .child(prefix(cx, affix)),
            );
        }
        let scheme = ThemeValues::current(cx).color_scheme;
        let focus = RippleParameters::default()
            .resolve_in(cx, palette.text, &scheme)
            .and_then(|policy| policy.focus);
        let mut editor = self.editor(cx, palette, expanded);
        if matches!(focus, Some(ResolvedRippleFocus::InsetRing { .. })) {
            editor = editor.no_focus_ring();
        }
        let mut hint_height = size[1];
        if let TextFieldLineLimits::MultiLine { min, max } = self.limits {
            let line = self.font(cx).line_px();
            let min = min.max(1);
            let max = max.unwrap_or(usize::MAX).max(min);
            // The scroll viewport's minimum must yield too, even for a large
            // requested line count. Reduce padding before clipping a line.
            let limit = (size[1] - 2.0 * TextFieldDefaults::PADDING_DP)
                .max(line)
                .min(size[1]);
            hint_height = (max as f32 * line).min(limit);
            editor = rune::auto_grow(editor, min, max)
                .min_h((min as f32 * line).min(limit))
                .max_h(hint_height);
        }
        let mut value = col()
            .min_w(0.0)
            .grow(1.0)
            .h_full()
            .center_y()
            .clip_x()
            .on_focus_within_change(move |s: &mut S, focused, tx| {
                if !focused {
                    bind(s).pending_down.set(false);
                }
                tx.live_only();
            })
            .child(editor);
        let model = &self.state.input;
        if !self.placeholder.is_empty() && !model.native_placeholder() && model.empty() {
            // Keep the keyed editor mounted even when its entire buffer is hidden.
            let hint = text(&self.placeholder)
                .font(self.font(cx))
                .line_height_mode(LineHeightMode::Absolute)
                .color(color(palette.placeholder))
                .selectable(false)
                .transition(Transition::none())
                .w_full();
            let hint = match self.limits {
                TextFieldLineLimits::SingleLine => hint.h_full().align_y(Align::Center).truncate(),
                TextFieldLineLimits::MultiLine { .. } => hint.wrap_anywhere(),
            };
            value = value.child(
                col()
                    .absolute(0.0, 0.0)
                    .w_full()
                    .h(hint_height)
                    .clip_y()
                    .inert()
                    .a11y_hidden()
                    .child(hint),
            );
        }
        body = body.child(value);
        if let Some(suffix) = &self.suffix {
            body = body.child(
                row()
                    .w_fit()
                    .pl(TextFieldDefaults::AFFIX_GAP_DP)
                    .child(suffix(cx, affix)),
            );
        }
        if let Some(trailing) = &self.trailing {
            body = body.child(icon(trailing(cx, color(palette.trailing_icon))));
        }
        if self.enabled {
            // A tap on unused padding or a decorative icon also focuses the editor.
            body = body.on_background_press(move |s: &mut S, tx: &mut Tx| {
                let state = bind(s);
                state.touch.set(tx.touch_tap());
                state.animate_to_expanded();
                tx.focus(state.input_key(), tx.by_keys());
                tx.request_poll();
            });
        } else {
            body = body.disabled(true);
        }
        let mut field = surface(
            body,
            shape.clone(),
            size,
            palette.container,
            button_direction(cx),
            self.shadow,
        );
        // Rune's focus-visible ring follows the editor key independently of
        // focusable sibling actions. It draws the inset strokes without a tween.
        if let Some(ResolvedRippleFocus::InsetRing {
            geometry,
            outer_stroke_color,
            inner_stroke_color,
        }) = focus
        {
            for (width, inset, color) in [
                (
                    geometry.inner_stroke_width_dp,
                    geometry.inner_stroke_inset_dp,
                    inner_stroke_color,
                ),
                (
                    geometry.outer_stroke_width_dp,
                    geometry.outer_stroke_inset_dp,
                    outer_stroke_color,
                ),
            ] {
                let ring = el()
                    .absolute(0.0, 0.0)
                    .w_full()
                    .h_full()
                    .inert()
                    .a11y_hidden()
                    .corners(shape.rune_element_corners(size).unwrap_or_default())
                    .focus_ring_for(self.state.input_key(), width, -width - inset, color);
                field = field.child(ring);
            }
        }
        field
    }

    fn editor(&self, cx: &Cx<S>, colors: SearchBarColors, expanded: bool) -> El {
        let bind = self.bind;
        let submit = self.submit.clone();
        let change = self.change.clone();
        let active = expanded && self.state.target_value() == SearchBarValue::Expanded;
        let mut input = plain_input(
            &self.state.input,
            self.font(cx),
            self.limits == TextFieldLineLimits::SingleLine,
            self.enabled && !self.read_only,
        );
        if let Some(configure) = &self.configure {
            input = configure(input);
        }
        input = match self.limits {
            TextFieldLineLimits::SingleLine => input.single_line().h_full().align_y(Align::Center),
            TextFieldLineLimits::MultiLine { .. } => input.wrap_anywhere().indent_with_tab(false),
        };
        input = input
            .key(self.state.input_key())
            .label(&self.label)
            .line_height_mode(LineHeightMode::Absolute)
            .w_full()
            .min_w(0.0)
            .transition(Transition::none())
            .frame_motion(Anim::INSTANT)
            .color(if self.enabled {
                self.style.color.unwrap_or(colors.text)
            } else {
                colors.disabled
            })
            .placeholder(
                &self.placeholder,
                if self.enabled {
                    colors.placeholder
                } else {
                    colors.disabled
                },
            )
            .caret_color(colors.cursor)
            // Win32 consumes Rune's field_tap from the original touch. Changing
            // the mode only after expansion misses that tap; Tab alone won't
            // summon the Windows input pane.
            .input_mode(if active || (!expanded && cfg!(target_os = "windows")) {
                self.mode
            } else {
                InputMode::None
            })
            .enter_key_hint(EnterKeyHint::Search)
            .read_only(self.read_only)
            .disabled(!self.enabled)
            .auto_complete(AutoComplete::List)
            .expanded(active)
            .on_edit(move |s: &mut S| &mut bind(s).input);
        if !self.enabled {
            self.state.pending_down.set(false);
            return input;
        }
        if expanded {
            input = input
                .autofocus()
                .controls(&self.state.results)
                .description(&self.suggestions);
        } else {
            input = input.has_popup(HasPopup::Dialog).a11y_action(
                "expand",
                &self.label,
                move |s: &mut S, tx| {
                    bind(s).animate_to_expanded();
                    tx.request_poll();
                },
            );
        }
        let length = if expanded {
            0
        } else {
            self.state.query().encode_utf16().count()
        };
        input
            .on_input_press(move |s: &mut S, press, tx| {
                let state = bind(s);
                state.touch.set(press.touch());
                if !expanded {
                    state.animate_to_expanded();
                    tx.request_poll();
                }
                false
            })
            .on_input_change(move |s: &mut S, tx| {
                bind(s).pending_down.set(false);
                if let Some(change) = &change {
                    change(s, tx);
                }
                let state = bind(s);
                if !expanded && state.query().encode_utf16().count() > length {
                    state.touch.set(false);
                    state.animate_to_expanded();
                    tx.request_poll();
                }
            })
            .on_input_key(move |s: &mut S, event, tx| {
                let state = bind(s);
                state.pending_down.set(false);
                if event.key != Key::Down || state.input.is_composing() {
                    return false;
                }
                state.touch.set(false);
                if expanded {
                    if state.results_visible {
                        tx.focus_next_in(&state.results, true);
                    } else if state.target_value() == SearchBarValue::Expanded {
                        state.pending_down.set(true);
                    }
                } else {
                    state.animate_to_expanded();
                    tx.request_poll();
                }
                true
            })
            .on_submit(move |s: &mut S, tx| {
                let state = bind(s);
                state.pending_down.set(false);
                let query = state.query().to_owned();
                submit(s, query, tx);
            })
    }
}

fn surface(
    body: El,
    shape: Shape,
    size: [f32; 2],
    color: Color,
    direction: LayoutDirection,
    shadow: f32,
) -> El {
    let panel = el()
        .w_full()
        .h_full()
        .motion(rune::Spring::NONE)
        .frame_motion(Anim::INSTANT)
        .transition(Transition::none());
    if let Ok(corners) = shape.rune_element_corners(size) {
        let mut panel = panel.corners(corners).fill(color);
        if shadow > 0.0 {
            panel = panel.shadow(
                shadow,
                shadow * 2.0,
                material_copy_alpha(Color::BLACK, 0.24),
            );
        }
        panel.child(el().w_full().h_full().clip_corners(corners).child(body))
    } else {
        panel
            .shape_with(move |[w, h], _| {
                shape
                    .try_to_rune([0.0, 0.0, w, h], direction, color)
                    .unwrap_or_default()
            })
            .child(el().w_full().h_full().clip_rounded(0.0).child(body))
    }
}
