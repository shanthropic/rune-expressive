use rune::{Cx, El, Tx, row};
use rune_expressive::extended::{
    CapacityIndicator, CapacityIndicatorLayout, CapacityIndicatorState, CapacitySegment,
};
use rune_expressive::{
    Button, ButtonInteractions, ColorScheme, MeasurementToken, Switch, SwitchState,
};

use super::{grouped, section};
use crate::{State, control_label, demo_error};

#[derive(Default)]
pub(crate) struct CapacitySelection {
    grid: bool,
    summarized: bool,
}

pub(crate) struct CapacityControls {
    usage: CapacityIndicatorState,
    layout: SwitchState,
    summarize: ButtonInteractions,
    segments: [[CapacitySegment; 3]; 2],
}

impl CapacityControls {
    pub(crate) fn new() -> Self {
        Self {
            usage: CapacityIndicatorState::new(),
            layout: SwitchState::default(),
            summarize: ButtonInteractions::new(),
            segments: [64_000, 16_000].map(|history| {
                [
                    CapacitySegment::new("history", "History", history),
                    CapacitySegment::new("sources", "Sources", 24_000),
                    CapacitySegment::new("instructions", "Instructions", 8_000),
                ]
            }),
        }
    }

    pub(crate) fn poll(&self, tx: &mut Tx) -> Result<bool, String> {
        let mut changed = self.usage.poll(tx).map_err(demo_error)?;
        changed |= self.layout.poll(tx).map_err(demo_error)?;
        changed |= self.summarize.poll_button(tx).map_err(demo_error)?;
        Ok(changed)
    }

    pub(crate) fn clear(&self) {
        self.usage.clear();
        self.layout.clear();
        self.summarize.clear();
    }
}

pub(crate) fn view(s: &State, cx: &mut Cx<State>, scheme: &ColorScheme) -> Result<El, String> {
    let controls = &s.capacity;
    let selected = &s.demo.capacity;
    let switch = Switch::new(selected.grid)
        .label("Show capacity as a grid")
        .enabled(s.enabled)
        .view_with_state(cx, &controls.layout, |s, grid| {
            s.demo.capacity.grid = grid;
            s.demo.record(if grid {
                "Grid capacity"
            } else {
                "Linear capacity"
            });
        })
        .map_err(demo_error)?;
    let toggle = row()
        .items_center()
        .gap(MeasurementToken::Space100.dp())
        .child(control_label(cx, "Grid"))
        .child(switch);
    let action = Button::filled_tonal(if selected.summarized {
        "Undo"
    } else {
        "Summarize"
    })
    .enabled(s.enabled)
    .view_with_interactions(cx, &controls.summarize, |s| {
        let summarized = !s.demo.capacity.summarized;
        s.demo.capacity.summarized = summarized;
        s.demo.record(if summarized {
            "History summarized"
        } else {
            "History restored"
        });
    })
    .map_err(demo_error)?;
    let layout = if selected.grid {
        CapacityIndicatorLayout::Grid
    } else {
        CapacityIndicatorLayout::Linear
    };
    let segments = &controls.segments[usize::from(selected.summarized)];
    let usage = CapacityIndicator::new(128_000, segments)
        .title("Writing context")
        .unit("tokens")
        .format_value(grouped)
        .layout(layout)
        .enabled(s.enabled)
        .header_action(action)
        .view_with_state(cx, &controls.usage)
        .map_err(demo_error)?;
    Ok(section(scheme, "29", "Capacity indicator", Some(toggle)).child(usage))
}
