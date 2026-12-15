#![forbid(unsafe_code)]

mod glyphs;
#[cfg(target_arch = "wasm32")]
mod mouse_pan;

use rune::{AppSpec, Color, Cx, El, LiveRegion, Provided, TextStyle, Tx, col, el, icon, row, text};
use rune_expressive::{
    Button, ButtonColors, ButtonGroup, ButtonGroupItem, ButtonInteractions, ButtonSize,
    ButtonStyle, ColorScheme, IconButton, IconButtonStyle, IconButtonWidthOption,
    MaterialExpressiveTheme, RippleError, ScrollViewport, SplitButtonAction, SplitButtonLayout,
    ThemeScope, ThemeValues,
};

const SIZES: [&str; 5] = ["XS", "S", "M", "L", "XL"];
const PERIODS: [&str; 3] = ["Day", "Week", "Month"];

#[derive(Default)]
struct Examples {
    icons: [bool; 4],
    playing: bool,
    shuffle: bool,
    period: usize,
    offset: i32,
    count: u32,
    last: String,
}

impl Examples {
    fn record(&mut self, action: impl Into<String>) {
        self.count += 1;
        self.last = action.into();
    }
}

struct State {
    theme: Provided<MaterialExpressiveTheme>,
    scope: ThemeScope,
    viewport: ScrollViewport,
    #[cfg(target_arch = "wasm32")]
    mouse_pan: rune_expressive::MousePan,
    sizes: ButtonGroup,
    periods: ButtonGroup,
    navigation: ButtonGroup,
    buttons: [ButtonInteractions; 5],
    icons: [ButtonInteractions; 4],
    split: [ButtonInteractions; 2],
    tools: [ButtonInteractions; 2],
    size: usize,
    enabled: bool,
    demo: Examples,
}

impl State {
    fn new() -> Self {
        let scheme = ColorScheme {
            primary: rune::color::hex("#5840bf").unwrap(),
            secondary_container: rune::color::hex("#e9e3ff").unwrap(),
            on_secondary_container: rune::color::hex("#392779").unwrap(),
            background: rune::color::hex("#f5f3fa").unwrap(),
            ..ColorScheme::expressive_light()
        };
        Self {
            theme: Provided::new(MaterialExpressiveTheme::default().with_color_scheme(scheme)),
            scope: ThemeScope::new(),
            viewport: ScrollViewport::new(),
            #[cfg(target_arch = "wasm32")]
            mouse_pan: rune_expressive::MousePan::new(),
            sizes: ButtonGroup::connected(),
            periods: ButtonGroup::connected(),
            navigation: ButtonGroup::new(),
            buttons: Default::default(),
            icons: Default::default(),
            split: Default::default(),
            tools: Default::default(),
            size: 1,
            enabled: true,
            demo: Examples::default(),
        }
    }

    fn poll(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        let mut changed = false;
        for actions in [&self.buttons[..], &self.icons, &self.split, &self.tools] {
            changed |= ButtonInteractions::poll_all(actions, tx)?;
        }
        for group in [&self.sizes, &self.periods, &self.navigation] {
            changed |= group.poll(tx)?;
        }
        Ok(changed)
    }
}

fn label(value: impl Into<String>, size: f32, weight: f32, color: Color) -> El {
    text(value.into())
        .font(TextStyle::new(size, weight))
        .color(color)
}

fn panel(scheme: &ColorScheme, number: &str, title: &str, width: f32, header: Option<El>) -> El {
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
    col()
        .w(width)
        .h_fit()
        .px(18.0)
        .py(16.0)
        .radius(24.0)
        .gap(12.0)
        .fill(scheme.surface_container_lowest)
        .child(top)
}

fn buttons(
    s: &State,
    cx: &mut Cx<State>,
    scheme: &ColorScheme,
    width: f32,
) -> Result<El, RippleError> {
    let sizes = std::array::from_fn::<_, 5, _>(|i| ButtonGroupItem::new(50.0).checked(i == s.size));
    let picker = s.sizes.view(cx, &sizes, |cx, slot| {
        let i = slot.index;
        let button = Button::filled(SIZES[i]);
        slot.button(cx, button.size(ButtonSize::ExtraSmall), move |state| {
            state.size = i
        })
    })?;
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
        let action = IconButton::new(name)
            .style(style)
            .width(option)
            .enabled(s.enabled)
            .view_with_interactions(
                cx,
                &s.icons[i],
                |tint, size| icon(&glyphs::ICONS[i][usize::from(active)], size).color(tint),
                move |state| {
                    state.demo.icons[i] = !state.demo.icons[i];
                    state.demo.record(format!(
                        "{name} {}",
                        if state.demo.icons[i] { "on" } else { "off" }
                    ));
                },
            )?
            .checked(active);
        actions = actions.child(action);
    }
    Ok(panel(scheme, "02", "Icon buttons", width, None).child(actions))
}

fn split(s: &State, cx: &Cx<State>, scheme: &ColorScheme, width: f32) -> Result<El, RippleError> {
    let tint = ButtonColors::for_style(ButtonStyle::Filled, scheme)
        .resolve(s.enabled)
        .1;
    let action = if s.demo.playing {
        "Pause mix"
    } else {
        "Play mix"
    };
    let leading = SplitButtonAction::new(action).enabled(s.enabled).content(
        row()
            .items_center()
            .gap(6.0)
            .child(
                icon(
                    if s.demo.playing {
                        &glyphs::PAUSE
                    } else {
                        &glyphs::PLAY
                    },
                    18.0,
                )
                .color(tint),
            )
            .child(label(action, 14.0, 500.0, tint)),
    );
    let trailing = SplitButtonAction::new("Shuffle")
        .enabled(s.enabled)
        .content(icon(&glyphs::SHUFFLE, 22.0).color(tint));
    let control = SplitButtonLayout::new(leading, trailing)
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
    Ok(panel(scheme, "03", "Split button", width, None).child(
        row()
            .items_center()
            .gap(12.0)
            .flex_wrap()
            .child(control)
            .child(label(
                shuffle_label(s.demo.shuffle),
                13.0,
                500.0,
                scheme.on_surface_variant,
            )),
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
    let periods = std::array::from_fn::<_, 3, _>(|i| {
        ButtonGroupItem::new(member).checked(s.demo.period == i)
    });
    let connected = s.periods.view(cx, &periods, |cx, slot| {
        let i = slot.index;
        let button = Button::filled(PERIODS[i]);
        slot.button(cx, button.enabled(s.enabled), move |state| {
            state.demo.period = i;
            state.demo.offset = 0;
            state.demo.record(format!("{} selected", PERIODS[i]));
        })
    })?;
    let standard = s
        .navigation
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

fn status(s: &State, cx: &Cx<State>, scheme: &ColorScheme) -> Result<El, RippleError> {
    let message = if !s.enabled {
        "Examples disabled"
    } else if s.demo.count == 0 {
        "Try a button"
    } else {
        &s.demo.last
    };
    let feedback = row()
        .live_region(LiveRegion::Polite)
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
    let toggle = Button::outlined(if s.enabled { "Disable" } else { "Enable" })
        .view_with_interactions(cx, &s.tools[0], |state| state.enabled = !state.enabled)?;
    let reset = Button::text("Reset").view_with_interactions(cx, &s.tools[1], |state| {
        state.demo = Examples::default();
        state.enabled = true;
        state.size = 1;
    })?;
    // Keep the focused action in place when a longer status replaces a short one.
    let footer = if cx.window_size().0 < 400.0 {
        col().items_start()
    } else {
        row().items_center().justify_between().flex_wrap()
    };
    Ok(footer
        .w_full()
        .px(6.0)
        .pb(8.0)
        .gap(6.0)
        .child(feedback)
        .child(row().items_center().gap(4.0).child(toggle).child(reset)))
}

fn gallery(s: &State, cx: &mut Cx<State>) -> Result<El, RippleError> {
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
        .child(buttons(s, cx, scheme, width)?)
        .child(
            row()
                .w_full()
                .gap(12.0)
                .flex_wrap()
                .child(icons(s, cx, scheme, half)?)
                .child(split(s, cx, scheme, half)?),
        )
        .child(groups(s, cx, scheme, width)?)
        .child(status(s, cx, scheme)?))
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    MaterialExpressiveTheme::provide(&s.theme, &s.scope, cx, |cx| {
        let content = gallery(s, cx).expect("valid button gallery geometry");
        let viewport = s.viewport.view(cx, content);
        #[cfg(target_arch = "wasm32")]
        let viewport = s.mouse_pan.bind(viewport);
        viewport
            .key("playground")
            .w_full()
            .h_full()
            .fill(ThemeValues::current(cx).color_scheme.background)
            .role("region")
            .label("Button examples")
            .focusable(true)
            .keyboard_focus_only()
            .scroll_margin(8.0)
    })
}

fn spec() -> AppSpec<State> {
    AppSpec {
        poll: Some(|state, _, tx| state.poll(tx).expect("button interactions")),
        ..AppSpec::new("Rune Expressive", (820.0, 540.0), State::new, view)
    }
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() -> Result<(), wasm_bindgen::JsValue> {
    const CANVAS: &str = "rune-expressive-demo";
    let state = State::new();
    mouse_pan::install(CANVAS, state.mouse_pan.clone());
    rune::App::new(spec())
        .init(move || state)
        .canvas_id(CANVAS)
        .try_run()
        .map_err(wasm_bindgen::JsValue::from)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn start() {
    rune::run(spec());
}
