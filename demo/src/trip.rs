use rune::{Cx, El, Tx, row};
use rune_expressive::{
    ButtonInteractions, ChipState, ColorScheme, ElevatedFilterChip, FilterChip, InputChip,
    RippleError, ToggleButton, VerticalButtonGroup,
};

use super::{State, demo_error, glyphs, panel};

pub(super) struct Controls {
    choices: VerticalButtonGroup,
    pace: usize,
    saved: bool,
    save: ButtonInteractions,
    chips: [ChipState; 3],
    filters: [bool; 3],
}

impl Controls {
    pub fn new() -> Self {
        Self {
            choices: VerticalButtonGroup::new(),
            pace: 0,
            saved: false,
            save: Default::default(),
            chips: Default::default(),
            filters: [true, false, true],
        }
    }

    pub fn poll(&mut self, tx: &mut Tx) -> Result<bool, String> {
        let mut changed = self.choices.poll(tx).map_err(demo_error)?;
        changed |= self.save.poll_button(tx).map_err(demo_error)?;
        changed |= ChipState::poll_all(&self.chips, tx).map_err(demo_error)?;
        Ok(changed)
    }

    pub fn cancel(&mut self) {
        self.choices.clear();
        self.save.clear();
        for chip in &self.chips {
            chip.clear();
        }
    }
}

fn save(s: &mut State, saved: bool) {
    s.trip.saved = saved;
    s.demo
        .record(if saved { "Trip saved" } else { "Trip removed" });
}

pub(super) fn toggles(
    s: &State,
    cx: &Cx<State>,
    colors: &ColorScheme,
    width: f32,
) -> Result<El, RippleError> {
    let trip = &s.trip;
    let save = ToggleButton::new("Save trip", trip.saved)
        .enabled(s.enabled)
        .view_with_interactions(cx, &trip.save, save)?;
    let options = ["Easy", "Steady", "Brisk"];
    let pace = trip.choices.view(
        cx,
        "Trip pace",
        trip.pace,
        options.len(),
        |index, checked| {
            ToggleButton::filled_tonal(options[index], checked)
                .width(124.0)
                .enabled(s.enabled)
        },
        move |s, index| {
            s.trip.pace = index;
            s.demo.record(format!("{} pace", options[index]));
        },
    )?;
    Ok(panel(colors, "20", "Toggle buttons", width, None).child(
        row()
            .flex_wrap()
            .items_center()
            .gap(16.0)
            .child(pace)
            .child(save),
    ))
}
pub(super) fn chips(
    s: &State,
    cx: &Cx<State>,
    colors: &ColorScheme,
    width: f32,
) -> Result<El, RippleError> {
    let toggle = |i: usize, name: &'static str| {
        move |s: &mut State| {
            s.trip.filters[i] = !s.trip.filters[i];
            s.demo.record(format!(
                "{name} {}",
                if s.trip.filters[i] { "on" } else { "off" }
            ));
        }
    };
    let [near, open, camp] = s.trip.filters;
    let mut nearby = FilterChip::new("Nearby", near).enabled(s.enabled);
    if near {
        nearby = nearby.leading_icon(&glyphs::CHECK);
    }
    let mut available = ElevatedFilterChip::new("Open", open).enabled(s.enabled);
    if open {
        available = available.leading_icon(&glyphs::CHECK);
    }
    let chips = &s.trip.chips;
    let strip = row()
        .items_center()
        .gap(8.0)
        .flex_wrap()
        .child(nearby.view_with_state(cx, &chips[0], toggle(0, "Nearby"))?)
        .child(available.view_with_state(cx, &chips[1], toggle(1, "Open"))?)
        .child(
            InputChip::new("Camping", camp)
                .leading_icon(&glyphs::CAMP)
                .enabled(s.enabled)
                .view_with_state(cx, &chips[2], toggle(2, "Camping"))?,
        );
    Ok(panel(colors, "21", "Chips", width, None).child(strip))
}
