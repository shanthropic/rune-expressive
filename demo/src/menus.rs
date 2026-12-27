use rune::{Cx, El, col, icon, row};
use rune_expressive::{
    CheckableDropdownMenuItem, ColorScheme, DropdownMenuGroup, DropdownMenuItem, IconButton,
    RippleError, SelectableDropdownMenuItem, ThemeValues, text_with_style,
};

use super::{State, glyphs, map, panel};

const ANCHOR: &str = "route-options";
const STYLE_ANCHOR: &str = "route-map-style";

#[derive(Default)]
pub(super) struct Route {
    expanded: bool,
    styles_open: bool,
    reversed: bool,
    round_trip: bool,
    miles: bool,
}

impl Route {
    pub(super) fn close(&mut self) {
        self.expanded = false;
        self.styles_open = false;
    }

    fn title(&self) -> &'static str {
        if self.reversed {
            "Ridge to lake"
        } else {
            "Lake to ridge"
        }
    }

    fn summary(&self) -> String {
        let km = if self.round_trip { 9.6 } else { 4.8 };
        let (distance, unit) = if self.miles {
            (km / 1.609344, "mi")
        } else {
            (km, "km")
        };
        let trip = if self.round_trip {
            "Round trip"
        } else {
            "One way"
        };
        format!("{distance:.1} {unit} · {trip}")
    }
}

pub(super) fn view(
    s: &State,
    cx: &Cx<State>,
    scheme: &ColorScheme,
    width: f32,
) -> Result<El, RippleError> {
    let route = &s.demo.route;
    let theme = ThemeValues::current(cx);
    let title = text_with_style(
        cx,
        route.title(),
        theme.typography.title_medium,
        Default::default(),
    )
    .expect("gallery theme")
    .expect("valid route title")
    .color(scheme.on_surface);
    let summary = text_with_style(
        cx,
        route.summary(),
        theme.typography.body_medium,
        Default::default(),
    )
    .expect("gallery theme")
    .expect("valid route summary")
    .color(scheme.on_surface_variant);
    let trigger = IconButton::filled_tonal("Route options")
        .enabled(s.enabled)
        .view_with_interactions(
            cx,
            &s.route_options,
            |tint, size| icon(&glyphs::MORE, size).color(tint),
            |s| s.demo.route.expanded = true,
        )?;
    Ok(panel(scheme, "13", "Vertical menus", width, None).child(
        row()
            .w_full()
            .items_center()
            .gap(12.0)
            .child(
                icon(&glyphs::ROUTE, 28.0)
                    .color(scheme.primary)
                    .inert()
                    .a11y_hidden(),
            )
            .child(col().grow(1.0).min_w(0.0).child(title).child(summary))
            .child(s.route_popup.trigger(trigger, ANCHOR, route.expanded)),
    ))
}

fn popup(s: &State, cx: &mut Cx<State>) -> Result<Option<El>, RippleError> {
    let route = &s.demo.route;
    if !route.expanded && !s.route_popup.is_mounted() {
        return Ok(None);
    }
    let actions = DropdownMenuGroup::new()
        .item(
            DropdownMenuItem::new("Reverse route", |s: &mut State| {
                s.demo.route.reversed = !s.demo.route.reversed;
                s.demo.route.close();
                s.demo.record(s.demo.route.title());
            })
            .leading_icon(&glyphs::REVERSE),
        )
        .item(
            CheckableDropdownMenuItem::new(
                "Round trip",
                route.round_trip,
                |s: &mut State, checked| {
                    s.demo.route.round_trip = checked;
                    s.demo.record(s.demo.route.summary());
                },
            )
            .supporting_text("Include the walk back")
            .leading_icon(&glyphs::ROUTE)
            .checked_leading_icon(&glyphs::CHECK),
        )
        .item(
            DropdownMenuItem::new("Map style", |s: &mut State| s.demo.route.styles_open = true)
                .trailing_icon(&glyphs::PLAY)
                .submenu(&s.style_popup, STYLE_ANCHOR, route.styles_open),
        )
        .item(
            DropdownMenuItem::new("Share route", |_: &mut State| {})
                .leading_icon(&glyphs::SHARE)
                .enabled(false),
        );
    let mut units = DropdownMenuGroup::new().vibrant(true);
    for (name, abbreviation, miles) in [("Kilometers", "km", false), ("Miles", "mi", true)] {
        units = units.item(
            SelectableDropdownMenuItem::new(name, route.miles == miles, move |s: &mut State| {
                s.demo.route.miles = miles;
                s.demo.record(s.demo.route.summary());
            })
            .selected_leading_icon(&glyphs::CHECK)
            .trailing_text(abbreviation),
        );
    }
    s.route_popup
        .view(cx, route.expanded, ANCHOR, vec![actions, units], |s| {
            s.demo.route.close();
        })
}

pub(super) fn with_popups(s: &State, cx: &mut Cx<State>, root: El) -> Result<El, RippleError> {
    let Some(parent) = popup(s, cx)? else {
        s.style_popup.clear();
        return Ok(root);
    };
    let root = root.child(parent);
    let open = s.demo.route.styles_open;
    if !open && !s.style_popup.is_mounted() {
        return Ok(root);
    }
    let mut styles = DropdownMenuGroup::new().label("Map style").divider();
    for (i, name, selected) in s.demo.map.styles() {
        styles = styles.item(
            SelectableDropdownMenuItem::new(format!("{name} map"), selected, move |s| {
                map::select_style(s, i);
            })
            .selected_leading_icon(&glyphs::CHECK),
        );
    }
    let child = s
        .style_popup
        .view(cx, open, STYLE_ANCHOR, vec![styles], |s| {
            s.demo.route.styles_open = false;
        })?;
    Ok(root.children(child))
}
