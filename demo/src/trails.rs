use rune::{Cx, El, Tx, col, icon, row};
use rune_expressive::{
    BottomSheet, BottomSheetScope, Button, ButtonInteractions, ColorScheme, HorizontalDivider,
    IconButton, LargeFlexibleTopAppBar, MediumFlexibleTopAppBar, ModalBottomSheet, RadioButton,
    RadioButtonState, ScrollViewport, SheetState, SheetValue, Switch, SwitchState, ThemeValues,
    TopAppBar, TopAppBarAlignment, TopAppBarScope, TopAppBarState, TwoRowsTopAppBar,
    TypographyStyle, text, text_with_style,
};

use super::{State, control_label, demo_error, glyphs, panel, reveal_on_focus};

const BARS: [&str; 4] = ["Small", "Medium flexible", "Large flexible", "Two rows"];
const MODAL_TRIGGER: &str = "choose-trail";

struct Trail {
    name: &'static str,
    distance: &'static str,
    directions: &'static str,
}

const TRAILS: [Trail; 2] = [
    Trail {
        name: "Fox ridge",
        distance: "4 km · 1 hour",
        directions: "Start at the stone steps. Follow the red markers to the ridge.",
    },
    Trail {
        name: "Mill creek",
        distance: "2 km · 30 min",
        directions: "Cross the footbridge. Keep the creek on your left until the mill.",
    },
];

pub(super) struct Selection {
    variant: usize,
    trail: usize,
    saved: [bool; TRAILS.len()],
    partial_modal: bool,
}

impl Default for Selection {
    fn default() -> Self {
        Self {
            variant: 1,
            trail: 0,
            saved: [false; TRAILS.len()],
            partial_modal: false,
        }
    }
}

struct Picker {
    sheet: SheetState,
    scope: BottomSheetScope,
    viewport: ScrollViewport,
    choices: [RadioButtonState; TRAILS.len()],
    done: ButtonInteractions,
}

impl Picker {
    fn new(partial: bool) -> Self {
        let sheet = if partial {
            SheetState::default()
        } else {
            SheetState::with_enabled_values(
                SheetValue::Hidden,
                [SheetValue::Hidden, SheetValue::Expanded],
            )
            .expect("modal can open and close")
        };
        Self {
            sheet,
            scope: BottomSheetScope::new(),
            viewport: ScrollViewport::new(),
            choices: Default::default(),
            done: ButtonInteractions::new(),
        }
    }
}

pub(super) struct Controls {
    variants: [RadioButtonState; BARS.len()],
    top: TopAppBarState,
    top_scope: TopAppBarScope,
    guide: ScrollViewport,
    guide_id: u64,
    collapse: ButtonInteractions,
    save: ButtonInteractions,
    actions: [ButtonInteractions; 4],
    inline: SheetState,
    inline_scope: BottomSheetScope,
    partial_modal: SwitchState,
    picker: Option<Picker>,
}

impl Controls {
    pub(super) fn new() -> Self {
        Self {
            variants: Default::default(),
            top: TopAppBarState::exit_until_collapsed(),
            top_scope: TopAppBarScope::new(),
            guide: ScrollViewport::new(),
            guide_id: 0,
            collapse: ButtonInteractions::new(),
            save: ButtonInteractions::new(),
            actions: Default::default(),
            inline: SheetState::new(SheetValue::PartiallyExpanded),
            inline_scope: BottomSheetScope::new(),
            partial_modal: SwitchState::default(),
            picker: None,
        }
    }

    pub(super) fn poll(&mut self, tx: &mut Tx) -> Result<bool, String> {
        self.top_scope.poll(tx).map_err(demo_error)?;
        let mut changed = self.top.poll(tx).map_err(demo_error)?;
        changed |= self.collapse.poll_button(tx).map_err(demo_error)?;
        changed |= self.save.poll_button(tx).map_err(demo_error)?;
        for radio in &self.variants {
            changed |= radio.poll(tx).map_err(demo_error)?;
        }
        changed |= ButtonInteractions::poll_all(&self.actions, tx).map_err(demo_error)?;
        changed |= self.inline.poll(tx).map_err(demo_error)?;
        changed |= self.inline_scope.poll(tx).map_err(demo_error)?;
        changed |= self.partial_modal.poll(tx).map_err(demo_error)?;
        if let Some(picker) = &self.picker {
            changed |= picker.sheet.poll(tx).map_err(demo_error)?;
            changed |= picker.scope.poll(tx).map_err(demo_error)?;
            changed |= picker.done.poll_button(tx).map_err(demo_error)?;
            for radio in &picker.choices {
                changed |= radio.poll(tx).map_err(demo_error)?;
            }
            // Keep the modal and its focus trap mounted through the exit animation.
            if picker.sheet.take_dismissed() {
                self.remove_picker();
                changed = true;
            }
        }
        Ok(changed)
    }

    fn remove_picker(&mut self) {
        if let Some(picker) = self.picker.take() {
            picker.sheet.clear();
            picker.scope.clear();
            picker.done.clear();
            for radio in &picker.choices {
                radio.clear();
            }
        }
    }

    fn reset_guide(&mut self, variant: usize) {
        self.top.clear();
        self.top = if variant == 0 {
            TopAppBarState::pinned()
        } else {
            TopAppBarState::exit_until_collapsed()
        };
        // Rune retains the offset by element path. Reset that path and the
        // stretch feedback together, even when the variant stays the same.
        self.guide_id = self.guide_id.wrapping_add(1);
        self.guide = ScrollViewport::new();
        self.collapse.clear();
        self.save.clear();
    }

    pub(super) fn clear(&mut self, selection: &Selection) {
        self.remove_picker();
        self.reset_guide(selection.variant);
        self.inline.clear();
        self.inline_scope.clear();
        self.partial_modal.clear();
        for variant in &self.variants {
            variant.clear();
        }
        for action in &self.actions {
            action.clear();
        }
    }

    pub(super) fn reset_inline_sheet(&mut self) {
        self.inline = SheetState::new(SheetValue::PartiallyExpanded);
    }
}

fn words(cx: &Cx<State>, value: &str, style: TypographyStyle) -> El {
    text_with_style(cx, value, style, Default::default())
        .expect("gallery theme")
        .expect("valid trail text")
        .max_w_full()
}

fn toggle_height(s: &State, cx: &Cx<State>) -> El {
    let expanded = s.trails.top.collapsed_fraction() < 0.5;
    let (name, glyph) = if expanded {
        ("Collapse top app bar", &glyphs::COLLAPSE)
    } else {
        ("Expand top app bar", &glyphs::EXPAND)
    };
    IconButton::new(name)
        .enabled(s.enabled)
        .view_with_interactions(
            cx,
            &s.trails.collapse,
            |tint, size| icon(glyph, size).color(tint),
            move |s| {
                let bar = &s.trails.top;
                bar.set_height_offset(if expanded {
                    bar.height_offset_limit()
                } else {
                    0.0
                });
                s.demo.record(name);
            },
        )
        .expect("valid app bar action")
        .expanded(expanded)
}

fn guide(s: &State, cx: &Cx<State>, trail: &Trail) -> El {
    let theme = ThemeValues::current(cx);
    let mut content = col().w_full().h_fit().padding(16.0).gap(10.0);
    for (heading, note) in [
        ("Trailhead", "Take the park shuttle to the visitor center."),
        ("Directions", trail.directions),
        ("On the way", "Look for a pair of hawks above the meadow."),
        ("Return", "Follow the white signs back to the shuttle stop."),
    ] {
        content = content
            .child(
                words(cx, heading, theme.typography.title_medium).color(theme.color_scheme.primary),
            )
            .child(words(cx, note, theme.typography.body_medium));
    }
    let viewport = s
        .trails
        .guide
        .view(cx, content)
        .key(format!("trail-guide-{}", s.trails.guide_id))
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll_mouse_drag(true)
        .role("region")
        .label("Trail guide")
        .focusable(s.enabled)
        .keyboard_focus_only();
    s.trails.top.set_can_scroll(s.enabled);
    s.trails.top.bind_viewport(viewport)
}

pub(super) fn app_bars(
    s: &State,
    cx: &mut Cx<State>,
    scheme: &ColorScheme,
    width: f32,
) -> Result<El, String> {
    let selection = &s.demo.trails;
    let mut variants = row()
        .w_full()
        .flex_wrap()
        .gap(6.0)
        .role("radiogroup")
        .label("Top app bar")
        .focus_group()
        .focus_follows();
    for (i, name) in BARS.into_iter().enumerate() {
        let radio = RadioButton::new(selection.variant == i)
            .label(name)
            .enabled(s.enabled)
            .view_with_state(cx, &s.trails.variants[i], move |s| {
                if s.demo.trails.variant != i {
                    s.trails.reset_guide(i);
                    s.demo.trails.variant = i;
                    s.demo.record(format!("{name} app bar"));
                }
            })
            .map_err(demo_error)?;
        variants = variants.child(
            row()
                .items_center()
                .child(radio)
                .child(control_label(cx, name)),
        );
    }
    let trail = &TRAILS[selection.trail];
    let scope = &s.trails.top_scope;
    let save = |cx: &mut Cx<State>| {
        let saved = selection.saved[selection.trail];
        let action = IconButton::new(format!("Save {}", trail.name))
            .enabled(s.enabled)
            .view_with_interactions(
                cx,
                &s.trails.save,
                |tint, size| icon(&glyphs::ICONS[1][usize::from(saved)], size).color(tint),
                |s| {
                    let i = s.demo.trails.trail;
                    s.demo.trails.saved[i] = !s.demo.trails.saved[i];
                    let action = if s.demo.trails.saved[i] {
                        "Saved"
                    } else {
                        "Unsaved"
                    };
                    s.demo.record(format!("{action} {}", TRAILS[i].name));
                },
            )
            .expect("valid app bar action")
            .checked(saved);
        [action]
    };
    let bar = match selection.variant {
        0 => TopAppBar::new(trail.name)
            .subtitle(trail.distance)
            .title_horizontal_alignment(TopAppBarAlignment::Center)
            .actions(save)
            .window_insets([0.0; 4])
            .scroll_behavior(&s.trails.top)
            .view(cx, scope),
        1 => MediumFlexibleTopAppBar::new(trail.name)
            .subtitle(trail.distance)
            .navigation_icon(|cx| toggle_height(s, cx))
            .actions(save)
            .window_insets([0.0; 4])
            .scroll_behavior(&s.trails.top)
            .view(cx, scope),
        2 => LargeFlexibleTopAppBar::new(trail.name)
            .subtitle(trail.distance)
            .navigation_icon(|cx| toggle_height(s, cx))
            .actions(save)
            .window_insets([0.0; 4])
            .scroll_behavior(&s.trails.top)
            .view(cx, scope),
        _ => TwoRowsTopAppBar::with_title(|cx, expanded| {
            text(cx, if expanded { "Trail guide" } else { trail.name })
                .expect("gallery theme")
                .expect("valid trail title")
                .truncate()
                .max_w_full()
        })
        .subtitle_content(|cx, expanded| {
            text(cx, if expanded { trail.name } else { trail.distance })
                .expect("gallery theme")
                .expect("valid trail subtitle")
                .truncate()
                .max_w_full()
        })
        .navigation_icon(|cx| toggle_height(s, cx))
        .actions(save)
        .window_insets([0.0; 4])
        .scroll_behavior(&s.trails.top)
        .view(cx, scope),
    };
    let preview = col()
        .w_full()
        .h(272.0 * cx.system_text_scale().max(1.0))
        .fill(scheme.surface)
        .child(bar.label("Trail actions"))
        .child(guide(s, cx, trail));
    let preview = if s.enabled {
        preview
    } else {
        preview.disabled(true).inert()
    };
    let hint = words(
        cx,
        "Scroll the guide or use the arrow. The bottom bar stays in place.",
        ThemeValues::current(cx).typography.body_small,
    )
    .color(scheme.on_surface_variant)
    .shrink();
    Ok(panel(scheme, "16", "App bars", width, Some(hint))
        .child(variants)
        .child(preview))
}

fn details(cx: &Cx<State>, trail: &Trail) -> El {
    let theme = ThemeValues::current(cx);
    let typeface = &theme.typography;
    col()
        .w_full()
        .h_fit()
        .px(20.0)
        .pb(20.0)
        .gap(8.0)
        .child(words(cx, trail.name, typeface.title_large))
        .child(
            words(cx, trail.distance, typeface.body_medium)
                .color(theme.color_scheme.on_surface_variant),
        )
        .child(HorizontalDivider::new().view(cx))
        .child(words(cx, trail.directions, typeface.body_medium))
}

pub(super) fn sheets(
    s: &State,
    cx: &mut Cx<State>,
    scheme: &ColorScheme,
    width: f32,
) -> Result<El, String> {
    let mut controls = row().w_full().flex_wrap().items_center().gap(6.0);
    let current = s.trails.inline.target_value();
    let commands = [
        (
            if current == SheetValue::Expanded {
                "Collapse"
            } else {
                "Show"
            },
            SheetValue::PartiallyExpanded,
        ),
        ("Expand", SheetValue::Expanded),
        ("Hide", SheetValue::Hidden),
    ];
    for (i, (name, target)) in commands.into_iter().enumerate() {
        let button = Button::outlined(name)
            .enabled(s.enabled && current != target)
            .view_with_interactions(cx, &s.trails.actions[i], move |s| {
                let sheet = &s.trails.inline;
                match target {
                    SheetValue::Hidden => sheet.hide(),
                    SheetValue::Expanded => sheet.expand(),
                    SheetValue::PartiallyExpanded if current == SheetValue::Expanded => {
                        sheet.partial_expand()
                    }
                    SheetValue::PartiallyExpanded => sheet.show(),
                }
                s.demo.record(format!("{name} inline sheet"));
            })
            .map_err(demo_error)?
            .chain_on_press(|_: &mut State, tx: &mut Tx| tx.request_poll())
            .label(format!("{name} inline sheet"));
        controls = controls.child(button);
    }
    let partial = Switch::new(s.demo.trails.partial_modal)
        .label("Start modal halfway")
        .enabled(s.enabled)
        .view_with_state(cx, &s.trails.partial_modal, |s, checked| {
            s.demo.trails.partial_modal = checked;
        })
        .map_err(demo_error)?;
    controls = controls.child(
        row()
            .items_center()
            .gap(8.0)
            .child(partial)
            .child(control_label(cx, "Start modal halfway")),
    );
    let open = Button::filled("Open sheet")
        .enabled(s.enabled)
        .view_with_interactions(cx, &s.trails.actions[3], |s| {
            s.trails.picker = Some(Picker::new(s.demo.trails.partial_modal));
            s.demo.record("Choose a trail");
        })
        .map_err(demo_error)?;
    let open = super::modal_trigger(open, MODAL_TRIGGER, s.trails.picker.is_some());
    let trail = &TRAILS[s.demo.trails.trail];
    let inline = BottomSheet::new()
        .label("Trail details")
        .content_window_insets([0.0; 4])
        .gestures_enabled(s.enabled)
        .back_handler_enabled(false)
        .view(cx, &s.trails.inline, &s.trails.inline_scope, |cx| {
            details(cx, trail)
        });
    let inline = if s.enabled {
        inline
    } else {
        inline.disabled(true).inert()
    };
    let preview = col()
        .w_full()
        .h(252.0 * cx.system_text_scale().max(1.0))
        .clip_rounded(0.0)
        .fill(scheme.secondary_container)
        .child(
            row()
                .items_center()
                .gap(8.0)
                .padding(16.0)
                .child(
                    icon(&glyphs::RIDGE, 24.0)
                        .color(scheme.on_secondary_container)
                        .a11y_hidden(),
                )
                .child(
                    words(
                        cx,
                        "Trail guide",
                        ThemeValues::current(cx).typography.title_medium,
                    )
                    .color(scheme.on_secondary_container),
                ),
        )
        .child(inline);
    let hint = words(
        cx,
        "Drag the inline sheet or choose a trail in the modal.",
        ThemeValues::current(cx).typography.body_small,
    )
    .color(scheme.on_surface_variant)
    .shrink();
    Ok(panel(scheme, "17", "Bottom sheets", width, Some(hint))
        .child(controls.child(open))
        .child(preview))
}

pub(super) fn modal(s: &State, cx: &mut Cx<State>) -> Result<Option<El>, String> {
    let Some(picker) = &s.trails.picker else {
        return Ok(None);
    };
    let mut options = col()
        .w_full()
        .h_fit()
        .role("radiogroup")
        .label("Trail")
        .focus_group()
        .focus_follows();
    for (i, trail) in TRAILS.iter().enumerate() {
        let selected = s.demo.trails.trail == i;
        let radio = RadioButton::new(selected)
            .label(trail.name)
            .view_with_state(cx, &picker.choices[i], move |s| {
                s.demo.trails.trail = i;
                s.demo.record(trail.name);
            })
            .map_err(demo_error)?;
        let radio = reveal_on_focus(radio, trail.name);
        let radio = if selected && !s.demo.trails.partial_modal {
            radio.autofocus()
        } else {
            radio
        };
        options = options.child(
            row()
                .items_center()
                .child(radio)
                .child(control_label(cx, trail.name)),
        );
    }
    let done = Button::filled("Done")
        .view_with_interactions(cx, &picker.done, |s| {
            if let Some(picker) = &s.trails.picker {
                picker.sheet.dismiss();
            }
        })
        .map_err(demo_error)?
        .chain_on_press(|_: &mut State, tx: &mut Tx| tx.request_poll());
    let sheet = ModalBottomSheet::new()
        .focus_return(MODAL_TRIGGER)
        .label("Choose a trail")
        .view(cx, &picker.sheet, &picker.scope, |cx| {
            let content = col()
                .w_full()
                .h_fit()
                .px(20.0)
                .pb(16.0)
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .flex_wrap()
                        .child(words(
                            cx,
                            "Choose a trail",
                            ThemeValues::current(cx).typography.title_medium,
                        ))
                        .child(reveal_on_focus(done, "trail-picker-done")),
                )
                .child(options);
            picker
                .viewport
                .view(cx, content)
                .w_full()
                .h_fit()
                .min_h(0.0)
                .shrink()
                .scroll_mouse_drag(true)
        });
    Ok(Some(sheet))
}
