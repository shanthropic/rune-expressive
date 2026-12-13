#![forbid(unsafe_code)]

use rune_expressive::{
    Button, ButtonColors, ButtonInteractions, ButtonSize, ButtonStyle, ColorScheme,
    MaterialExpressiveTheme, RippleAlpha, RippleConfiguration, RippleParameters,
    RippleThemeConfiguration, ThemeScope, Typography,
};
use rune::{AppSpec, Cx, El, Provided, Tx, col, el, row, text};

struct State {
    theme: Provided<MaterialExpressiveTheme>,
    scope: ThemeScope,
    interactions: [ButtonInteractions; 5],
    selected: usize,
    enabled: bool,
    message: &'static str,
}

impl State {
    fn new() -> Self {
        Self {
            theme: Provided::new(
                MaterialExpressiveTheme::default()
                    .with_color_scheme(ColorScheme::light())
                    .with_typography(Typography::default()),
            ),
            scope: ThemeScope::new(),
            interactions: std::array::from_fn(|_| ButtonInteractions::new()),
            selected: 0,
            enabled: true,
            message: "Ready to explore the button family",
        }
    }
}

fn poll(s: &mut State, _: f64, tx: &mut Tx) -> bool {
    ButtonInteractions::poll_all(&s.interactions, tx).unwrap_or(false)
}

fn button(
    cx: &Cx<State>,
    s: &State,
    style: ButtonStyle,
    label: &'static str,
    index: usize,
) -> El {
    let interactions = &s.interactions[index];
    let scheme = ColorScheme::light();
    let (_, foreground) = ButtonColors::for_style(style, &scheme).resolve(s.enabled);
    // Demo-only: strengthen the pressed alpha so the ripple reads clearly on screen.
    let config = s.enabled.then(|| {
        RippleParameters::default().resolve(
            RippleThemeConfiguration::current(cx),
            Some(RippleConfiguration {
                ripple_alpha: Some(RippleAlpha {
                    pressed: 0.20,
                    ..RippleAlpha::default()
                }),
                ..RippleConfiguration::default()
            }),
            foreground,
            &scheme,
        )
    });
    // Medium expressive buttons are 56dp tall; width follows the label + padding.
    let width = (48.0 + label.len() as f32 * 10.0).max(ButtonSize::Medium.minimum_width_dp());
    let layout = ButtonSize::Medium.ripple_layout([width, ButtonSize::Medium.height_dp()]);
    let _ = interactions.sync(cx, config.flatten(), layout);
    Button::new(label)
        .style(style)
        .size(ButtonSize::Medium)
        .enabled(s.enabled)
        .view_with_interactions(cx, interactions, move |state: &mut State| {
            state.selected = index;
            state.message = label;
        })
        .expect("button interaction setup")
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    MaterialExpressiveTheme::provide(&s.theme, &s.scope, cx, |cx| {
        let scheme = ColorScheme::light();
        let title = text("Material 3 Expressive")
            .font(rune::TextStyle::new(28.0, 700.0))
            .color(scheme.on_surface);
        let subtitle = text("A Rune-native button playground — press a button to see its ripple")
            .font(rune::TextStyle::new(15.0, 400.0))
            .color(scheme.on_surface_variant);
        let selected = text(s.message)
            .font(rune::TextStyle::new(14.0, 500.0))
            .color(scheme.on_surface);
        let toggle = el()
            .role("switch")
            .label("Enable buttons")
            .checked(s.enabled)
            .focusable(true)
            .size(180.0, 48.0)
            .center()
            .fill(if s.enabled {
                scheme.primary
            } else {
                scheme.surface_variant
            })
            .radius(24.0)
            .child(
                text(if s.enabled {
                    "Buttons enabled"
                } else {
                    "Buttons disabled"
                })
                .color(if s.enabled {
                    scheme.on_primary
                } else {
                    scheme.on_surface_variant
                }),
            )
            .on_press(|state: &mut State| state.enabled = !state.enabled);

        col()
            .key("demo")
            .w_full()
            .h_full()
            .padding(32.0)
            .gap(20.0)
            .fill(scheme.background)
            .child(title)
            .child(subtitle)
            .child(
                row()
                    .gap(12.0)
                    .flex_wrap()
                    .child(button(cx, s, ButtonStyle::Filled, "Filled", 0))
                    .child(button(cx, s, ButtonStyle::FilledTonal, "Tonal", 1))
                    .child(button(cx, s, ButtonStyle::Elevated, "Elevated", 2))
                    .child(button(cx, s, ButtonStyle::Outlined, "Outlined", 3))
                    .child(button(cx, s, ButtonStyle::Text, "Text", 4)),
            )
            .child(
                el()
                    .key("status")
                    .w_full()
                    .padding(20.0)
                    .radius(20.0)
                    .fill(scheme.surface_container_low)
                    .child(selected),
            )
            .child(toggle)
    })
}

fn spec() -> AppSpec<State> {
    AppSpec {
        poll: Some(poll),
        ..AppSpec::new("Rune Expressive", (760.0, 460.0), State::new, view)
    }
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen(start))]
pub fn start() {
    #[cfg(target_arch = "wasm32")]
    {
        if let Err(error) = rune::App::new(spec())
            .canvas_id("rune-expressive-demo")
            .fit_content_height()
            .try_run()
        {
            web_sys_log(&format!("{error}"));
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    rune::run(spec());
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console, js_name = error)]
    fn web_sys_log(message: &str);
}
