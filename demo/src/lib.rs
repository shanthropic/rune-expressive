#![forbid(unsafe_code)]
#![deny(deprecated)]

mod extended;
mod glyphs;
mod inputs;
mod lists;
mod map;
mod menus;
mod navigation;
mod theme;
mod trails;
mod trip;

use rune::{AppSpec, Color, Cx, El, LiveRegion, Provided, TextStyle, Tx, col, el, icon, row, text};
use rune_expressive::{
    Button, ButtonColors, ButtonGroup, ButtonGroupItem, ButtonInteractions, ButtonSize,
    ButtonStyle, CircularWavyProgressIndicator, ColorScheme, ContainedLoadingIndicator,
    DropdownMenuPopup, DropdownMenuPopupPositionProvider, ExtendedFloatingActionButtonExpansion,
    FlexibleBottomAppBar, FloatingActionButtonMenu, FloatingActionButtonMenuItem,
    FloatingActionButtonVisibility, FloatingActionButtonVisibilityAlignment, IconButtonStyle,
    IconButtonWidthOption, IconToggleButton, LargeExtendedFloatingActionButton,
    LinearWavyProgressIndicator, LoadingIndicator, MaterialExpressiveTheme,
    MediumExtendedFloatingActionButton, MediumFloatingActionButton, MenuAnchorPosition,
    RippleError, ScrollViewport, SmallExtendedFloatingActionButton, SplitButtonAction,
    SplitButtonDefaults, SplitButtonLayout, SurfaceScope, Switch, SwitchState, TextStyleScope,
    ThemeScope, ThemeValues, ToggleButton, ToggleFloatingActionButton, text_with_style,
};

const SIZES: [&str; 5] = ["XS", "S", "M", "L", "XL"];
const PERIODS: [&str; 3] = ["Day", "Week", "Month"];
const PANEL_INSET: f32 = 18.0;

struct FeedbackPreview {
    progress: f32,
    indeterminate: bool,
}

impl Default for FeedbackPreview {
    fn default() -> Self {
        Self {
            progress: 0.4,
            indeterminate: true,
        }
    }
}

impl FeedbackPreview {
    fn preview_progress(&self) -> f32 {
        if self.indeterminate {
            f32::NAN
        } else {
            self.progress
        }
    }

    fn preview_label(&self) -> &'static str {
        if self.indeterminate {
            "Indeterminate"
        } else {
            "Determinate preview"
        }
    }
}

#[derive(Default)]
struct Examples {
    icons: [bool; 4],
    compact_fabs: bool,
    playing: bool,
    shuffle: bool,
    period: usize,
    offset: i32,
    menu_open: bool,
    loading: FeedbackPreview,
    wavy: FeedbackPreview,
    plan: lists::Plan,
    map: map::Settings,
    route: menus::Route,
    destination: usize,
    trails: trails::Selection,
    columns: extended::ColumnSelection,
    trend_period: usize,
    activity: extended::IntensitySelection,
    capacity: extended::CapacitySelection,
    count: u32,
    last: String,
}

impl Examples {
    fn record(&mut self, action: impl Into<String>) {
        self.count += 1;
        self.last = action.into();
    }

    fn feedback_mut(&mut self, loading: bool) -> &mut FeedbackPreview {
        if loading {
            &mut self.loading
        } else {
            &mut self.wavy
        }
    }
}

struct State {
    light: Provided<MaterialExpressiveTheme>,
    dark: Provided<MaterialExpressiveTheme>,
    host_dark: Option<bool>,
    scope: ThemeScope,
    viewport: ScrollViewport,
    sizes: ButtonGroup,
    periods: ButtonGroup,
    period_steps: ButtonGroup,
    buttons: [ButtonInteractions; 5],
    icons: [ButtonInteractions; 4],
    split: [ButtonInteractions; 2],
    enable_examples: SwitchState,
    reset: ButtonInteractions,
    footer: SurfaceScope,
    fab: ButtonInteractions,
    fab_mode: SwitchState,
    visibility: FloatingActionButtonVisibility,
    expansion: [ExtendedFloatingActionButtonExpansion; 2],
    extended: [ButtonInteractions; 3],
    play_mix_text: TextStyleScope,
    play_mix_surface: SurfaceScope,
    menu: FloatingActionButtonMenu,
    toggle: ToggleFloatingActionButton,
    loading: [LoadingIndicator; 2],
    contained_loading: [ContainedLoadingIndicator; 2],
    linear_progress: [LinearWavyProgressIndicator; 2],
    circular_progress: [CircularWavyProgressIndicator; 2],
    loading_controls: [ButtonInteractions; 2],
    progress_controls: [ButtonInteractions; 2],
    loading_mode: SwitchState,
    progress_mode: SwitchState,
    lists: lists::Lists,
    map: map::Controls,
    route_options: ButtonInteractions,
    route_popup: DropdownMenuPopup,
    style_popup: DropdownMenuPopup,
    navigation: navigation::Controls,
    trails: trails::Controls,
    inputs: inputs::Controls,
    trip: trip::Controls,
    columns: extended::ColumnControls,
    trend: extended::TrendControls,
    activity: extended::IntensityControls,
    capacity: extended::CapacityControls,
    size: usize,
    enabled: bool,
    demo: Examples,
}

impl State {
    fn new() -> Self {
        Self {
            light: theme::for_mode(false),
            dark: theme::for_mode(true),
            host_dark: None,
            scope: ThemeScope::new(),
            viewport: ScrollViewport::new(),
            sizes: ButtonGroup::connected(),
            periods: ButtonGroup::connected(),
            period_steps: ButtonGroup::new(),
            buttons: Default::default(),
            icons: Default::default(),
            split: Default::default(),
            enable_examples: Default::default(),
            reset: ButtonInteractions::new(),
            footer: SurfaceScope::new(),
            fab: ButtonInteractions::new(),
            fab_mode: SwitchState::default(),
            visibility: FloatingActionButtonVisibility::new(
                FloatingActionButtonVisibilityAlignment::Center,
            ),
            expansion: Default::default(),
            extended: Default::default(),
            play_mix_text: TextStyleScope::new(),
            play_mix_surface: SurfaceScope::new(),
            menu: FloatingActionButtonMenu::new(),
            toggle: ToggleFloatingActionButton::new("Quick actions").medium(),
            loading: std::array::from_fn(|_| LoadingIndicator::new()),
            contained_loading: std::array::from_fn(|_| ContainedLoadingIndicator::new()),
            linear_progress: std::array::from_fn(|_| {
                LinearWavyProgressIndicator::new().size(200.0, 10.0)
            }),
            circular_progress: std::array::from_fn(|_| CircularWavyProgressIndicator::new()),
            loading_controls: Default::default(),
            progress_controls: Default::default(),
            loading_mode: Default::default(),
            progress_mode: Default::default(),
            lists: lists::Lists::new(),
            map: Default::default(),
            route_options: ButtonInteractions::new(),
            route_popup: DropdownMenuPopup::new(),
            style_popup: DropdownMenuPopup::new().focusable(false).position_provider(
                DropdownMenuPopupPositionProvider::new(MenuAnchorPosition::End),
            ),
            navigation: Default::default(),
            trails: trails::Controls::new(),
            inputs: inputs::Controls::new(),
            trip: trip::Controls::new(),
            columns: extended::ColumnControls::new(),
            trend: extended::TrendControls::new(),
            activity: extended::IntensityControls::new(),
            capacity: extended::CapacityControls::new(),
            size: 1,
            enabled: true,
            demo: Examples::default(),
        }
    }

    fn poll(&mut self, tx: &mut Tx) -> Result<bool, String> {
        let mut changed = false;
        for actions in [
            &self.buttons[..],
            &self.icons,
            &self.split,
            &self.loading_controls,
            &self.progress_controls,
        ] {
            changed |= ButtonInteractions::poll_all(actions, tx).map_err(demo_error)?;
        }
        changed |= self.reset.poll_button(tx).map_err(demo_error)?;
        for switch in [
            &self.enable_examples,
            &self.fab_mode,
            &self.loading_mode,
            &self.progress_mode,
        ] {
            changed |= switch.poll(tx).map_err(demo_error)?;
        }
        changed |= self.fab.poll_button(tx).map_err(demo_error)?;
        changed |= self.visibility.poll(tx).map_err(demo_error)?;
        for expansion in &self.expansion {
            changed |= expansion.poll(tx).map_err(demo_error)?;
        }
        changed |= self.inputs.poll(tx)?;
        changed |= self.trip.poll(&mut self.demo.last, tx)?;
        changed |= self.columns.poll(tx)?;
        changed |= self.trend.poll(tx)?;
        changed |= self.activity.poll(tx)?;
        changed |= self.capacity.poll(tx)?;
        changed |= ButtonInteractions::poll_all(&self.extended, tx).map_err(demo_error)?;
        for group in [&self.sizes, &self.periods, &self.period_steps] {
            changed |= group.poll(tx).map_err(demo_error)?;
        }
        changed |= self.toggle.poll(tx).map_err(demo_error)?;
        changed |= self.menu.poll(tx).map_err(demo_error)?;
        changed |= self.lists.poll(&self.demo.plan, tx).map_err(demo_error)?;
        changed |= self.map.poll(tx).map_err(demo_error)?;
        changed |= self.route_options.poll_button(tx).map_err(demo_error)?;
        changed |= self.route_popup.poll(tx).map_err(demo_error)?;
        changed |= self.style_popup.poll(tx).map_err(demo_error)?;
        changed |= self.navigation.poll(tx).map_err(demo_error)?;
        changed |= self.trails.poll(tx)?;
        for indicator in &self.loading {
            changed |= indicator.poll(tx).map_err(demo_error)?;
        }
        for indicator in &self.contained_loading {
            changed |= indicator.poll(tx).map_err(demo_error)?;
        }
        for indicator in &self.linear_progress {
            changed |= indicator.poll(tx).map_err(demo_error)?;
        }
        for indicator in &self.circular_progress {
            changed |= indicator.poll(tx).map_err(demo_error)?;
        }
        Ok(changed)
    }

    fn cancel_selection_input(&mut self) {
        self.demo.menu_open = false;
        self.fab_mode.clear();
        self.visibility.clear();
        for expansion in &self.expansion {
            expansion.clear();
        }
        self.inputs.cancel();
        self.trip.cancel(&mut self.demo.last);
        self.columns.clear();
        self.trend.clear();
        self.activity.clear(&mut self.demo.activity);
        self.capacity.clear();
        self.menu.clear();
        self.toggle.clear();
        self.loading_mode.clear();
        self.progress_mode.clear();
        self.lists.clear();
        self.map.clear_switches();
        self.demo.route.close();
        self.route_options.clear();
        self.route_popup.clear();
        self.style_popup.clear();
        self.navigation.clear();
        self.trails.clear(&self.demo.trails);
    }

    fn clear_feedback(&self) {
        for indicator in &self.loading {
            indicator.clear();
        }
        for indicator in &self.contained_loading {
            indicator.clear();
        }
        for indicator in &self.linear_progress {
            indicator.clear();
        }
        for indicator in &self.circular_progress {
            indicator.clear();
        }
    }
}

fn demo_error(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn label(value: impl Into<String>, size: f32, weight: f32, color: Color) -> El {
    text(value.into())
        .font(TextStyle::new(size, weight))
        .color(color)
}

fn control_label(cx: &Cx<State>, name: &str) -> El {
    let theme = ThemeValues::current(cx);
    text_with_style(cx, name, theme.typography.body_medium, Default::default())
        .expect("gallery theme")
        .expect("valid control label")
        .color(theme.color_scheme.on_surface)
        .shrink()
        .inert()
        .a11y_hidden()
}

// Modal autofocus and focus return can land outside a short scroll viewport.
fn reveal_on_focus(control: El, key: &'static str) -> El {
    control
        .key(key)
        .chain_on_focus_change(move |_: &mut State, focused, tx| {
            if focused {
                tx.scroll_into_view(key);
            }
        })
}

fn modal_trigger(button: El, key: &'static str, expanded: bool) -> El {
    reveal_on_focus(button, key)
        .has_popup(rune::HasPopup::Dialog)
        .expanded(expanded)
}

fn panel_header(scheme: &ColorScheme, number: &str, title: &str, header: Option<El>) -> El {
    let heading = row()
        .items_center()
        .gap(10.0)
        .child(label(number, 12.0, 600.0, scheme.primary))
        .child(label(title, 18.0, 600.0, scheme.on_surface));
    let mut top = row()
        .items_center()
        .w_full()
        .justify_between()
        .flex_wrap()
        .gap(6.0)
        .child(heading);
    if let Some(extra) = header {
        top = top.child(extra);
    }
    top
}

fn panel(scheme: &ColorScheme, number: &str, title: &str, width: f32, header: Option<El>) -> El {
    col()
        .w(width)
        .h_fit()
        .px(PANEL_INSET)
        .py(16.0)
        .radius(24.0)
        .gap(12.0)
        .fill(scheme.surface_container_low)
        .child(panel_header(scheme, number, title, header))
}

fn buttons(
    s: &State,
    cx: &mut Cx<State>,
    scheme: &ColorScheme,
    width: f32,
) -> Result<El, RippleError> {
    let sizes = [ButtonGroupItem::new(50.0); 5];
    let picker = s.sizes.view_single_select(
        cx,
        "Button size",
        s.size,
        &sizes,
        |i, checked| {
            ToggleButton::filled(SIZES[i], checked)
                .size(ButtonSize::ExtraSmall)
                .enabled(s.enabled)
        },
        |state, i| state.size = i,
    )?;
    let mut examples = row().w_full().flex_wrap().gap(10.0).items_center();
    for (i, (name, style)) in [
        ("Filled", ButtonStyle::Filled),
        ("Tonal", ButtonStyle::FilledTonal),
        ("Elevated", ButtonStyle::Elevated),
        ("Outlined", ButtonStyle::Outlined),
        ("Text", ButtonStyle::Text),
    ]
    .into_iter()
    .enumerate()
    {
        let button = Button::new(name)
            .style(style)
            .size(ButtonSize::ALL[s.size])
            .enabled(s.enabled);
        examples =
            examples.child(
                button.view_with_interactions(cx, &s.buttons[i], move |state| {
                    state.demo.record(format!("{name} · {}", SIZES[state.size]));
                })?,
            );
    }
    Ok(panel(scheme, "01", "Buttons", width, Some(picker)).child(examples))
}

fn icons(s: &State, cx: &Cx<State>, scheme: &ColorScheme, width: f32) -> Result<El, RippleError> {
    use IconButtonWidthOption::{Narrow, Uniform, Wide};
    let mut actions = row().items_center().gap(10.0).flex_wrap();
    for (i, (name, style, option)) in [
        ("Favorite", IconButtonStyle::Filled, Uniform),
        ("Bookmark", IconButtonStyle::FilledTonal, Wide),
        ("Star", IconButtonStyle::Outlined, Narrow),
        ("Notifications", IconButtonStyle::Standard, Uniform),
    ]
    .into_iter()
    .enumerate()
    {
        let active = s.demo.icons[i];
        let action = IconToggleButton::new(name, active)
            .style(style)
            .width(option)
            .enabled(s.enabled)
            .view_with_interactions(
                cx,
                &s.icons[i],
                |tint, size| icon(&glyphs::ICONS[i][usize::from(active)], size).color(tint),
                move |state, checked| {
                    state.demo.icons[i] = checked;
                    state.demo.record(format!(
                        "{name} {}",
                        if state.demo.icons[i] { "on" } else { "off" }
                    ));
                },
            )?;
        actions = actions.child(action);
    }
    Ok(panel(scheme, "02", "Icon buttons", width, None).child(actions))
}

fn split(s: &State, cx: &Cx<State>, scheme: &ColorScheme, width: f32) -> Result<El, RippleError> {
    let size = ButtonSize::Small;
    let typography = ThemeValues::current(cx).typography;
    let tint = ButtonColors::for_style(ButtonStyle::Filled, scheme)
        .resolve(s.enabled)
        .1;
    let (action, glyph) = if s.demo.playing {
        ("Pause mix", &glyphs::PAUSE)
    } else {
        ("Play mix", &glyphs::PLAY)
    };
    let leading_icon = icon(glyph, SplitButtonDefaults::leading_icon_size_dp(size)).color(tint);
    let trailing_icon = icon(
        &glyphs::SHUFFLE,
        SplitButtonDefaults::trailing_icon_size_dp(size),
    )
    .color(tint);
    let action_label = text_with_style(cx, action, typography.label_large, Default::default())
        .expect("gallery theme")
        .expect("valid split button label")
        .color(tint)
        .shrink();
    let leading = SplitButtonAction::new(action).enabled(s.enabled).content(
        row()
            .items_center()
            .shrink()
            .gap(size.icon_spacing_dp())
            .child(leading_icon)
            .child(action_label),
    );
    let trailing = SplitButtonAction::new("Shuffle")
        .enabled(s.enabled)
        .content(trailing_icon);
    let control = SplitButtonLayout::new(leading, trailing)
        .size(size)
        .trailing_checked(s.demo.shuffle)
        .view_with_interactions(
            cx,
            &s.split[0],
            &s.split[1],
            |state| {
                state.demo.playing = !state.demo.playing;
                state.demo.record(if state.demo.playing {
                    "Mix playing"
                } else {
                    "Mix paused"
                });
            },
            |state| {
                state.demo.shuffle = !state.demo.shuffle;
                state.demo.record(shuffle_label(state.demo.shuffle));
            },
        )?;
    let status = text_with_style(
        cx,
        shuffle_label(s.demo.shuffle),
        typography.label_medium,
        Default::default(),
    )
    .expect("gallery theme")
    .expect("valid shuffle status")
    .color(scheme.on_surface_variant);
    Ok(panel(scheme, "03", "Split button", width, None).child(
        row()
            .items_center()
            .gap(12.0)
            .flex_wrap()
            .child(control)
            .child(status),
    ))
}

fn shuffle_label(shuffle: bool) -> &'static str {
    if shuffle { "Shuffle on" } else { "Shuffle off" }
}

fn groups(
    s: &State,
    cx: &mut Cx<State>,
    scheme: &ColorScheme,
    width: f32,
) -> Result<El, RippleError> {
    let member = ((width - 44.0) / 3.0).min(92.0);
    let periods = [ButtonGroupItem::new(member); 3];
    let connected = s.periods.view_single_select(
        cx,
        "Period",
        s.demo.period,
        &periods,
        |i, checked| ToggleButton::filled(PERIODS[i], checked).enabled(s.enabled),
        |state, i| {
            state.demo.period = i;
            state.demo.offset = 0;
            state.demo.record(format!("{} selected", PERIODS[i]));
        },
    )?;
    let standard = s
        .period_steps
        .view(cx, &[ButtonGroupItem::new(104.0); 2], |cx, slot| {
            let previous = slot.index == 0;
            let button =
                Button::outlined(if previous { "Previous" } else { "Next" }).enabled(s.enabled);
            slot.button(cx, button, move |state| {
                state.demo.offset += if previous { -1 } else { 1 };
                state.demo.record(format!(
                    "{} {:+}",
                    PERIODS[state.demo.period], state.demo.offset
                ));
            })
        })?;
    let hint = label("Press to expand", 13.0, 400.0, scheme.on_surface_variant);
    Ok(
        panel(scheme, "04", "Button groups", width, Some(hint)).child(
            row()
                .items_center()
                .gap(20.0)
                .flex_wrap()
                .child(connected)
                .child(standard),
        ),
    )
}

fn fabs(
    s: &State,
    cx: &mut Cx<State>,
    scheme: &ColorScheme,
    width: f32,
) -> Result<El, RippleError> {
    let medium = MediumFloatingActionButton::new("Favorite")
        .enabled(s.enabled)
        .animate_visibility(&s.visibility, !s.demo.compact_fabs)
        .view_with_interactions(
            cx,
            &s.fab,
            |tint, size| icon(&glyphs::ICONS[0][0], size).color(tint),
            |state| state.demo.record("Favorite FAB"),
        )?;
    let small = SmallExtendedFloatingActionButton::new("Play mix")
        .enabled(s.enabled)
        .view_with_interactions_and_content_builder(
            cx,
            &s.play_mix_text,
            &s.play_mix_surface,
            &s.extended[0],
            |cx| {
                rune_expressive::text(cx, "Play mix")
                    .expect("gallery theme")
                    .expect("valid FAB text")
            },
            |state| {
                state.demo.playing = true;
                state.demo.record("Play mix");
            },
        )?;
    let medium_extended = MediumExtendedFloatingActionButton::new("New note")
        .available_width_dp(width - 2.0 * PANEL_INSET)
        .enabled(s.enabled)
        .animate_expansion(&s.expansion[0], !s.demo.compact_fabs)
        .view_with_interactions_and_icon(
            cx,
            &s.extended[1],
            |tint, size| icon(&glyphs::EDIT, size).color(tint),
            |state| state.demo.record("New note"),
        )?;
    let large = LargeExtendedFloatingActionButton::new("Archive")
        .available_width_dp(width - 2.0 * PANEL_INSET)
        .enabled(s.enabled)
        .animate_expansion(&s.expansion[1], !s.demo.compact_fabs)
        .view_with_interactions_and_icon(
            cx,
            &s.extended[2],
            |tint, size| icon(&glyphs::ARCHIVE, size).color(tint),
            |state| state.demo.record("Archive"),
        )?;
    let hint = row()
        .items_center()
        .gap(8.0)
        .child(control_label(cx, "Compact"))
        .child(
            Switch::new(s.demo.compact_fabs)
                .label("Compact floating actions")
                .enabled(s.enabled)
                .view_with_state(cx, &s.fab_mode, |s, compact| {
                    s.demo.compact_fabs = compact;
                    s.demo.record(if compact {
                        "Compact actions"
                    } else {
                        "Expanded actions"
                    });
                })?,
        );
    Ok(
        panel(scheme, "05", "Floating action buttons", width, Some(hint)).child(
            row()
                .items_center()
                .gap(16.0)
                .flex_wrap()
                .child(medium)
                .child(small)
                .child(medium_extended)
                .child(large),
        ),
    )
}

fn fab_menu(
    s: &State,
    cx: &mut Cx<State>,
    scheme: &ColorScheme,
    width: f32,
) -> Result<El, RippleError> {
    let trigger = s.toggle.view_with_progress(
        cx,
        s.demo.menu_open,
        |tint, size, progress| {
            let glyph = if progress >= 0.5 {
                &glyphs::CLOSE
            } else {
                &glyphs::CREATE
            };
            icon(glyph, size).color(tint)
        },
        |state, checked| {
            state.demo.menu_open = checked;
            state
                .demo
                .record(if checked { "Menu open" } else { "Menu closed" });
        },
    )?;
    // The toggle has no disabled variant. Keep its visual, but suppress input
    // and focus at the caller boundary along with the menu items below.
    let trigger = if s.enabled {
        trigger
    } else {
        trigger.disabled(true).inert().opacity(0.38)
    };
    let items = [
        FloatingActionButtonMenuItem::new("Favorite")
            .icon(&glyphs::ICONS[0][0])
            .enabled(s.enabled),
        FloatingActionButtonMenuItem::new("Star")
            .icon(&glyphs::ICONS[2][0])
            .enabled(s.enabled),
        FloatingActionButtonMenuItem::new("Share")
            .icon(&glyphs::SHARE)
            .enabled(s.enabled),
    ];
    let menu = s
        .menu
        .view(cx, s.demo.menu_open, trigger, &items, |state, index| {
            state.demo.menu_open = false;
            state.demo.record(format!("Quick action {}", index + 1));
        })?;
    let menu = if s.enabled {
        menu
    } else {
        menu.disabled(true).inert()
    };
    let hint = label(
        "Anchored to the end",
        13.0,
        400.0,
        scheme.on_surface_variant,
    );
    Ok(panel(scheme, "06", "FAB menu", width, Some(hint)).child(
        col()
            .w_full()
            .h(340.0)
            .justify_end()
            .items_end()
            .child(menu),
    ))
}

fn feedback_controls(s: &State, cx: &Cx<State>, loading: bool) -> Result<El, RippleError> {
    let (preview, interactions, mode_state) = if loading {
        (&s.demo.loading, &s.loading_controls, &s.loading_mode)
    } else {
        (&s.demo.wavy, &s.progress_controls, &s.progress_mode)
    };
    let name = if loading { "Loading" } else { "Wavy progress" };
    let decrease = Button::outlined("−10%")
        .enabled(s.enabled && preview.progress > 0.0)
        .view_with_interactions(cx, &interactions[0], move |state| {
            let preview = state.demo.feedback_mut(loading);
            preview.progress = ((preview.progress * 10.0 - 1.0).round() / 10.0).max(0.0);
            let percent = preview.progress * 100.0;
            state.demo.record(format!("{name} {percent:.0}%"));
        })?
        .label(format!("Decrease {name} by 10 percent"));
    let increase = Button::outlined("+10%")
        .enabled(s.enabled && preview.progress < 1.0)
        .view_with_interactions(cx, &interactions[1], move |state| {
            let preview = state.demo.feedback_mut(loading);
            preview.progress = ((preview.progress * 10.0 + 1.0).round() / 10.0).min(1.0);
            let percent = preview.progress * 100.0;
            state.demo.record(format!("{name} {percent:.0}%"));
        })?
        .label(format!("Increase {name} by 10 percent"));
    let mode = Switch::new(preview.indeterminate)
        .label(format!("Indeterminate {name}"))
        .enabled(s.enabled)
        .view_with_state(cx, mode_state, move |state, checked| {
            let preview = state.demo.feedback_mut(loading);
            preview.indeterminate = checked;
            let mode = preview.preview_label();
            state.demo.record(format!("{name} · {mode}"));
        })?;
    Ok(row()
        .w_full()
        .items_center()
        .flex_wrap()
        .gap(6.0)
        .child(decrease)
        .child(increase)
        .child(
            row()
                .items_center()
                .gap(8.0)
                .child(mode)
                .child(control_label(cx, "Indeterminate")),
        ))
}

fn feedback_sample(scheme: &ColorScheme, title: &str, indicator: El) -> El {
    col()
        .items_center()
        .gap(10.0)
        .child(label(title, 13.0, 500.0, scheme.on_surface_variant))
        .child(indicator)
}

fn loading_indicators(
    s: &State,
    cx: &Cx<State>,
    scheme: &ColorScheme,
    width: f32,
) -> Result<El, String> {
    let preview = &s.demo.loading;
    let mut examples = row().w_full().items_center().flex_wrap().gap(24.0);
    for (index, progress, mode) in [
        (0, preview.progress, "Determinate"),
        (1, preview.preview_progress(), preview.preview_label()),
    ] {
        examples = examples
            .child(feedback_sample(
                scheme,
                &format!("Standard · {mode}"),
                s.loading[index]
                    .view(cx, progress)
                    .map_err(demo_error)?
                    .label(format!("Standard loading · {mode}")),
            ))
            .child(feedback_sample(
                scheme,
                &format!("Contained · {mode}"),
                s.contained_loading[index]
                    .view(cx, progress)
                    .map_err(demo_error)?
                    .label(format!("Contained loading · {mode}")),
            ));
    }
    let percent = label(
        format!("{:.0}%", preview.progress * 100.0),
        13.0,
        500.0,
        scheme.on_surface_variant,
    );
    Ok(
        panel(scheme, "07", "Loading indicators", width, Some(percent))
            .child(examples)
            .child(feedback_controls(s, cx, true).map_err(demo_error)?),
    )
}

fn wavy_progress(
    s: &State,
    cx: &Cx<State>,
    scheme: &ColorScheme,
    width: f32,
) -> Result<El, String> {
    let preview = &s.demo.wavy;
    let mut linear = row().w_full().items_center().flex_wrap().gap(24.0);
    let mut circular = row().w_full().items_center().flex_wrap().gap(24.0);
    for (index, progress, mode) in [
        (0, preview.progress, "Determinate"),
        (1, preview.preview_progress(), preview.preview_label()),
    ] {
        linear = linear.child(feedback_sample(
            scheme,
            &format!("Linear · {mode}"),
            s.linear_progress[index]
                .view(cx, progress)
                .map_err(demo_error)?
                .label(format!("Linear progress · {mode}")),
        ));
        circular = circular.child(feedback_sample(
            scheme,
            &format!("Circular · {mode}"),
            s.circular_progress[index]
                .view(cx, progress)
                .map_err(demo_error)?
                .label(format!("Circular progress · {mode}")),
        ));
    }
    let percent = label(
        format!("{:.0}%", preview.progress * 100.0),
        13.0,
        500.0,
        scheme.on_surface_variant,
    );
    Ok(panel(scheme, "08", "Wavy progress", width, Some(percent))
        .child(linear)
        .child(circular)
        .child(feedback_controls(s, cx, false).map_err(demo_error)?))
}

fn status(s: &State, cx: &mut Cx<State>, scheme: &ColorScheme) -> El {
    let message = if !s.enabled {
        "Examples disabled"
    } else if s.demo.count == 0 {
        "Try a control"
    } else {
        &s.demo.last
    };
    let feedback = row()
        .live_region(LiveRegion::Polite)
        .min_w(0.0)
        .shrink()
        .items_center()
        .gap(10.0)
        .child(
            el().min_w(32.0)
                .h(32.0)
                .px(6.0)
                .center()
                .radius(16.0)
                .fill(scheme.secondary_container)
                .child(label(
                    s.demo.count.to_string(),
                    14.0,
                    600.0,
                    scheme.on_secondary_container,
                )),
        )
        .child(label(message, 14.0, 500.0, scheme.on_surface).shrink());
    // Only the feedback changes parents. Keep both controls on the same Rune
    // paths when resizing or changing the system text scale.
    let mut footer = col().key("playground-footer").w_full().h_fit();
    let feedback = if cx.window_size().0 < 560.0 * cx.system_text_scale().max(1.0) {
        footer = footer.child(feedback.px(12.0).py(4.0));
        None
    } else {
        Some(feedback.grow(1.0))
    };
    let bar = FlexibleBottomAppBar::new().view(cx, &s.footer, |cx| {
        let controls = status_controls(s, cx).expect("valid playground controls");
        feedback.into_iter().chain(controls)
    });
    footer.child(bar.key("playground-bar").label("Playground controls"))
}

fn status_controls(s: &State, cx: &Cx<State>) -> Result<[El; 2], RippleError> {
    let toggle = Switch::new(s.enabled)
        .label("Enable examples")
        .view_with_state(cx, &s.enable_examples, |state, enabled| {
            state.enabled = enabled;
            if !enabled {
                state.cancel_selection_input();
            }
        })?;
    let reset = Button::text("Reset").view_with_interactions(cx, &s.reset, |state| {
        state.demo = Examples::default();
        state.enabled = true;
        state.size = 1;
        state.enable_examples.clear();
        state.cancel_selection_input();
        state.inputs = inputs::Controls::new();
        state.trip = trip::Controls::new();
        state.navigation.reset();
        state.trails.reset_inline_sheet();
        state.clear_feedback();
    })?;
    let toggle = row()
        .key("playground-enable")
        .items_center()
        .gap(8.0)
        .mr(8.0)
        .shrink()
        .min_w(0.0)
        .child(toggle)
        .child(control_label(cx, "Enable examples"));
    Ok([toggle, reset.key("playground-reset")])
}

fn gallery(s: &State, cx: &mut Cx<State>) -> Result<El, String> {
    let scheme = &ThemeValues::current(cx).color_scheme;
    let width = cx.window_size().0;
    let half = if width >= 616.0 {
        (width - 12.0) / 2.0
    } else {
        width
    };
    Ok(col()
        .key("demo")
        .w_full()
        .h_fit()
        .gap(12.0)
        .fill(scheme.background)
        .child(buttons(s, cx, scheme, width).map_err(demo_error)?)
        .child(
            row()
                .w_full()
                .gap(12.0)
                .flex_wrap()
                .child(icons(s, cx, scheme, half).map_err(demo_error)?)
                .child(split(s, cx, scheme, half).map_err(demo_error)?),
        )
        .child(groups(s, cx, scheme, width).map_err(demo_error)?)
        .child(
            row()
                .w_full()
                .gap(12.0)
                .flex_wrap()
                .child(fabs(s, cx, scheme, half).map_err(demo_error)?)
                .child(fab_menu(s, cx, scheme, half).map_err(demo_error)?),
        )
        .child(loading_indicators(s, cx, scheme, width)?)
        .child(wavy_progress(s, cx, scheme, width)?)
        .child(lists::view(s, cx, scheme, width).map_err(demo_error)?)
        .child(map::view(s, cx, scheme, width, half).map_err(demo_error)?)
        .child(menus::view(s, cx, scheme, width).map_err(demo_error)?)
        .child(navigation::bar(s, cx, scheme, width).map_err(demo_error)?)
        .child(navigation::rail(s, cx, scheme, width).map_err(demo_error)?)
        .child(trails::app_bars(s, cx, scheme, width)?)
        .child(trails::sheets(s, cx, scheme, width)?)
        .child(inputs::fields(s, cx, scheme, width)?)
        .child(inputs::search(s, cx, scheme, width))
        .child(trip::toggles(s, cx, scheme, width).map_err(demo_error)?)
        .child(trip::chips(s, cx, scheme, width).map_err(demo_error)?)
        .child(trip::toolbar(s, cx, scheme, width).map_err(demo_error)?)
        .child(trip::distance(s, cx, scheme, width).map_err(demo_error)?)
        .child(trip::time(s, cx, scheme, width).map_err(demo_error)?)
        .child(trip::refresh(s, cx, scheme, width)?)
        .child(extended::column_charts(s, cx, scheme)?)
        .child(extended::trend_chart(s, cx, scheme)?)
        .child(extended::intensity_grid(s, cx, scheme)?)
        .child(extended::capacity_indicator(s, cx, scheme)?))
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let dark = s.host_dark.unwrap_or_else(|| cx.system_dark());
    let theme = if dark { &s.dark } else { &s.light };
    MaterialExpressiveTheme::provide(theme, &s.scope, cx, |cx| {
        let content = gallery(s, cx).expect("valid component gallery geometry");
        let scheme = &ThemeValues::current(cx).color_scheme;
        let viewport = s
            .viewport
            .view(cx, content)
            .scroll_mouse_drag(true)
            .key("playground")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .role("region")
            .label("Component examples")
            .focusable(true)
            .keyboard_focus_only()
            .scroll_margin(8.0);
        // Keep menus and both modal surfaces outside the scrolling gallery and
        // above the persistent bottom app bar.
        let mut root = col()
            .overlay_target(rune_expressive::AppBarMenuState::OVERLAY_TARGET)
            .w_full()
            .h_full()
            .fill(scheme.background)
            .child(viewport)
            .child(status(s, cx, scheme))
            .child(
                navigation::modal(s, cx)
                    .expect("valid modal rail geometry")
                    .absolute(0.0, 0.0),
            );
        if let Some(sheet) = trails::modal(s, cx).expect("valid modal sheet") {
            root = root.child(sheet);
        }
        let root = menus::with_popups(s, cx, root).expect("valid route menu geometry");
        let root = root.children(extended::range_menu(s, cx).expect("valid activity range menu"));
        inputs::overlays(s, cx, root).expect("valid field menu geometry")
    })
}

fn spec() -> AppSpec<State> {
    AppSpec {
        poll: Some(|state, _, tx| {
            state
                .poll(tx)
                .expect("component interactions and feedback motion")
        }),
        ..AppSpec::new("Rune Expressive", (820.0, 540.0), State::new, view)
    }
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub struct Playground(rune::AppHandle<State>);

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
impl Playground {
    // Rune's system appearance follows the OS. The documentation can also
    // override it, including before the canvas presents its first frame.
    #[wasm_bindgen(constructor)]
    pub fn new(host_dark: Option<bool>) -> Result<Self, wasm_bindgen::JsValue> {
        let app = spec()
            .with_init(move || State {
                host_dark,
                ..State::new()
            })
            .canvas_id("rune-expressive-demo");
        let handle = app.handle();
        app.try_run().map_err(wasm_bindgen::JsValue::from)?;
        Ok(Self(handle))
    }

    pub fn set_dark(&self, dark: bool) {
        self.0.update(move |state, tx| {
            // Swap foregrounds and backgrounds together, even during a gesture.
            tx.instant();
            state.host_dark = Some(dark);
        });
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn start() {
    rune::run(spec());
}
