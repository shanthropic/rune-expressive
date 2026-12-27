use rune::{Align, Color, Cx, El, HasPopup, Icon, Tx, col, icon, row};
use rune_expressive::{
    Button, ButtonInteractions, ColorScheme, IconButton, MinimumInteractiveComponentSize,
    ModalWideNavigationRail, NavigationItemIconPosition, NavigationPadding, RippleError,
    ShortNavigationBar, ShortNavigationBarArrangement, ShortNavigationBarItem, Switch, SwitchState,
    ThemeValues, WideNavigationRail, WideNavigationRailDefaults as Rail, WideNavigationRailItem,
    WideNavigationRailState, text_with_style,
};

use super::{PANEL_INSET, State, control_label, glyphs, panel};

const DESTINATIONS: [(&str, &Icon); 4] = [
    ("Trails", &glyphs::RIDGE),
    ("Camps", &glyphs::CAMP),
    ("Saved", &glyphs::ICONS[1][0]),
    ("Alerts", &glyphs::ICONS[3][0]),
];
const MODAL_TRIGGER: &str = "open-modal-rail";

#[derive(Default)]
pub(super) struct Controls {
    bar: ShortNavigationBar,
    centered: SwitchState,
    rail: WideNavigationRailState,
    toggle: ButtonInteractions,
    modal: WideNavigationRailState,
    open: ButtonInteractions,
    close: ButtonInteractions,
}

impl Controls {
    pub(super) fn poll(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        let mut changed = self.bar.poll(tx)?;
        changed |= self.centered.poll(tx)?;
        changed |= self.rail.poll(tx)?;
        changed |= self.modal.poll(tx)?;
        for action in [&self.toggle, &self.open, &self.close] {
            changed |= action.poll_button(tx)?;
        }
        Ok(changed)
    }

    pub(super) fn clear(&self) {
        self.bar.clear();
        self.centered.clear();
        self.rail.clear();
        self.modal.clear();
        self.toggle.clear();
        self.open.clear();
        self.close.clear();
    }

    pub(super) fn reset(&mut self) {
        self.bar.arrangement = ShortNavigationBarArrangement::default();
        self.rail.collapse();
        self.modal.collapse();
    }
}

fn destination_icon(index: usize, color: Color, size: f32) -> El {
    icon(DESTINATIONS[index].1, size).color(color)
}

fn select(s: &mut State, index: usize) {
    s.demo.destination = index;
    s.demo
        .record(format!("Trail guide · {}", DESTINATIONS[index].0));
}

// All three presentations share the same guide. Alerts are unavailable offline.
fn available(s: &State, index: usize) -> bool {
    s.enabled && index != 3
}

pub(super) fn bar(
    s: &State,
    cx: &mut Cx<State>,
    scheme: &ColorScheme,
    width: f32,
) -> Result<El, RippleError> {
    let centered = s.navigation.bar.arrangement == ShortNavigationBarArrangement::Centered;
    let switch = Switch::new(centered)
        .label("Center navigation items")
        .enabled(s.enabled)
        .view_with_state(cx, &s.navigation.centered, |s, checked| {
            s.navigation.bar.arrangement = if checked {
                ShortNavigationBarArrangement::Centered
            } else {
                ShortNavigationBarArrangement::EqualWeight
            };
            s.demo.record(if checked {
                "Centered items"
            } else {
                "Equal weights"
            });
        })?;
    let mode = row()
        .items_center()
        .gap(8.0)
        .child(switch)
        .child(control_label(cx, "Centered"));
    let space = (width - 2.0 * PANEL_INSET) / DESTINATIONS.len() as f32;
    let mut items: [_; DESTINATIONS.len()] = std::array::from_fn(|i| {
        ShortNavigationBarItem::new(DESTINATIONS[i].0, s.demo.destination == i)
            .enabled(available(s, i))
    });
    if centered {
        // Keep all the icons above their labels if any inline label would wrap.
        items = items.map(|item| item.icon_position(NavigationItemIconPosition::Start));
        if items.iter().any(|item| item.intrinsic_width(cx) > space) {
            items = items.map(|item| item.icon_position(NavigationItemIconPosition::Top));
        }
    }
    let bar = s
        .navigation
        .bar
        .view(cx, &items, destination_icon, select)?;
    let hint = text_with_style(
        cx,
        "Choose a destination to update both examples. Alerts are offline.",
        ThemeValues::current(cx).typography.body_medium,
        Default::default(),
    )
    .expect("gallery theme")
    .expect("valid guide hint")
    .color(scheme.on_surface_variant);
    Ok(
        panel(scheme, "14", "Short navigation bar", width, Some(mode))
            .child(hint)
            .child(bar),
    )
}

fn rail_items(s: &State) -> [WideNavigationRailItem; DESTINATIONS.len()] {
    std::array::from_fn(|i| {
        WideNavigationRailItem::new(DESTINATIONS[i].0, s.demo.destination == i)
            .enabled(available(s, i))
    })
}

fn guide(s: &State, cx: &Cx<State>, scheme: &ColorScheme, compact: bool) -> El {
    let (art, name, detail, background, ink) = match s.demo.destination {
        0 => (
            &glyphs::PEAKS,
            "Granite ridge",
            "6.2 km loop · 2 h",
            scheme.secondary_container,
            scheme.on_secondary_container,
        ),
        1 => (
            &glyphs::TENT,
            "Juniper camp",
            "5 pitches · Fire pit",
            scheme.tertiary_container,
            scheme.on_tertiary_container,
        ),
        _ => (
            &glyphs::SHORE,
            "Willow lake",
            "Saved for Sunday",
            scheme.primary_container,
            scheme.on_primary_container,
        ),
    };
    let typography = ThemeValues::current(cx).typography;
    let words = |value: &'static str, style| {
        text_with_style(cx, value, style, Default::default())
            .expect("gallery theme")
            .expect("valid guide text")
            .color(ink)
            .align(Align::Center)
            .w_full()
    };
    col()
        .grow(1.0)
        .min_w(0.0)
        .clip_x()
        .h_full()
        .center()
        .gap(8.0)
        .px(8.0)
        .fill(background)
        .child(
            icon(art, if compact { 96.0 } else { 144.0 })
                .color(ink)
                .inert()
                .a11y_hidden(),
        )
        .child(words(
            name,
            if compact {
                typography.title_medium_emphasized
            } else {
                typography.headline_small_emphasized
            },
        ))
        .child(words(detail, typography.body_medium))
}

pub(super) fn rail(
    s: &State,
    cx: &mut Cx<State>,
    scheme: &ColorScheme,
    width: f32,
) -> Result<El, RippleError> {
    let nav = &s.navigation;
    let expanded = nav.rail.is_expanded();
    let scale = cx.system_text_scale().max(1.0);
    let compact = width - 2.0 * PANEL_INSET < Rail::EXPANDED_MIN_WIDTH_DP + 200.0 * scale;
    let (action, glyph) = if expanded {
        ("Collapse rail", &glyphs::CLOSE)
    } else {
        ("Expand rail", &glyphs::RAIL_MENU)
    };
    let toggle = IconButton::new(action)
        .enabled(s.enabled)
        .view_with_interactions(
            cx,
            &nav.toggle,
            |color, size| icon(glyph, size).color(color),
            |s| {
                s.navigation.rail.toggle();
                s.demo.record(if s.navigation.rail.is_expanded() {
                    "Rail expanded"
                } else {
                    "Rail collapsed"
                });
            },
        )?
        .expanded(expanded);
    let items = rail_items(s);
    let rail = WideNavigationRail::new()
        .header(rail_header(toggle))
        .window_insets(NavigationPadding::default())
        .view(cx, &nav.rail, &items, destination_icon, move |s, index| {
            select(s, index);
            if compact {
                s.navigation.rail.collapse();
            }
        })?;
    let open = Button::filled_tonal("Open modal")
        .enabled(s.enabled)
        .view_with_interactions(cx, &nav.open, |s| {
            s.navigation.modal.expand();
            s.demo.record("Modal rail opened");
        })?
        .key(MODAL_TRIGGER)
        .chain_on_focus_change(|_: &mut State, focused, tx| {
            // The gallery can reflow behind the dialog on resize or a font change.
            if focused {
                tx.scroll_into_view(MODAL_TRIGGER);
            }
        })
        .has_popup(HasPopup::Dialog)
        .expanded(nav.modal.is_expanded());
    // Reserve both endpoints so expanding the rail doesn't move the panel.
    let available = (width - 2.0 * PANEL_INSET).max(0.0);
    let rows = |expanded, limit: f32| {
        items
            .iter()
            .map(|item| item.intrinsic_height(cx, expanded, available.min(limit)))
            .sum::<f32>()
    };
    let collapsed = rows(false, Rail::COLLAPSED_WIDTH_DP)
        + (items.len() - 1) as f32 * Rail::ITEM_VERTICAL_SPACE_DP;
    let height = Rail::CONTENT_PADDING.top
        + MinimumInteractiveComponentSize::current(cx).dp()
        + Rail::HEADER_SPACE_DP
        + collapsed.max(rows(true, Rail::EXPANDED_MAX_WIDTH_DP))
        + 16.0;
    let mut sample = row().w_full().h(height).fill(scheme.surface).child(rail);
    if !compact || !expanded {
        sample = sample.child(guide(s, cx, scheme, compact));
    }
    Ok(panel(scheme, "15", "Wide navigation rail", width, Some(open)).child(sample))
}

fn rail_header(action: El) -> El {
    row().w(Rail::COLLAPSED_WIDTH_DP).center().child(action)
}

pub(super) fn modal(s: &State, cx: &mut Cx<State>) -> Result<El, RippleError> {
    let items = rail_items(s);
    let mut modal = ModalWideNavigationRail::new()
        .hide_on_collapse(true)
        .scrollable_content(true)
        .focus_return(MODAL_TRIGGER);
    // Keep the close action available even when labels wrap. Omit extra space
    // first, then let Rune scroll and reveal each focused destination.
    let insets = Rail::window_insets(cx);
    let width = cx.window_width().min(Rail::EXPANDED_MAX_WIDTH_DP) - insets.start - insets.end;
    let rows: f32 = items
        .iter()
        .map(|item| item.intrinsic_height(cx, true, width.max(0.0)))
        .sum();
    let remaining = cx.window_height() - cx.keyboard_inset() - insets.top - insets.bottom - rows;
    let header = MinimumInteractiveComponentSize::current(cx).dp() + Rail::HEADER_SPACE_DP;
    if remaining < header + Rail::CONTENT_PADDING.top {
        modal = modal.content_padding(NavigationPadding::default());
    }
    let close = IconButton::new("Close modal rail")
        .view_with_interactions(
            cx,
            &s.navigation.close,
            |color, size| icon(&glyphs::CLOSE, size).color(color),
            |s| {
                s.navigation.modal.collapse();
                s.demo.record("Modal rail closed");
            },
        )?
        .autofocus()
        .on_unmount(|s: &mut State, tx| {
            s.navigation.close.clear();
            tx.live_only();
        });
    modal.header(rail_header(close)).view(
        cx,
        &s.navigation.modal,
        &items,
        destination_icon,
        |s, index| {
            select(s, index);
            s.navigation.modal.collapse();
        },
    )
}
