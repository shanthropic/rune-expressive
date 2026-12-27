use rune::{Cx, El, col, icon, row};
use rune_expressive::{
    CheckableDropdownMenuItem, ColorScheme, DropdownMenuGroup, DropdownMenuItem, IconButton,
    RippleError, SelectableDropdownMenuItem, ThemeValues, text_with_style,
};

use super::{State, glyphs, panel};

const ANCHOR: &str = "route-options";

#[derive(Default)]
pub(super) struct Route {
    pub(super) expanded: bool,
    reversed: bool,
    round_trip: bool,
    miles: bool,
}

impl Route {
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

pub(super) fn popup(s: &State, cx: &mut Cx<State>) -> Result<Option<El>, RippleError> {
    let route = &s.demo.route;
    if !route.expanded && !s.route_popup.is_mounted() {
        return Ok(None);
    }
    let actions = DropdownMenuGroup::new()
        .item(
            DropdownMenuItem::new("Reverse route", |s: &mut State| {
                s.demo.route.reversed = !s.demo.route.reversed;
                s.demo.route.expanded = false;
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
            s.demo.route.expanded = false;
        })
}
