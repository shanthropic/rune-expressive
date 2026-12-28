// Copyright 2022 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Rune editor bindings and the inside-label branch of `internal/TextFieldImpl.kt`.

use rune::{
    Align, Color, Cx, El, GridTrack, LineHeightMode, LiveRegion, SecretInput, Spring, TextEdit,
    TextStyle, Transition, col, el, row, text,
};

use super::motion::Frame;
use super::{
    Icon, Options, OutlinedTextFieldDefaults as Outlined, Slot, TextFieldDefaults as Defaults,
    TextFieldError as Error, TextFieldLineLimits as Lines, TextFieldSlot,
};
use crate::color::material_copy_alpha;
use crate::interaction::TextSelectionColors;
use crate::layout::MinimumInteractiveComponentSize;
use crate::motion::{MaterialEasing, poll_after_build};
use crate::theme::{MaterialExpressiveTheme, TextStyleScope, ThemeValues};
use crate::typography::{TextLayoutError, TextStyleOverride};

// Kept in this private module so only Rune's two real editor models can be bound.
pub trait Model: 'static {
    const SECURE: bool;
    fn focused(&self) -> bool;
    fn empty(&self) -> bool;
    fn native_placeholder(&self) -> bool;
    // Keep the accessor even when disabled: Rune needs it to clear focus and composition.
    fn editor<S: 'static>(
        &self,
        font: TextStyle,
        single: bool,
        editable: bool,
        access: impl Fn(&mut S) -> Option<&mut Self> + 'static,
    ) -> El;
}

impl Model for TextEdit {
    const SECURE: bool = false;

    fn focused(&self) -> bool {
        self.focused
    }

    fn empty(&self) -> bool {
        self.display_map().display_len() == 0
    }

    fn native_placeholder(&self) -> bool {
        // Rune only draws its own placeholder for an empty buffer without preedit.
        self.text.is_empty() && self.preedit().is_none()
    }

    fn editor<S: 'static>(
        &self,
        font: TextStyle,
        single: bool,
        editable: bool,
        access: impl Fn(&mut S) -> Option<&mut Self> + 'static,
    ) -> El {
        plain_input(self, font, single, editable).on_edit_opt(access)
    }
}

// Apply display replacements before caller configuration and editor binding.
pub fn plain_input(model: &TextEdit, font: TextStyle, single: bool, editable: bool) -> El {
    let editor = rune::text_input(model, font);
    if !single || model.is_secure() || (editable && model.has_replacements()) {
        // Rune restores view overrides at their pre-edit offsets. Overriding a live
        // model's own replacements would undo their rebasing when text changes.
        return editor;
    }
    // Rune discards a whole replacement on any overlap with concealment. Its
    // uncovered bytes still need single-line handling, even inside that range.
    let concealed = model.concealed();
    let visible = |range: &std::ops::Range<usize>| {
        let index = concealed.partition_point(|hidden| hidden.end <= range.start);
        concealed
            .get(index)
            .is_none_or(|hidden| range.end <= hidden.start)
    };
    let existing = model.replacements();
    let active = existing.iter().filter(|(range, _)| visible(range));
    let mut breaks = model
        .text
        .match_indices(HARD_BREAKS)
        .filter_map(|(start, s)| {
            let bytes = start..start + s.len();
            let index = existing.partition_point(|(range, _)| range.end <= start);
            if !visible(&bytes)
                || existing
                    .get(index)
                    .is_some_and(|(range, _)| range.contains(&start) && visible(range))
            {
                return None;
            }
            Some((bytes, if s == "\r" { "\u{feff}" } else { " " }.to_owned()))
        })
        .peekable();
    if breaks.peek().is_none() && !active.clone().any(|(_, s)| s.contains(HARD_BREAKS)) {
        return editor;
    }
    // Ranges are authored UTF-8 bytes. Rune handles concealment and IME offsets.
    let replacements = active.map(|(range, s)| (range.clone(), one_line(s.clone())));
    editor.replace_ranges(replacements.chain(breaks))
}

const HARD_BREAKS: [char; 7] = [
    '\n', '\r', '\u{b}', '\u{c}', '\u{85}', '\u{2028}', '\u{2029}',
];

fn one_line(value: String) -> String {
    if !value.contains(HARD_BREAKS) {
        return value;
    }
    value
        .chars()
        .map(|c| match c {
            '\r' => '\u{feff}',
            c if HARD_BREAKS.contains(&c) => ' ',
            c => c,
        })
        .collect()
}

impl Model for SecretInput {
    const SECURE: bool = true;

    fn focused(&self) -> bool {
        self.is_focused()
    }
    fn empty(&self) -> bool {
        self.is_empty()
    }

    fn native_placeholder(&self) -> bool {
        true
    }

    fn editor<S: 'static>(
        &self,
        font: TextStyle,
        _single: bool,
        _editable: bool,
        access: impl Fn(&mut S) -> Option<&mut Self> + 'static,
    ) -> El {
        rune::secret_input(self, font)
            .autocorrect(false)
            .autocapitalize(rune::Autocapitalize::None)
            .spellcheck(false)
            .on_secret_edit_opt(access)
    }
}

pub(super) fn column() -> El {
    col()
        .items_stretch()
        .motion(Spring::NONE)
        .w(Defaults::MIN_WIDTH_DP)
        .min_w(0.0)
        .max_w_full()
}

impl Slot<'_> {
    fn build(self, slot: TextFieldSlot, wrap: bool, align: Align) -> El {
        let element = if let Some(build) = self.content {
            build(slot)
        } else {
            let label = text(self.text)
                .font(slot.font)
                .color(slot.color)
                .align(align)
                .line_height_mode(LineHeightMode::Absolute)
                .selectable(false);
            if wrap {
                label.wrap_anywhere()
            } else {
                label.truncate()
            }
        };
        element.transition(Transition::none()).a11y_hidden().inert()
    }
}

struct State {
    focused: bool,
    empty: bool,
    native_placeholder: bool,
    outlined: bool,
}

impl Options<'_> {
    pub(super) fn render<S: 'static, M: Model>(
        self,
        cx: &Cx<S>,
        model: &M,
        access: impl Fn(&mut S) -> Option<&mut M> + 'static,
        outlined: bool,
    ) -> Result<El, Error> {
        let enabled = !self.disabled;
        let single = self.limits == Lines::SingleLine;
        let editable = enabled && !self.read_only;
        let state = State {
            focused: enabled && model.focused(),
            empty: model.empty(),
            native_placeholder: model.native_placeholder(),
            outlined,
        };
        self.compose(
            cx,
            state,
            |font| model.editor(font, single, editable, access),
            None::<fn(El) -> El>,
        )
    }

    pub(super) fn render_trigger<S: 'static>(
        mut self,
        cx: &Cx<S>,
        model: &TextEdit,
        focused: bool,
        trigger: impl FnOnce(El) -> El,
        outlined: bool,
    ) -> Result<El, Error> {
        if model.is_secure() {
            return Err(Error::SecureTrigger);
        }
        self.limits = Lines::SingleLine;
        let disabled = self.disabled;
        let value = one_line(model.display().0);
        let state = State {
            focused: focused && !self.disabled,
            empty: model.empty(),
            native_placeholder: false,
            outlined,
        };
        self.compose(
            cx,
            state,
            |font| text(value.as_str()).font(font).truncate().selectable(false),
            Some(|element: El| {
                let element = element.a11y_value(&value);
                if disabled {
                    element.role("combobox")
                } else {
                    trigger(element)
                }
            }),
        )
    }

    fn semantics(&mut self, mut editor: El) -> El {
        if let Some(key) = self.key.take() {
            editor = editor.key(key);
        }
        if let Some(name) = [
            self.accessible_label.as_deref(),
            self.label.as_ref().map(|s| s.text.as_str()),
            self.placeholder.as_ref().map(|s| s.text.as_str()),
        ]
        .into_iter()
        .flatten()
        .find(|s| !s.trim().is_empty())
        {
            editor = editor.label(name);
        }
        let mut description = self.description.take().unwrap_or_default();
        let supporting = self.supporting.as_ref().map(|slot| slot.text.as_str());
        let error = self.is_error.then(|| {
            self.error
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("Invalid input")
        });
        for hint in [
            self.prefix.as_ref().map(|slot| slot.text.as_str()),
            self.suffix.as_ref().map(|slot| slot.text.as_str()),
            supporting,
            error,
        ]
        .into_iter()
        .flatten()
        {
            if !hint.is_empty() && !description.ends_with(hint) {
                if !description.is_empty() {
                    description.push_str(". ");
                }
                description.push_str(hint);
            }
        }
        if !description.is_empty() {
            editor = editor.description(description);
        }
        if !self.disabled
            && let Some(callback) = self.on_focus_change.take()
        {
            editor = editor.on_focus_change_handler(callback);
        }
        editor
            .invalid(self.is_error)
            .required(self.required)
            .disabled(self.disabled)
    }

    fn configure_editor(&mut self, editor: El) -> El {
        let mut editor = self
            .semantics(editor)
            .read_only(self.read_only || self.disabled)
            .reveal_caret_on_focus(true)
            .indent_with_tab(false)
            .no_focus_ring();
        editor = match self.limits {
            Lines::SingleLine => editor.single_line(),
            Lines::MultiLine { .. } => editor.return_inserts_newline(true).wrap_anywhere(),
        };
        if let Some(max) = self.max_length {
            editor = editor.max_len(max);
        }
        if !self.disabled {
            if let Some(callback) = self.on_change.take() {
                editor = editor.on_input_change_handler(callback);
            }
            if let Some(callback) = self.on_submit.take() {
                editor = editor.on_submit_handler(callback);
            }
            // The caller sees the final keyed input, before any auto-grow viewport.
            if let Some(configure) = self.configure.take() {
                editor = configure(editor);
            }
        }
        if let Lines::MultiLine {
            min,
            max: Some(max),
        } = self.limits
        {
            editor = rune::auto_grow(editor, min, max);
        }
        editor
    }

    fn compose<S: 'static>(
        mut self,
        cx: &Cx<S>,
        state: State,
        make_editor: impl FnOnce(TextStyle) -> El,
        trigger: Option<impl FnOnce(El) -> El>,
    ) -> Result<El, Error> {
        let State {
            focused,
            empty,
            native_placeholder,
            outlined,
        } = state;
        let enabled = !self.disabled;
        let single = self.limits == Lines::SingleLine;
        let theme = ThemeValues::current(cx);
        let scheme = &theme.color_scheme;
        let colors = self.colors.take().map(|colors| *colors).unwrap_or_else(|| {
            if outlined {
                Outlined::tonal_colors(scheme)
            } else {
                Defaults::tonal_colors(scheme)
            }
        });
        let palette = colors.resolve(enabled, self.is_error, focused);
        let selection = colors.selection.unwrap_or_else(|| {
            MaterialExpressiveTheme::selection_colors(cx)
                .unwrap_or_else(|| TextSelectionColors::from_primary(scheme.primary))
                .background
        });
        let shape = self.shape.take().unwrap_or_else(|| {
            if outlined {
                Outlined::rounded_shape(&theme.shapes)
            } else {
                Defaults::rounded_shape(&theme.shapes)
            }
        });
        let size = self
            .visual_size
            .unwrap_or([Defaults::MIN_WIDTH_DP, Defaults::MIN_HEIGHT_DP]);
        let corners = shape.rune_element_corners(size).map_err(Error::Shape)?;
        let vertical = if self.label.is_some() {
            Defaults::LABELED_VERTICAL_PADDING_DP
        } else {
            Defaults::PADDING_DP
        };
        let padding = self.padding.unwrap_or([
            Defaults::PADDING_DP,
            vertical,
            Defaults::PADDING_DP,
            vertical,
        ]);
        if padding.iter().any(|n| !n.is_finite() || *n < 0.0) {
            return Err(Error::InvalidPadding);
        }
        let [start, top, end, bottom] = padding;

        let inherited = TextStyleScope::current(cx);
        let large = theme.typography.body_large;
        let scaled = |style: TextStyleOverride| {
            style
                .resolve_scaled_font(large.font, cx.system_text_scale(), cx.env().scale)
                .map_err(Error::Text)
        };
        let body = scaled(inherited.merge(large.as_override()))?;
        let small = scaled(inherited.merge(theme.typography.body_small.as_override()))?;
        let input_style = inherited.merge(self.style);
        let input = scaled(input_style)?;
        let ink = input_style.color.unwrap_or(palette.input);
        for color in [
            ink,
            selection,
            palette.container,
            palette.border,
            palette.cursor,
            palette.label,
            palette.leading_icon,
            palette.trailing_icon,
            palette.prefix,
            palette.suffix,
            palette.supporting,
            palette.placeholder,
        ] {
            if ![color.r, color.g, color.b, color.a]
                .into_iter()
                .all(f32::is_finite)
            {
                return Err(Error::InvalidColor);
            }
        }
        let line = input.line_px().max(24.0);
        let min_lines = match self.limits {
            Lines::SingleLine => 1,
            Lines::MultiLine { min, max } => {
                let max = max.unwrap_or(u32::MAX as usize);
                if min == 0 || min > max || max > u32::MAX as usize {
                    return Err(Error::Text(TextLayoutError::InvalidLineRange));
                }
                if !(input.line_px() * max as f32).is_finite() {
                    return Err(Error::Text(TextLayoutError::InvalidMetrics));
                }
                min
            }
        };
        let min_height = (input.line_px() * min_lines as f32).max(line);
        let expandable = self.label.is_some() && !self.label_position.always_minimized;
        let target = Frame::target(palette, outlined, focused, empty, expandable);
        let (frame, wake) = if let Some(motion) = self.motion {
            motion
                .sync(cx, &theme, target, enabled)
                .map_err(Error::Motion)?
        } else {
            (target, false)
        };
        let slot = |color, font| TextFieldSlot {
            color,
            font,
            label_minimized_progress: frame.label,
        };
        // Capture the name and descriptions before consuming any decorative slots.
        let trigger = trigger.map(|configure| {
            let action = self.semantics(el().w_full().corners(corners));
            (action, configure)
        });
        let mut editor = make_editor(input)
            .color(ink)
            .line_height_mode(LineHeightMode::Absolute)
            .min_h(min_height)
            .min_w(0.0)
            .w_full()
            .transition(Transition::none());
        let mut overlay = None;
        if let Some(placeholder) = self
            .placeholder
            .as_ref()
            .filter(|_| empty && frame.placeholder > 0.0)
        {
            let hint = palette.placeholder;
            if native_placeholder && placeholder.content.is_none() {
                editor = editor
                    .placeholder(
                        &placeholder.text,
                        material_copy_alpha(hint, hint.a * frame.placeholder),
                    )
                    .placeholder_font(body);
            } else {
                overlay = Some(frame.placeholder);
            }
        }
        let mut value = col().key("value").grow(1.0).min_w(0.0).items_stretch();
        value = if single {
            // Secure reveals and active preedit cannot be rewritten by the view.
            value.max_h(line).clip_rounded(0.0)
        } else {
            value.clip_x()
        };
        if trigger.is_none() {
            editor = self.configure_editor(editor.caret(palette.cursor, selection));
        }
        if let Some(alpha) = overlay
            && let Some(hint) = self.placeholder.take()
        {
            // Share one grid cell so the taller of the hint and editor sizes the row.
            // Bound the hint independently of Rune's scrolling editor viewport.
            let mut hint = col()
                .grid_cell(0)
                .items_stretch()
                .min_w(0.0)
                .inert()
                .a11y_hidden()
                .opacity(alpha)
                .transition(Transition::none())
                .child(hint.build(slot(palette.placeholder, body), !single, Align::Start));
            if let Lines::MultiLine { max: Some(max), .. } = self.limits {
                hint = hint.min_h(0.0).max_h(input.line_px() * max as f32).clip_y();
            }
            value = value
                .grid_columns(&[GridTrack::new(0.0, 1.0)])
                .items_start()
                .child(editor.grid_cell(0))
                .child(hint);
        } else {
            value = value.child(editor);
        }

        let mut content = row().key("content").items_start().min_w(0.0);
        if frame.affix > 0.0
            && let Some(prefix) = self.prefix.take()
        {
            content = content.child(
                prefix
                    .build(slot(palette.prefix, body), false, Align::Start)
                    .opacity(frame.affix)
                    .pr(Defaults::AFFIX_GAP_DP),
            );
        }
        content = content.child(value);
        if frame.affix > 0.0
            && let Some(suffix) = self.suffix.take()
        {
            content = content.child(
                suffix
                    .build(slot(palette.suffix, body), false, Align::End)
                    .opacity(frame.affix)
                    .pl(Defaults::AFFIX_GAP_DP),
            );
        }

        let mut stack = col().items_stretch().min_w(0.0);
        let labeled = self.label.is_some();
        if let Some(label) = self.label.take() {
            let progress = frame.label;
            let font = label_font(body, small, progress, cx.env().scale);
            let height = font.line_px().max(24.0 - 8.0 * progress);
            let reserved = small
                .line_px()
                .max(height * MaterialEasing::EmphasizedAccelerate.transform(progress));
            let expanded_y = if single {
                let face_height = (top + reserved + line + bottom).max(Defaults::MIN_HEIGHT_DP);
                (face_height - height) * 0.5 - top
            } else {
                small.line_px() * 0.5
            };
            // Divide the space left over after measuring the label. Flex order resolves
            // logical start/end for both text and caller-supplied label content.
            let fraction = |align| match align {
                Align::Start => 0.0,
                Align::Center => 0.5,
                Align::End => 1.0,
            };
            let before = fraction(self.label_position.expanded_alignment) * (1.0 - progress)
                + fraction(self.label_position.minimized_alignment) * progress;
            let label = label.build(slot(frame.label_color, font), false, Align::Start);
            stack = stack.child(
                row()
                    .items_center()
                    .min_h(height)
                    .min_w(0.0)
                    .motion(Spring::NONE)
                    .offset(0.0, expanded_y * (1.0 - progress))
                    .inert()
                    .a11y_hidden()
                    .child(el().grow(before))
                    .child(label.shrink())
                    .child(el().grow(1.0 - before)),
            );
            // The value follows the current label height in flow. Only the non-overlapping
            // portion contributes to the overall field height during the transition.
            content = content
                .min_h(height * (1.0 - progress))
                .mb(reserved - height);
        }
        stack = stack.child(content);
        let minimum = MinimumInteractiveComponentSize::current(cx).dp();
        let icon_padding = ((minimum - Defaults::ICON_SIZE_DP) * 0.5).max(0.0);
        let pad = |amount: f32, icon: bool| {
            if icon {
                (amount - icon_padding).max(0.0)
            } else {
                amount
            }
        };
        let mut middle = col()
            .key("middle")
            .items_stretch()
            .min_w(0.0)
            .grow(1.0)
            .pl(pad(start, self.leading.is_some()))
            .pr(pad(end, self.trailing.is_some()))
            .pt(top)
            .pb(bottom)
            .child(stack);
        if !single || labeled {
            middle = middle.self_start();
        }

        let mut face = row()
            .items_center()
            .min_h(Defaults::MIN_HEIGHT_DP)
            .w_full()
            .min_w(0.0)
            .corners(corners)
            .fill(frame.container)
            .motion(Spring::NONE);
        if let Some(leading) = self.leading.take() {
            face = face.child(icon_slot(
                "leading",
                leading,
                palette.leading_icon,
                minimum,
                enabled,
            ));
        }
        face = face.child(middle);
        if let Some(trailing) = self.trailing.take() {
            face = face.child(icon_slot(
                "trailing",
                trailing,
                palette.trailing_icon,
                minimum,
                enabled,
            ));
        }
        if outlined {
            // Keep the stroke out of flex sizing so focus never shifts the caret.
            let edge = Some(0.0);
            face = face.child(
                el().pin(edge, edge, edge, edge)
                    .corners(corners)
                    .border(frame.thickness, frame.border)
                    .inert()
                    .a11y_hidden(),
            );
        }
        if wake {
            face = face.child(poll_after_build());
        }
        let ring = if self.is_error {
            scheme.error
        } else {
            scheme.primary
        };
        let mut container = if let Some((action, configure)) = trigger {
            let action = action.child(face.inert().a11y_hidden());
            let action = configure(action)
                .disabled(!enabled)
                .focus_ring(2.0, -2.0, ring);
            el().w_full().child(action)
        } else {
            // Rune routes presses in the padding to the only reachable descendant
            // input of a textbox container. Child icon actions still arbitrate normally.
            face.role("textbox")
                .disabled(!enabled)
                .focus_visible_within_ring(2.0, -2.0, ring)
                .focus_within_ring_except("leading")
                .focus_within_ring_except("trailing")
        };
        if let Some(configure) = self.container.take() {
            container = configure(container);
        }
        let mut field = column().child(container);
        if self.is_error
            && self.supporting.is_none()
            && let Some(message) = self.error.take()
        {
            self.supporting = Some(Slot {
                text: message,
                content: None,
            });
        }
        if let Some(support) = self.supporting {
            let mut supporting = col()
                .key("supporting")
                .items_stretch()
                .min_w(0.0)
                .pt(Defaults::SUPPORTING_TOP_PADDING_DP)
                .px(Defaults::PADDING_DP);
            if self.is_error {
                supporting = supporting
                    .role("alert")
                    .live_region(LiveRegion::Assertive)
                    .label(self.error.as_deref().unwrap_or(&support.text));
            }
            let content = support.build(slot(palette.supporting, small), true, Align::Start);
            field = field.child(supporting.child(content.min_h(16.0)));
        }
        Ok(field)
    }
}

fn icon_slot(key: &'static str, build: Icon<'_>, color: Color, minimum: f32, enabled: bool) -> El {
    let slot = el()
        .key(key)
        .min_w(minimum)
        .min_h(minimum)
        .center()
        .child(build(color, Defaults::ICON_SIZE_DP));
    if enabled { slot } else { slot.inert() }
}

fn label_font(body: TextStyle, small: TextStyle, progress: f32, scale: f32) -> TextStyle {
    if progress == 0.0 {
        return body;
    }
    if progress == 1.0 {
        return small;
    }
    let lerp = |a: f32, b: f32| a * (1.0 - progress) + b * progress;
    TextStyle {
        size: lerp(body.size, small.size),
        weight: lerp(body.weight, small.weight),
        tracking: lerp(body.tracking, small.tracking),
        line_height: (lerp(body.line_px(), small.line_px()) * scale).ceil() / scale,
        ..if progress < 0.5 { body } else { small }
    }
}
