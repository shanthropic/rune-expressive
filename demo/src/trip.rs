use rune::{Cx, El, Tx, row};
use rune_expressive::{
    ButtonInteractions, ColorScheme, RippleError, ToggleButton, VerticalButtonGroup,
};

use super::{State, demo_error, panel};

pub(super) struct Controls {
    choices: VerticalButtonGroup,
    pace: usize,
    saved: bool,
    save: ButtonInteractions,
}

impl Controls {
    pub fn new() -> Self {
        Self {
            choices: VerticalButtonGroup::new(),
            pace: 0,
            saved: false,
            save: Default::default(),
        }
    }

    pub fn poll(&mut self, tx: &mut Tx) -> Result<bool, String> {
        let mut changed = self.choices.poll(tx).map_err(demo_error)?;
        changed |= self.save.poll_button(tx).map_err(demo_error)?;
        Ok(changed)
    }

    pub fn cancel(&mut self) {
        self.choices.clear();
        self.save.clear();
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
