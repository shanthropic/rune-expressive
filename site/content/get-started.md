# Get started

Run a desktop app with one button that counts presses.

## Create the app

With Rust 1.99.1, create an app. Cargo fetches [Rune Expressive from GitHub](https://github.com/shanthropic/rune-expressive); no local checkout is needed.

```sh
cargo new --bin hello-rune --edition 2024
cd hello-rune
```

## Cargo.toml

Replace `hello-rune/Cargo.toml` with this manifest. Keep Rune on the same Git source and revision throughout the dependency graph. No dependency patches are required.

```toml
{{manifest}}
```

The default build includes all [Material components](/components/). The optional [Extended catalog](/extended/) shares the same foundations.

## src/main.rs

Keep the theme scope and press state across frames. The poll hook updates the button while it moves.

```rust
use rune::{AppSpec, Cx, El, Provided, el};
use rune_expressive::{Button, ButtonInteractions, MaterialExpressiveTheme, ThemeScope};

struct State {
    theme: Provided<MaterialExpressiveTheme>,
    scope: ThemeScope,
    press: ButtonInteractions,
    count: u32,
}

fn init() -> State {
    State {
        theme: Provided::new(MaterialExpressiveTheme::default()),
        scope: ThemeScope::new(),
        press: ButtonInteractions::new(),
        count: 0,
    }
}

fn view(state: &State, cx: &mut Cx<State>) -> El {
    MaterialExpressiveTheme::provide(&state.theme, &state.scope, cx, |cx| {
        let button = Button::filled(format!("Count {}", state.count))
            .view_with_interactions(cx, &state.press, |s| s.count += 1)
            .expect("button layout");
        el().w_full().h_full().center().child(button)
    })
}

fn main() {
    rune::run(AppSpec::<State> {
        poll: Some(|s, _, tx| {
            s.press.poll_button(tx).expect("button motion")
        }),
        ..AppSpec::new("Hello Rune", (480.0, 400.0), init, view)
    });
}
```

## Run

```sh
cargo tree -i rune
cargo run
```

Check for one Rune source at `{{revision}}`. Press **Count 0** to see **Count 1**. Next, try [button styles](/components/buttons/) or [change the theme](/foundations/#theme).
