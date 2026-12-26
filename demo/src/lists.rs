use rune::{Cursor, Cx, El, Icon, Key, Mods, PayloadDragOutcome, Tx, col, icon, row};
use rune_expressive::{
    ButtonInteractions, ColorScheme, ContentColor, IconButton, ListItemDefaults, ListItemState,
    RadioButton, RadioButtonState, RippleError, SegmentedListItem, ThemeValues, text,
    text_with_style,
};

use super::{PANEL_INSET, State, glyphs, panel};

const PACES: [&str; 3] = ["Leisurely", "Steady", "Brisk"];
const GEAR: [&str; 3] = ["Water bottle", "Rain jacket", "Trail mix"];

pub(super) struct Plan {
    joined: bool,
    saved: bool,
    pace: usize,
    packed: [bool; GEAR.len()],
    order: [usize; GEAR.len()],
    collapsed: bool,
}

impl Default for Plan {
    fn default() -> Self {
        Self {
            joined: false,
            saved: false,
            pace: 0,
            packed: [false; GEAR.len()],
            order: std::array::from_fn(|i| i),
            collapsed: false,
        }
    }
}

struct GearId(usize);

struct PackingDrag {
    item: usize,
    interaction: u64,
    target: Option<usize>,
}

pub(super) struct Lists {
    outing: ListItemState,
    save: ButtonInteractions,
    paces: [ListItemState; PACES.len()],
    pace_indicators: [RadioButtonState; PACES.len()],
    gear: [ListItemState; GEAR.len()],
    notes: [ListItemState; 3],
    drag: Option<PackingDrag>,
}

impl Lists {
    pub(super) fn new() -> Self {
        Self {
            outing: ListItemState::new(),
            save: ButtonInteractions::new(),
            paces: std::array::from_fn(|_| ListItemState::new()),
            pace_indicators: Default::default(),
            gear: std::array::from_fn(|_| ListItemState::new()),
            notes: std::array::from_fn(|_| ListItemState::new()),
            drag: None,
        }
    }

    fn visible_notes(&self, plan: &Plan) -> &[ListItemState] {
        if plan.collapsed {
            &self.notes[..1]
        } else {
            &self.notes
        }
    }

    pub(super) fn poll(&self, plan: &Plan, tx: &mut Tx) -> Result<bool, RippleError> {
        let mut changed = self.save.poll_button(tx)?;
        for rows in [
            std::slice::from_ref(&self.outing),
            &self.paces,
            &self.gear,
            self.visible_notes(plan),
        ] {
            changed |= ListItemState::poll_all(rows, tx)?;
        }
        for indicator in &self.pace_indicators {
            changed |= indicator.poll(tx)?;
        }
        Ok(changed)
    }

    fn finish_drag(&mut self, dropped: bool) {
        if let Some(drag) = self.drag.take() {
            let source = self.gear[drag.item].press_source();
            if dropped {
                source.drag_stop(drag.interaction);
            } else {
                source.drag_cancel(drag.interaction);
            }
        }
    }

    pub(super) fn clear(&mut self) {
        self.finish_drag(false);
        self.outing.clear();
        self.save.clear();
        // Walking pace stays mounted. Its rows and radio dots follow selection
        // through Reset and enabled-state changes.
        for row in self.gear.iter().chain(&self.notes) {
            row.clear();
        }
    }
}

fn words(value: &'static str) -> impl Fn(&mut Cx<State>) -> El {
    move |cx| {
        text(cx, value)
            .expect("gallery theme")
            .expect("valid list text")
    }
}

// Decorative glyphs leave input and checked state to the row.
fn glyph(image: &'static Icon) -> impl Fn(&mut Cx<State>) -> El {
    move |cx| {
        icon(image, 24.0)
            .color(ContentColor::current(cx))
            .inert()
            .a11y_hidden()
    }
}

fn segments() -> El {
    col()
        .w_full()
        .h_fit()
        .gap(ListItemDefaults::SEGMENTED_GAP_DP)
}

fn section(cx: &Cx<State>, width: f32, title: &'static str, rows: El) -> El {
    let theme = ThemeValues::current(cx);
    let heading = text_with_style(cx, title, theme.typography.label_large, Default::default())
        .expect("gallery theme")
        .expect("valid section heading")
        .color(theme.color_scheme.primary);
    col().w(width).h_fit().gap(6.0).child(heading).child(rows)
}

fn toggle_saved(s: &mut State) {
    s.demo.plan.saved = !s.demo.plan.saved;
    s.demo.record(if s.demo.plan.saved {
        "Saved Pine loop"
    } else {
        "Removed from saved"
    });
}

fn outing(s: &State, cx: &mut Cx<State>, scheme: &ColorScheme) -> Result<El, RippleError> {
    let plan = &s.demo.plan;
    let hint = match (plan.joined, plan.saved) {
        (false, false) => "Tap to join · Hold to save",
        (false, true) => "Tap to join · Hold to unsave",
        (true, false) => "Tap to leave · Hold to save",
        (true, true) => "Tap to leave · Hold to unsave",
    };
    let mut colors = ListItemDefaults::segmented_colors(cx);
    colors.container = scheme.surface_container;
    let shapes = ListItemDefaults::segmented_shapes(cx, 0, 1, None);
    let save = IconButton::new(if plan.saved {
        "Unsave Pine loop"
    } else {
        "Save Pine loop"
    })
    .enabled(s.enabled);
    SegmentedListItem::clickable(shapes, words("Pine loop"))
        .enabled(s.enabled)
        .colors(colors)
        .configure_primary(|row| row.description_static("Saturday at 9 am"))
        .label(if plan.joined {
            "Leave Pine loop"
        } else {
            "Join Pine loop"
        })
        .leading(glyph(&glyphs::RIDGE))
        .overline(words(if plan.joined {
            "Joined · Sat 9 am"
        } else {
            "Saturday · 9 am"
        }))
        .supporting(words(hint))
        .trailing_action(|cx| {
            save.view_with_interactions(
                cx,
                &s.lists.save,
                |tint, size| icon(&glyphs::ICONS[1][usize::from(plan.saved)], size).color(tint),
                toggle_saved,
            )
        })
        .view_with_state_and_long_press(
            cx,
            &s.lists.outing,
            |s| {
                s.demo.plan.joined = !s.demo.plan.joined;
                s.demo.record(if s.demo.plan.joined {
                    "Joined Pine loop"
                } else {
                    "Left Pine loop"
                });
            },
            toggle_saved,
        )
}

fn pace(s: &State, cx: &mut Cx<State>, width: f32) -> Result<El, RippleError> {
    let title = "Walking pace";
    let mut group = segments()
        .role("radiogroup")
        .label(title)
        .focus_group()
        .focus_follows();
    for (i, name) in PACES.into_iter().enumerate() {
        let selected = i == s.demo.plan.pace;
        let shapes = ListItemDefaults::segmented_shapes(cx, i, PACES.len(), None);
        let indicator = RadioButton::new(selected)
            .enabled(s.enabled)
            .view(cx, &s.lists.pace_indicators[i])?;
        let item = SegmentedListItem::selectable(shapes, selected, words(name))
            .enabled(s.enabled)
            .label(name)
            .leading(|_| indicator)
            .view_with_state(cx, &s.lists.paces[i], move |s| {
                s.demo.plan.pace = i;
                s.demo.record(format!("{name} pace"));
            })?;
        group = group.child(item);
    }
    Ok(section(cx, width, title, group))
}

fn move_gear(s: &mut State, item: usize, to: usize) {
    let order = &mut s.demo.plan.order;
    let from = order
        .iter()
        .position(|&id| id == item)
        .expect("gear in list");
    if from == to || !s.enabled {
        return;
    }
    if from < to {
        order[from..=to].rotate_left(1);
    } else {
        order[to..=from].rotate_right(1);
    }
    s.demo.record(format!(
        "{} moved to {} of {}",
        GEAR[item],
        to + 1,
        GEAR.len()
    ));
}

fn reorderable(mut row: El, item: usize, position: usize) -> El {
    // Keep the drop targets stationary while Rune moves its preview. Committing
    // only on drop also leaves the original order intact on Escape or focus loss.
    row = row
        .cursor(Cursor::Grab)
        .drag_payload(GearId(item))
        // Keep the labels legible and the destination border visible underneath.
        .drag_preview_opacity(1.0)
        .drag_ghost_offset(ListItemDefaults::INTERNAL_SPACING_DP, -6.0)
        .on_payload_drag_start(move |s: &mut State, _, tx| {
            s.lists.drag = Some(PackingDrag {
                item,
                interaction: s.lists.gear[item].press_source().drag_start(),
                target: None,
            });
            tx.request_poll();
        })
        .on_payload_hover(move |s: &mut State, hover, tx| {
            if let Some(drag) = &mut s.lists.drag {
                if hover.entered() {
                    drag.target = Some(item);
                } else if hover.left() && drag.target == Some(item) {
                    drag.target = None;
                } else {
                    tx.live_only();
                }
            }
        })
        .on_payload_drop_as(move |s: &mut State, source: &GearId, _, _| {
            if s.lists.drag.as_ref().is_some_and(|d| d.item == source.0) {
                move_gear(s, source.0, position);
            }
        })
        .on_payload_drag_end(|s: &mut State, outcome, tx| {
            s.lists.finish_drag(outcome == PayloadDragOutcome::Dropped);
            tx.request_poll();
        })
        .chain_on_key(move |s: &mut State, event, _| {
            if event.mods != Mods::ALT || s.lists.drag.is_some() {
                return false;
            }
            let to = match event.key {
                Key::Up => position.saturating_sub(1),
                Key::Down => (position + 1).min(GEAR.len() - 1),
                _ => return false,
            };
            move_gear(s, item, to);
            true
        });
    let move_to = move |to| {
        move |s: &mut State, _: &mut Tx| {
            if s.lists.drag.is_none() {
                move_gear(s, item, to);
            }
        }
    };
    if position > 0 {
        row = row.a11y_action(
            "move_up",
            format!("Move {} up", GEAR[item]),
            move_to(position - 1),
        );
    }
    if position + 1 < GEAR.len() {
        row = row.a11y_action(
            "move_down",
            format!("Move {} down", GEAR[item]),
            move_to(position + 1),
        );
    }
    row
}

fn packing(s: &State, cx: &mut Cx<State>, width: f32) -> Result<El, RippleError> {
    let title = "Packing list";
    let mut group = segments().role("group").label(title);
    for (position, i) in s.demo.plan.order.into_iter().enumerate() {
        let name = GEAR[i];
        let packed = s.demo.plan.packed[i];
        let shapes = ListItemDefaults::segmented_shapes(cx, position, GEAR.len(), None);
        let mut item = SegmentedListItem::toggleable(shapes, packed, words(name))
            .enabled(s.enabled)
            .label(name)
            .leading(glyph(&glyphs::GRIP))
            .trailing(glyph(&glyphs::PACK[usize::from(packed)]))
            .view_with_state(cx, &s.lists.gear[i], move |s| {
                let packed = !s.demo.plan.packed[i];
                s.demo.plan.packed[i] = packed;
                let action = if packed { "packed" } else { "unpacked" };
                s.demo.record(format!("{name} {action}"));
            })?
            .key(name)
            // Rune omits set positions for the checkbox role.
            .description(format!("Position {} of {}", position + 1, GEAR.len()));
        if s.enabled {
            item = reorderable(item, i, position);
        }
        if let Some(drag) = &s.lists.drag
            && drag.target == Some(i)
            && drag.item != i
        {
            item = item.border(2.0, ThemeValues::current(cx).color_scheme.primary);
        }
        group = group.child(item);
    }
    let theme = ThemeValues::current(cx);
    let hint = text_with_style(
        cx,
        "Hold and drag to reorder · Alt + ↑ or ↓",
        theme.typography.body_small,
        Default::default(),
    )
    .expect("gallery theme")
    .expect("valid reorder hint")
    .color(theme.color_scheme.on_surface_variant);
    Ok(section(cx, width, title, group).child(hint))
}

fn notes(s: &State, cx: &mut Cx<State>) -> Result<El, RippleError> {
    let rows = s.lists.visible_notes(&s.demo.plan);
    let expanded = !s.demo.plan.collapsed;
    let shapes = |cx: &Cx<State>, i| ListItemDefaults::segmented_shapes(cx, i, rows.len(), None);
    let header = SegmentedListItem::clickable(shapes(cx, 0), words("Trail notes"))
        .enabled(s.enabled)
        .label("Trail notes")
        .leading(glyph(&glyphs::ROUTE))
        .trailing(glyph(if expanded {
            &glyphs::COLLAPSE
        } else {
            &glyphs::EXPAND
        }))
        .view_with_state(cx, &rows[0], |s| {
            s.demo.plan.collapsed = !s.demo.plan.collapsed;
            if s.demo.plan.collapsed {
                for row in &s.lists.notes[1..] {
                    row.clear();
                }
                s.demo.record("Trail notes hidden");
            } else {
                s.demo.record("Trail notes shown");
            }
        })?
        .expanded(expanded);
    let group = segments().child(header);
    if !expanded {
        return Ok(group);
    }
    let directions = SegmentedListItem::new(shapes(cx, 1), words("Lake path"))
        .enabled(s.enabled)
        .supporting(words("Follow the blue markers.\nTurn left at the bridge."))
        .supporting_multiline(true)
        .view(cx, &rows[1])?;
    let closed = SegmentedListItem::clickable(shapes(cx, 2), words("Lookout spur"))
        .enabled(false)
        .label("Lookout spur, closed for repairs")
        .supporting(words("Closed for repairs"))
        .view_with_state(cx, &rows[2], |s| s.demo.record("Lookout spur"))?;
    Ok(group.child(directions).child(closed))
}

pub(super) fn view(
    s: &State,
    cx: &mut Cx<State>,
    scheme: &ColorScheme,
    width: f32,
) -> Result<El, RippleError> {
    let inner = (width - 2.0 * PANEL_INSET).max(0.0);
    let gap = 12.0;
    let column = if width >= 616.0 {
        (inner - gap) / 2.0
    } else {
        inner
    };
    Ok(panel(scheme, "09", "Segmented lists", width, None)
        .child(outing(s, cx, scheme)?)
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(gap)
                .child(pace(s, cx, column)?)
                .child(packing(s, cx, column)?),
        )
        .child(notes(s, cx)?))
}
