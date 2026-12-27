use rune::{Cx, El, Tx, col, icon, row};
use rune_expressive::{
    ColorScheme, HorizontalDivider, RadioButton, RadioButtonState, RippleError, Switch,
    SwitchState, ThemeValues, VerticalDivider, text_with_style,
};

use super::{State, control_label, glyphs, panel};

const STYLES: [&str; 4] = ["Terrain", "Street", "Satellite", "Night"];
const LAYERS: [(&str, bool); 4] = [
    ("Trails", false),
    ("Bike routes", false),
    ("Viewpoints", true),
    ("Campsites", true),
];

pub(super) struct Settings {
    style: usize,
    layers: [bool; LAYERS.len()],
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            style: 0,
            layers: [true, false, true, false],
        }
    }
}

impl Settings {
    pub(super) fn styles(&self) -> impl Iterator<Item = (usize, &'static str, bool)> {
        STYLES
            .into_iter()
            .enumerate()
            .map(|(i, name)| (i, name, self.style == i))
    }
}

pub(super) fn select_style(s: &mut State, i: usize) {
    s.demo.map.style = i;
    s.demo.record(format!("{} map", STYLES[i]));
}

#[derive(Default)]
pub(super) struct Controls {
    styles: [RadioButtonState; STYLES.len()],
    layers: [SwitchState; LAYERS.len()],
}

impl Controls {
    pub(super) fn poll(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        let mut changed = false;
        for radio in &self.styles {
            changed |= radio.poll(tx)?;
        }
        for switch in &self.layers {
            changed |= switch.poll(tx)?;
        }
        Ok(changed)
    }

    pub(super) fn clear_switches(&self) {
        for switch in &self.layers {
            switch.clear();
        }
    }
}

fn caption(cx: &Cx<State>, name: &str) -> El {
    let theme = ThemeValues::current(cx);
    text_with_style(cx, name, theme.typography.label_large, Default::default())
        .expect("gallery theme")
        .expect("valid map caption")
        .color(theme.color_scheme.on_surface_variant)
}

fn styles(s: &State, cx: &Cx<State>) -> Result<El, RippleError> {
    let mut group = col()
        .w_full()
        .h_fit()
        .role("radiogroup")
        .label("Map style")
        .focus_group()
        .focus_follows();
    for (i, name, selected) in s.demo.map.styles() {
        let radio = RadioButton::new(selected)
            .enabled(s.enabled)
            .label(name)
            .view_with_state(cx, &s.map.styles[i], move |s| select_style(s, i))?;
        group = group.child(
            row()
                .items_center()
                .child(radio)
                .child(control_label(cx, name)),
        );
    }
    Ok(group)
}

fn layers(s: &State, cx: &Cx<State>) -> Result<El, RippleError> {
    let mut group = col().w_full().h_fit().role("group").label("Map layers");
    for (i, (name, with_icon)) in LAYERS.into_iter().enumerate() {
        let checked = s.demo.map.layers[i];
        let mut switch = Switch::new(checked).enabled(s.enabled).label(name);
        if with_icon {
            let glyph = if checked {
                &glyphs::CHECK
            } else {
                &glyphs::CLOSE
            };
            switch = switch.thumb_content(move |color, size| icon(glyph, size).color(color));
        }
        let control = switch.view_with_state(cx, &s.map.layers[i], move |s, checked| {
            s.demo.map.layers[i] = checked;
            s.demo
                .record(format!("{name} {}", if checked { "on" } else { "off" }));
        })?;
        group = group.child(
            row()
                .w_full()
                .items_center()
                .justify_between()
                .child(control_label(cx, name))
                .child(control),
        );
    }
    Ok(group)
}

fn summary(settings: &Settings, cx: &Cx<State>) -> El {
    let theme = ThemeValues::current(cx);
    let stat = |title: &str, value: &str| {
        let value = text_with_style(cx, value, theme.typography.title_medium, Default::default())
            .expect("gallery theme")
            .expect("valid map summary")
            .color(theme.color_scheme.primary);
        col()
            .grow(1.0)
            .center()
            .gap(4.0)
            .child(caption(cx, title))
            .child(value)
    };
    let visible = settings.layers.iter().filter(|&&active| active).count();
    row()
        .w_full()
        .h(56.0 * cx.system_text_scale().max(1.0))
        .items_center()
        .child(stat("Map style", STYLES[settings.style]))
        .child(VerticalDivider::new().view(cx))
        .child(stat(
            "Layers visible",
            &format!("{visible} of {}", LAYERS.len()),
        ))
}

pub(super) fn view(
    s: &State,
    cx: &Cx<State>,
    scheme: &ColorScheme,
    width: f32,
    half: f32,
) -> Result<El, RippleError> {
    let radios = panel(
        scheme,
        "10",
        "Radio buttons",
        half,
        Some(caption(cx, "Map style")),
    )
    .child(styles(s, cx)?);
    let switches = panel(
        scheme,
        "11",
        "Switches",
        half,
        Some(caption(cx, "Map layers")),
    )
    .child(layers(s, cx)?);
    let dividers = panel(
        scheme,
        "12",
        "Dividers",
        width,
        Some(caption(cx, "Map summary")),
    )
    .child(HorizontalDivider::new().view(cx))
    .child(summary(&s.demo.map, cx));
    Ok(col()
        .w_full()
        .h_fit()
        .gap(12.0)
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(12.0)
                .child(radios)
                .child(switches),
        )
        .child(dividers))
}
