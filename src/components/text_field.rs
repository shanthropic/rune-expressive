// Copyright 2022 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Tonal, rounded text fields with inside labels. Based on AndroidX Material3
//! 1.6.0-alpha03 `TextField.kt`, `OutlinedTextField.kt`, `SecureTextField.kt`,
//! `TextFieldDefaults.kt`, `internal/TextFieldImpl.kt` and tokens 41.1.19 at
//! `eb1a68925b0b9759246783c594a7533e600dbc8c`.
//!
//! Retain a [`TextEdit`] or [`SecretInput`] in app state. Pass the same model
//! to `new` and the accessor in `view`. Rune owns focus, selection, scrolling,
//! keyboard input and editing. Use [`TextFieldBuilder::configure_input`] for
//! platform keyboard hints, paste/key interception, scroll observers, autofill
//! and editor-specific formatting. Rune has no direct equivalent of arbitrary
//! Compose input/output transformations with bidirectional offset mapping.
//! Inside labels and hints follow the model's displayed text, including concealed
//! ranges and IME preedit. Formatting installed later by `configure_input` is
//! local to the editor and cannot inform the surrounding decorations.
//! Rune strips line separators on single-line paste. For programmatically set
//! text, the adapter flattens hard breaks only in the display. Editable models
//! with their own replacements must supply a single-line display themselves.
//!
//! Secure fields always bind a single-line [`SecretInput`]. Rune masks hidden
//! characters with bullets, without system last-character reveal or custom mask
//! glyphs. Toggle [`SecretInput::toggle_visibility`] in a trailing action; Rune
//! retains its secure clipboard, undo, IME and accessibility restrictions.
//! Rune ignores display replacements on secure editors. A revealed value with
//! hard breaks can be clipped to the first line. The adapter never reads or
//! rewrites a secret to flatten it.
//! Never put a secret in labels, descriptions, error messages or slot content.
//!
//! Attach [`TextFieldMotion`] and poll it for Material transitions. Without it
//! the same state changes apply immediately. The adapter adds a keyboard-only
//! focus ring around the field, excluding independently focusable icon slots.
//! A label occupies one line. Custom labels should fit the supplied line height.
//! Single-line centering uses the editor, label and padding metrics; unusually
//! tall icons or affixes can make the expanded label appear above center.
//! Custom multiline hints share the editor's row and clip at the line limit.
//! Native rounded corners resolve against the nominal 280 × 56 dp bounds unless
//! [`TextFieldBuilder::visual_size`] supplies measured bounds. Unsupported
//! theme corner treatments return an error. The default width yields to narrower
//! parents; apply `.w_full()` to the returned element to fill wider layouts.

mod defaults;
mod motion;
mod view;

pub use defaults::OutlinedTextFieldDefaults;
pub use defaults::TextFieldColors;
pub use defaults::TextFieldDefaults;
pub use defaults::TextFieldPalette;
pub use motion::TextFieldMotion;
pub(super) use view::Model as TextFieldModel;
pub(super) use view::plain_input;

use std::fmt;

use rune::{Align, BoolHandler, Color, Cx, El, SecretInput, TextEdit, TextStyle, Tx, TxHandler};

use crate::motion::MotionError;
use crate::shape::{CornerBasedShape, ShapeConversionError};
use crate::typography::{TextLayoutError, TextStyleOverride};

/// Filled by default. Multiline unless `single_line()` is specified.
pub type TextField<'a> = TextFieldBuilder<'a, TextEdit, false>;
/// Transparent container and a continuous rounded border.
pub type OutlinedTextField<'a> = TextFieldBuilder<'a, TextEdit, true>;
/// Filled password field backed by Rune's non-cloneable secret model.
pub type SecureTextField<'a> = TextFieldBuilder<'a, SecretInput, false>;
/// Outlined password field with the same secure editor as [`SecureTextField`].
pub type OutlinedSecureTextField<'a> = TextFieldBuilder<'a, SecretInput, true>;

/// Native line behavior. The default grows from one line with no upper limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextFieldLineLimits {
    SingleLine,
    MultiLine { min: usize, max: Option<usize> },
}

impl Default for TextFieldLineLimits {
    fn default() -> Self {
        Self::MultiLine { min: 1, max: None }
    }
}

/// Inside-label settings. Both alignments default to logical start.
#[derive(Clone, Copy, Debug)]
pub struct TextFieldLabelPosition {
    pub always_minimized: bool,
    pub expanded_alignment: Align,
    pub minimized_alignment: Align,
}

impl Default for TextFieldLabelPosition {
    fn default() -> Self {
        Self {
            always_minimized: false,
            expanded_alignment: Align::Start,
            minimized_alignment: Align::Start,
        }
    }
}

/// Resolved style for custom text content. Fonts already include system scaling.
#[derive(Clone, Copy, Debug)]
pub struct TextFieldSlot {
    pub color: Color,
    pub font: TextStyle,
    /// Zero when expanded, one when minimized.
    pub label_minimized_progress: f32,
}

/// Invalid line limits, font metrics, geometry, color or motion configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextFieldError {
    Text(TextLayoutError),
    Shape(ShapeConversionError),
    Motion(MotionError),
    InvalidColor,
    InvalidPadding,
    /// Static dropdown labels may never copy a secure model into ordinary text.
    SecureTrigger,
}

impl fmt::Display for TextFieldError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(e) => e.fmt(formatter),
            Self::Shape(e) => e.fmt(formatter),
            Self::Motion(e) => e.fmt(formatter),
            Self::InvalidColor => formatter.write_str("field colors must be finite"),
            Self::InvalidPadding => {
                formatter.write_str("field padding must be finite and nonnegative")
            }
            Self::SecureTrigger => {
                formatter.write_str("a secure value cannot be used as a dropdown trigger")
            }
        }
    }
}

impl std::error::Error for TextFieldError {}

type Content<'a> = Box<dyn FnOnce(TextFieldSlot) -> El + 'a>;
type Icon<'a> = Box<dyn FnOnce(Color, f32) -> El + 'a>;

struct Slot<'a> {
    text: String,
    content: Option<Content<'a>>,
}

#[derive(Default)]
struct Options<'a> {
    key: Option<String>,
    disabled: bool,
    read_only: bool,
    required: bool,
    is_error: bool,
    accessible_label: Option<String>,
    description: Option<String>,
    error: Option<String>,
    label_position: TextFieldLabelPosition,
    label: Option<Slot<'a>>,
    placeholder: Option<Slot<'a>>,
    prefix: Option<Slot<'a>>,
    suffix: Option<Slot<'a>>,
    supporting: Option<Slot<'a>>,
    leading: Option<Icon<'a>>,
    trailing: Option<Icon<'a>>,
    style: TextStyleOverride,
    colors: Option<Box<TextFieldColors>>,
    shape: Option<CornerBasedShape>,
    visual_size: Option<[f32; 2]>,
    padding: Option<[f32; 4]>,
    motion: Option<&'a TextFieldMotion>,
    limits: TextFieldLineLimits,
    max_length: Option<usize>,
    configure: Option<Box<dyn FnOnce(El) -> El + 'a>>,
    container: Option<Box<dyn FnOnce(El) -> El + 'a>>,
    on_change: Option<TxHandler>,
    on_submit: Option<TxHandler>,
    on_focus_change: Option<BoolHandler>,
}

/// Shared builder for [`TextField`], [`OutlinedTextField`], [`SecureTextField`]
/// and [`OutlinedSecureTextField`]. Only plain editors accept multiline settings.
#[must_use]
pub struct TextFieldBuilder<'a, M, const OUTLINED: bool> {
    model: &'a M,
    options: Options<'a>,
}

impl<const OUTLINED: bool> TextFieldBuilder<'_, TextEdit, OUTLINED> {
    /// Give an external action the entire visual as a single-line trigger. This
    /// builds no editor, and the visual slots are passive. Apply the action's
    /// role, keyboard and pointer behavior to `trigger` and supply its current
    /// focus state. The container hook receives a separate bounds element.
    /// Both the visual and accessible value use [`TextEdit::display`] with
    /// hard breaks flattened. Secure models return [`TextFieldError::SecureTrigger`].
    /// Use `read_only(true)` with `view` for ordinary selectable read-only text.
    pub fn view_as_trigger<S: 'static>(
        self,
        cx: &Cx<S>,
        focused: bool,
        trigger: impl FnOnce(El) -> El,
    ) -> Result<El, TextFieldError> {
        self.options
            .render_trigger(cx, self.model, focused, trigger, OUTLINED)
    }

    /// Scroll long values horizontally and submit on Return. Display hard line
    /// breaks as spaces and carriage returns as zero-width no-break spaces,
    /// preserving the stored text and native clipboard behavior. Rune cannot
    /// replace active IME preedit or safely combine view replacements with an
    /// editable model's own replacement ranges across edits. In those cases,
    /// keep the displayed text on one line to avoid clipping.
    pub fn single_line(self) -> Self {
        self.line_limits(TextFieldLineLimits::SingleLine)
    }

    /// Use a growing editor with internal scrolling after `max` visible lines.
    pub fn line_limits(mut self, limits: TextFieldLineLimits) -> Self {
        self.options.limits = limits;
        self
    }
}

macro_rules! slot {
    ($name:ident, $custom:ident, $field:ident, $doc:literal) => {
        #[doc = $doc]
        pub fn $name(mut self, text: impl Into<String>) -> Self {
            self.options.$field = Some(Slot {
                text: text.into(),
                content: None,
            });
            self
        }

        #[doc = concat!($doc, " Supply a plain-text equivalent for accessibility.")]
        pub fn $custom(
            mut self,
            text: impl Into<String>,
            build: impl FnOnce(TextFieldSlot) -> El + 'a,
        ) -> Self {
            self.options.$field = Some(Slot {
                text: text.into(),
                content: Some(Box::new(build)),
            });
            self
        }
    };
}

impl<'a, M: view::Model, const OUTLINED: bool> TextFieldBuilder<'a, M, OUTLINED> {
    pub fn new(model: &'a M) -> Self {
        let mut options = Options::default();
        if M::SECURE {
            options.limits = TextFieldLineLimits::SingleLine;
        }
        Self { model, options }
    }

    /// Stable editor key for `Tx::focus`, caret geometry and focus restoration.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.options.key = Some(key.into());
        self
    }

    /// Disabled fields keep the model binding for Rune's focus and IME cleanup.
    /// Editor actions, trigger activation and icon input are disabled.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.options.disabled = !enabled;
        self
    }

    /// Retains focus and native selection/navigation while preventing edits.
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.options.read_only = read_only;
        self
    }

    pub fn required(mut self, required: bool) -> Self {
        self.options.required = required;
        self
    }

    /// Set the invalid state independently of the supporting slot.
    pub fn is_error(mut self, is_error: bool) -> Self {
        self.options.is_error = is_error;
        self
    }

    /// Mark invalid and announce the message. Also displays it below the field
    /// unless an explicit supporting slot is present.
    pub fn error(mut self, message: impl Into<String>) -> Self {
        self.options.is_error = true;
        self.options.error = Some(message.into());
        self
    }

    /// Overrides the name derived from the inside label or placeholder.
    pub fn accessible_label(mut self, name: impl Into<String>) -> Self {
        self.options.accessible_label = Some(name.into());
        self
    }

    /// Additional assistive instructions. Keep this independent of the value.
    pub fn description(mut self, text: impl Into<String>) -> Self {
        self.options.description = Some(text.into());
        self
    }

    pub fn label_position(mut self, inside: TextFieldLabelPosition) -> Self {
        self.options.label_position = inside;
        self
    }

    /// Keep the label above the editor and show affixes and the empty hint at rest.
    pub fn always_minimized(mut self, always: bool) -> Self {
        self.options.label_position.always_minimized = always;
        self
    }

    slot!(
        label,
        label_content,
        label,
        "Inside label and default accessible name."
    );
    slot!(
        placeholder,
        placeholder_content,
        placeholder,
        "Hint for the empty editor."
    );
    slot!(
        prefix,
        prefix_content,
        prefix,
        "Noneditable content before the value."
    );
    slot!(
        suffix,
        suffix_content,
        suffix,
        "Noneditable content after the value."
    );
    slot!(
        supporting_text,
        supporting_content,
        supporting,
        "Wrapping help, counter or validation text below the field."
    );

    /// Receives the state-dependent tint and 24 dp icon size. Mark decorative
    /// icons `a11y_hidden()` and give interactive icons their own accessible name.
    pub fn leading_icon(mut self, build: impl FnOnce(Color, f32) -> El + 'a) -> Self {
        self.options.leading = Some(Box::new(build));
        self
    }

    /// The trailing icon can be a separate action such as clear or reveal.
    pub fn trailing_icon(mut self, build: impl FnOnce(Color, f32) -> El + 'a) -> Self {
        self.options.trailing = Some(Box::new(build));
        self
    }

    pub fn text_style(mut self, style: impl Into<TextStyleOverride>) -> Self {
        self.options.style = style.into();
        self
    }

    pub fn colors(mut self, colors: TextFieldColors) -> Self {
        self.options.colors = Some(Box::new(colors));
        self
    }

    /// Rounded container override. Connected groups compute their own corners.
    pub fn shape(mut self, shape: CornerBasedShape) -> Self {
        self.options.shape = Some(shape);
        self
    }

    /// Measured container bounds in dp, excluding supporting text, for size-dependent corners.
    pub fn visual_size(mut self, size: [f32; 2]) -> Self {
        self.options.visual_size = Some(size);
        self
    }

    /// Logical start, top, end and bottom padding in dp.
    pub fn content_padding(mut self, padding: [f32; 4]) -> Self {
        self.options.padding = Some(padding);
        self
    }

    pub fn motion(mut self, motion: &'a TextFieldMotion) -> Self {
        self.options.motion = Some(motion);
        self
    }

    /// Rune limits typing, paste and IME commits in Unicode scalar values.
    pub fn max_length(mut self, max: usize) -> Self {
        self.options.max_length = Some(max);
        self
    }

    /// Customize the enabled inner editor, e.g. `|e| e.input_mode(rune::InputMode::Email)`.
    /// Return the same input; keep the edit accessor and the line mode intact.
    pub fn configure_input(mut self, configure: impl FnOnce(El) -> El + 'a) -> Self {
        self.options.configure = Some(Box::new(configure));
        self
    }

    /// Map the full visual including icons, excluding supporting text. This is
    /// a separate element from the editor or trigger; each keeps its own key.
    pub fn configure_container(mut self, configure: impl FnOnce(El) -> El + 'a) -> Self {
        self.options.container = Some(Box::new(configure));
        self
    }

    /// Read the updated model in the callback. No extra text copy is made.
    pub fn on_change<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.options.on_change = Some(TxHandler::new(f));
        self
    }

    pub fn on_submit<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.options.on_submit = Some(TxHandler::new(f));
        self
    }

    pub fn on_focus_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, bool, &mut Tx) + 'static,
    ) -> Self {
        self.options.on_focus_change = Some(BoolHandler::new(f));
        self
    }

    /// Build the field, binding Rune edits back to the retained model.
    pub fn view<S: 'static>(
        self,
        cx: &Cx<S>,
        access: impl Fn(&mut S) -> &mut M + 'static,
    ) -> Result<El, TextFieldError> {
        self.view_opt(cx, move |s| Some(access(s)))
    }

    /// A fallible binding for rows or dialogs that may disappear between events.
    pub fn view_opt<S: 'static>(
        self,
        cx: &Cx<S>,
        access: impl Fn(&mut S) -> Option<&mut M> + 'static,
    ) -> Result<El, TextFieldError> {
        self.options.render(cx, self.model, access, OUTLINED)
    }
}

type BuildField<'a, S> =
    Box<dyn FnOnce(&Cx<S>, CornerBasedShape) -> Result<El, TextFieldError> + 'a>;

/// A vertical group. Each field keeps its own editor, actions and validation.
/// A supporting row separates the adjacent containers, restoring both outer edges.
#[must_use]
pub struct ConnectedTextFields<'a, S> {
    fields: Vec<(bool, BuildField<'a, S>)>,
}

impl<S> Default for ConnectedTextFields<'_, S> {
    fn default() -> Self {
        Self { fields: Vec::new() }
    }
}

impl<'a, S: 'static> ConnectedTextFields<'a, S> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn field<M: view::Model, const OUTLINED: bool>(
        mut self,
        field: TextFieldBuilder<'a, M, OUTLINED>,
        access: impl Fn(&mut S) -> &mut M + 'static,
    ) -> Self {
        let separated = field.options.supporting.is_some()
            || (field.options.is_error && field.options.error.is_some());
        self.fields.push((
            separated,
            Box::new(move |cx, shape| field.shape(shape).view(cx, access)),
        ));
        self
    }

    pub fn view(self, cx: &Cx<S>) -> Result<El, TextFieldError> {
        let mut column = view::column().gap(TextFieldDefaults::CONNECTED_GAP_DP);
        let count = self.fields.len();
        let mut above = false;
        for (index, (separated, build)) in self.fields.into_iter().enumerate() {
            let below = !separated && index + 1 < count;
            column =
                column.child(build(cx, TextFieldDefaults::connected_shape(above, below))?.w_full());
            above = below;
        }
        Ok(column)
    }
}
