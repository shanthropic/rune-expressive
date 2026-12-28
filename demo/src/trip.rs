use std::time::Duration;

use rune::{Cx, El, ScrollSpec, Tx, col, icon, row};
use rune_expressive::{
    AppBarMenuState, AppBarRow, Button, ButtonInteractions, ChipState, ColorScheme,
    ElevatedFilterChip, FilterChip, FloatingToolbarState, HorizontalFloatingToolbar, InputChip,
    PullToRefreshBox, PullToRefreshState, RippleError, ScrollField, ScrollFieldDefaults,
    ScrollFieldState, TimeInput, TimePicker, TimePickerDisplayMode, TimePickerLayoutType,
    TimePickerState, TimeScroll, ToggleButton, VerticalButtonGroup,
};

use super::{PANEL_INSET, State, control_label, demo_error, glyphs, panel};

pub(super) struct Controls {
    choices: VerticalButtonGroup,
    pace: usize,
    saved: bool,
    save: ButtonInteractions,
    chips: [ChipState; 3],
    filters: [bool; 3],
    toolbar: FloatingToolbarState,
    actions: AppBarMenuState,
    compact: bool,
    distance: ScrollFieldState,
    clock: TimePickerState,
    mode: TimePickerDisplayMode,
    mode_button: ButtonInteractions,
    pull: PullToRefreshState,
    refresh_button: ButtonInteractions,
    refresh_started: Option<f64>,
    updates: usize,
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
            toolbar: FloatingToolbarState::new(),
            actions: AppBarMenuState::new(),
            compact: false,
            distance: ScrollFieldState::new(50, 14),
            clock: TimePickerState::new(9, 30, true),
            mode: TimePickerDisplayMode::Scroll,
            mode_button: Default::default(),
            pull: PullToRefreshState::new(),
            refresh_button: Default::default(),
            refresh_started: None,
            updates: 0,
        }
    }

    pub fn poll(&mut self, feedback: &mut String, tx: &mut Tx) -> Result<bool, String> {
        let mut changed = self.choices.poll(tx).map_err(demo_error)?;
        changed |= ChipState::poll_all(&self.chips, tx).map_err(demo_error)?;
        changed |= self.toolbar.poll(tx).map_err(demo_error)?;
        changed |= self.actions.poll(tx).map_err(demo_error)?;
        changed |= self.distance.poll(tx).map_err(demo_error)?;
        changed |= self.clock.poll(tx).map_err(demo_error)?;
        changed |= self.pull.poll(tx).map_err(demo_error)?;
        for action in [&self.save, &self.mode_button, &self.refresh_button] {
            changed |= action.poll_button(tx).map_err(demo_error)?;
        }
        if let Some(start) = self.refresh_started {
            // Simulate a short fetch without storing or sending any user input.
            if tx.clock() - start >= 1.0 {
                self.refresh_started = None;
                self.updates += 1;
                *feedback = format!("Trail conditions updated · {}", self.updates);
                changed = true;
            } else {
                tx.wake_after(Duration::from_millis(100));
            }
        }
        Ok(changed)
    }

    pub fn cancel(&mut self, feedback: &mut String) {
        self.choices.clear();
        self.save.clear();
        for chip in &self.chips {
            chip.clear();
        }
        self.toolbar.clear();
        self.actions.clear();
        self.distance.clear();
        self.clock.clear();
        self.mode_button.clear();
        self.pull.clear();
        self.refresh_button.clear();
        if self.refresh_started.take().is_some() && feedback == "Refreshing trail conditions" {
            *feedback = "Refresh canceled".into();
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

pub(super) fn toolbar(
    s: &State,
    cx: &mut Cx<State>,
    colors: &ColorScheme,
    width: f32,
) -> Result<El, RippleError> {
    let trip = &s.trip;
    let available = (width - PANEL_INSET * 2.0).max(1.0);
    let expanded = trip
        .toolbar
        .effective_expanded(!trip.compact, cx.system_screen_reader());
    let bar = HorizontalFloatingToolbar::new(!trip.compact)
        .max_extent(available)
        .floating_action_button(
            if expanded {
                "Collapse tools"
            } else {
                "Expand tools"
            },
            |tint, size| {
                icon(
                    if expanded {
                        &glyphs::COLLAPSE
                    } else {
                        &glyphs::EXPAND
                    },
                    size,
                )
                .color(tint)
            },
            move |s: &mut State| {
                s.trip.compact = expanded;
                s.trip.toolbar.set_expanded_override(Some(!expanded));
                s.trip.actions.dismiss();
            },
        )
        .view(cx, &trip.toolbar, |cx| {
            let actions = AppBarRow::new()
                .max_item_count(4)
                .toggleable_item(
                    "Save trip",
                    trip.saved,
                    |tint, size| icon(&glyphs::ICONS[1][usize::from(trip.saved)], size).color(tint),
                    save,
                )
                .clickable_item(
                    "Edit trip",
                    |tint, size| icon(&glyphs::EDIT, size).color(tint),
                    |s| s.demo.record("Edit trip"),
                )
                .clickable_item(
                    "Share trip",
                    |tint, size| icon(&glyphs::SHARE, size).color(tint),
                    |s| s.demo.record("Share trip"),
                )
                .clickable_item(
                    "Reverse trip",
                    |tint, size| icon(&glyphs::REVERSE, size).color(tint),
                    |s| s.demo.record("Reverse trip"),
                )
                .clickable_item(
                    "Archive trip",
                    |tint, size| icon(&glyphs::ARCHIVE, size).color(tint),
                    |s| s.demo.record("Archive trip"),
                );
            [actions.view(cx, &trip.actions).expect("toolbar actions")]
        })?;
    let bar = if s.enabled {
        bar
    } else {
        bar.disabled(true).inert().opacity(0.38)
    };
    Ok(panel(colors, "22", "Floating toolbar", width, None).child(bar))
}

pub(super) fn distance(
    s: &State,
    cx: &Cx<State>,
    colors: &ColorScheme,
    width: f32,
) -> Result<El, RippleError> {
    let wheel = ScrollField::new("Distance, 1 to 50 kilometers")
        .enabled(s.enabled)
        .size(108.0, ScrollFieldDefaults::SCROLL_FIELD_HEIGHT_DP)
        .format(|i| (i + 1).to_string())
        .field_accessibility_description(|i| format!("{} km", i + 1))
        .view(cx, &s.trip.distance)?;
    Ok(panel(colors, "23", "Scroll field", width, None).child(
        row()
            .items_center()
            .gap(12.0)
            .child(wheel)
            .child(control_label(cx, "km")),
    ))
}

pub(super) fn time(
    s: &State,
    cx: &Cx<State>,
    colors: &ColorScheme,
    width: f32,
) -> Result<El, RippleError> {
    use TimePickerDisplayMode::*;
    let trip = &s.trip;
    let (label, next) = match trip.mode {
        Scroll => ("Type time", Input),
        Input => ("Use dial", Picker),
        Picker => ("Scroll time", Scroll),
    };
    let switch = Button::filled_tonal(label)
        .enabled(s.enabled)
        .view_with_interactions(cx, &trip.mode_button, move |s| {
            s.trip.clock.clear();
            s.trip.mode = next;
        })?;
    let access: fn(&mut State) -> &mut TimePickerState = |s| &mut s.trip.clock;
    let clock = match trip.mode {
        Scroll => TimeScroll::new().view(cx, &trip.clock, access)?,
        Input => TimeInput::new().view(cx, &trip.clock, access)?,
        Picker => TimePicker::new()
            .layout_type(TimePickerLayoutType::Vertical)
            .view(cx, &trip.clock, access)?,
    };
    let clock = if s.enabled {
        clock
    } else {
        clock.disabled(true).inert().opacity(0.38)
    };
    Ok(panel(colors, "24", "Time picker", width, Some(switch))
        .fill(colors.surface_container)
        .child(clock))
}

fn start_refresh(s: &mut State, tx: &mut Tx) {
    s.trip.refresh_started = Some(tx.clock());
    s.demo.record("Refreshing trail conditions");
    tx.request_poll();
}

pub(super) fn refresh(
    s: &State,
    cx: &Cx<State>,
    colors: &ColorScheme,
    width: f32,
) -> Result<El, String> {
    let trip = &s.trip;
    let active = trip.refresh_started.is_some();
    let action = Button::text("Refresh")
        .enabled(s.enabled && !active)
        .view_with_interactions(cx, &trip.refresh_button, |_| {})
        .map_err(demo_error)?;
    let action = if s.enabled && !active {
        action.chain_on_press(start_refresh)
    } else {
        action
    };
    let report = format!("Trail conditions · Update {}", trip.updates);
    let content = col()
        .scroll(ScrollSpec::default())
        .key("conditions")
        .w_full()
        .h(216.0)
        .fill(colors.surface_container)
        .child(
            col()
                .w_full()
                .h_fit()
                .px(16.0)
                .py(16.0)
                .gap(12.0)
                .child(
                    rune_expressive::text(cx, "Pull down to refresh")
                        .expect("theme")
                        .map_err(demo_error)?,
                )
                .child(
                    rune_expressive::text(cx, report)
                        .expect("theme")
                        .map_err(demo_error)?,
                ),
        );
    let feed = PullToRefreshBox::new(active)
        .enabled(s.enabled)
        .view(cx, &trip.pull, content, start_refresh)
        .map_err(demo_error)?;
    Ok(panel(colors, "25", "Pull to refresh", width, Some(action)).child(feed))
}
