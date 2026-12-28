# Text fields

Let people enter and edit text in a filled or outlined field.

## Editing

Use `TextField` for a filled editor or `OutlinedTextField` for a transparent editor with a continuous border. Both keep the label inside the rounded container. In the [playground](/playground/), edit **From** and **To**, choose a **Meeting point**, and try a made-up **Practice code**.

Keep a `rune::TextEdit` in app state for each value. Pass the same model to `new` and the mutable accessor in `view`. Rune keeps the selection, undo history and composition across builds. These examples use a view helper returning `Result<rune::El, TextFieldError>`.

```rust
use rune_expressive::components::text_field::{TextField, TextFieldError};

let field = TextField::new(&state.distance)
    .key("route-distance")
    .single_line()
    .label("Distance")
    .placeholder("5")
    .suffix("km")
    .configure_input(|e| e.input_mode(rune::InputMode::Decimal));
let field = if state.invalid_distance {
    field.error("Enter a distance greater than zero.")
} else {
    field.supporting_text("Include the return trip.")
};
Ok(field.view(cx, |s| &mut s.distance)?.w_full())
```

Plain fields grow from one line by default. For a bounded notes field, use `.line_limits(TextFieldLineLimits::MultiLine { min: 2, max: Some(5) })`. Longer notes scroll inside the field. Return inserts a line break; the platform's primary modifier plus Return submits. With `.single_line()`, Return submits and long values scroll horizontally.

When you paste plain text into a single-line field, Rune strips line feeds, carriage returns and Unicode line and paragraph separators (U+2028 and U+2029). Rich HTML paste can turn line feeds into spaces. Text supplied through `TextEdit::new` or `replace_text` keeps its original breaks. The field displays carriage returns as zero-width characters and other hard breaks as spaces.

If you set replacement ranges on an editable `TextEdit`, supply a single-line display yourself so Rune can keep those ranges aligned across edits. Hard breaks in active IME composition can also clip the text.

Use `.on_change(|s: &mut State, tx| …)` to validate the updated model and `.on_submit` to handle submission. `.max_length(n)` limits committed input to `n` Unicode scalar values. To focus a keyed field from a handler, call `tx.focus("route-distance", true)`.

## Labels and actions

An empty, unfocused field shows the expanded label. Focus or a value moves it above the editor. `.always_minimized(true)` keeps room for the placeholder and affixes even at rest. `prefix` and `suffix` stay outside the edited value. Use `label_content`, `placeholder_content`, `prefix_content`, `suffix_content` or `supporting_content` for custom visuals. Supply a text equivalent and use the slot's scaled font and color.

Labels and hints follow the displayed value, including concealed ranges and replacements on the model. Set `expanded_alignment` and `minimized_alignment` on `TextFieldLabelPosition` to move a one-line label between logical start, center and end. A custom multiline hint can grow the field up to its line limit. Extra hint content is clipped.

`leading_icon` and `trailing_icon` receive a tint and icon size. Hide decorative icons from accessibility and give each [icon button](/components/icon-buttons/) its own name. Supply `.accessible_label` when there is no visible label. `.required(true)` marks a required value. `.error(message)` sets the invalid state and provides the message as supporting text unless you supply your own supporting row. `.read_only(true)` allows focus and copying in a plain field. `.enabled(false)` disables the editor and its icon actions.

## Secure fields

Store `rune::SecretInput::empty()` for each password. `SecureTextField` and `OutlinedSecureTextField` use Rune's single-line secure editor.

```rust
OutlinedSecureTextField::new(&state.code)
    .key("access-code")
    .label("Access code")
    .view(cx, |s| &mut s.code)
```

For a reveal action, call `s.code.toggle_visibility()` in a trailing button handler. Choose **Show code** or **Hide code** from `state.code.is_revealed()`. Rune keeps copy, cut, undo and IME composition disabled even while revealed. It masks hidden characters with bullets. Keep the value out of labels, descriptions, callbacks that log text and error messages.

Rune ignores display replacements on secure inputs. A revealed value containing hard line breaks can be clipped after its first line. The field leaves the secret unchanged.

## Connected fields

```rust
ConnectedTextFields::new()
    .field(TextField::new(&state.from).single_line().label("From"),
           |s: &mut State| &mut s.from)
    .field(TextField::new(&state.to).single_line().label("To"),
           |s| &mut s.to)
    .view(cx)
```

The group uses a 2 dp gap, 12 dp outer corners and 4 dp adjoining corners. Supporting text between two fields restores the larger corners on both sides of that break. Each container is at least 56 dp tall.

## Dropdown anchors

For an [exposed dropdown](/components/menus/#exposed-dropdowns), apply `.configure_container(|c| state.routes.bounds(c))` to measure the whole field, including icons. For filtering, use `configure_input` to apply `menu_anchor` with `PrimaryEditable` directly to the editor. The editor and container keep separate keys.

For a choice-only field, use `view_as_trigger` on a plain model. This makes the entire visual one trigger for pointer and keyboard activation. It displays and announces the same single-line value from `TextEdit::display()`. Secure models are rejected. Track focus with `on_focus_change`.

```rust
TextField::new(&state.place)
    .label("Meeting point")
    .on_focus_change(|s: &mut State, focused, _| s.place_focused = focused)
    .configure_container(|c| state.routes.bounds(c))
    .view_as_trigger(cx, state.place_focused, |trigger| {
        state.routes.menu_anchor(
            trigger, ExposedDropdownMenuAnchorType::PrimaryNotEditable,
            state.expanded, true, |s: &mut State, open| s.expanded = open,
        )
    })
```

## Motion

Retain a `TextFieldMotion::default()` per field and attach it with `.motion(&state.distance_motion)` to animate label size and position, hint and affix opacity, and container and border changes. Return `state.distance_motion.poll(tx).expect("field motion")` from the [app poll hook](/get-started/#src-main-rs). Poll every attached field each frame and combine their rebuild flags. Call `clear()` when removing a field. Without a motion handle, changes appear immediately.
