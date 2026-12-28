use rune::{Cx, El, SecretInput, TextEdit, Tx, col, icon};
use rune_expressive::{
    Button, ButtonInteractions, ColorScheme, ConnectedTextFields, DropdownMenuGroup,
    ExpandedDockedSearchBarWithGap, ExpandedFullScreenContainedSearchBar,
    ExposedDropdownMenuAnchorType, ExposedDropdownMenuBox, IconButton, OutlinedSecureTextField,
    RippleError, SearchBar, SearchBarState, SearchBarValue, SelectableDropdownMenuItem, TextField,
    TextFieldMotion, ToggleButton, remember_contained_search_bar_state,
    remember_search_bar_with_gap_state,
};

use super::{PANEL_INSET, State, demo_error, glyphs, panel};

const PLACES: [&str; 5] = [
    "Fox ridge",
    "Pine loop",
    "North shore",
    "Alder camp",
    "Fern bridge",
];

pub(super) struct Controls {
    from: TextEdit,
    to: TextEdit,
    code: SecretInput,
    motion: [TextFieldMotion; 4],
    route: TextEdit,
    selected: usize,
    open: bool,
    focused: bool,
    routes: ExposedDropdownMenuBox,
    search: SearchBarState,
    full_screen: bool,
    presentation: ButtonInteractions,
    close_search: ButtonInteractions,
    results: [ButtonInteractions; PLACES.len()],
}

impl Controls {
    pub fn new() -> Self {
        Self {
            from: TextEdit::new(PLACES[1]),
            to: TextEdit::new(PLACES[0]),
            code: SecretInput::default(),
            motion: Default::default(),
            route: TextEdit::new(PLACES[0]),
            selected: 0,
            open: false,
            focused: false,
            routes: ExposedDropdownMenuBox::new("route-field"),
            search: remember_search_bar_with_gap_state(),
            full_screen: false,
            presentation: Default::default(),
            close_search: Default::default(),
            results: Default::default(),
        }
    }

    pub fn poll(&mut self, tx: &mut Tx) -> Result<bool, String> {
        let mut changed = self.search.poll(tx).map_err(demo_error)?;
        changed |= self.presentation.poll_button(tx).map_err(demo_error)?;
        changed |= self.close_search.poll_button(tx).map_err(demo_error)?;
        changed |= self.routes.poll(tx).map_err(demo_error)?;
        changed |= ButtonInteractions::poll_all(&self.results, tx).map_err(demo_error)?;
        for field in &self.motion {
            changed |= field.poll(tx).map_err(demo_error)?;
        }
        Ok(changed)
    }

    pub fn cancel(&mut self) {
        self.open = false;
        self.focused = false;
        self.presentation.clear();
        self.close_search.clear();
        self.routes.clear();
        self.search.snap_to(SearchBarValue::Collapsed);
        for field in &self.motion {
            field.clear();
        }
        self.clear_results();
    }

    fn clear_results(&self) {
        for action in &self.results {
            action.clear();
        }
    }
}

pub(super) fn fields(
    s: &State,
    cx: &Cx<State>,
    colors: &ColorScheme,
    width: f32,
) -> Result<El, String> {
    let fields = &s.inputs;
    let connected = ConnectedTextFields::new()
        .field(
            TextField::new(&fields.from)
                .key("start-field")
                .single_line()
                .label("From")
                .enabled(s.enabled)
                .motion(&fields.motion[0]),
            |s: &mut State| &mut s.inputs.from,
        )
        .field(
            TextField::new(&fields.to)
                .key("end-field")
                .single_line()
                .label("To")
                .enabled(s.enabled)
                .motion(&fields.motion[1]),
            |s| &mut s.inputs.to,
        )
        .view(cx)
        .map_err(demo_error)?;
    let code = OutlinedSecureTextField::new(&fields.code)
        .key("demo-code")
        .label("Practice code")
        .supporting_text("Use a made-up value for this example.")
        .motion(&fields.motion[2])
        .enabled(s.enabled)
        .view(cx, |s| &mut s.inputs.code)
        .map_err(demo_error)?;
    let target = TextField::new(&fields.route)
        .label("Meeting point")
        .enabled(s.enabled)
        .motion(&fields.motion[3])
        .trailing_icon(|tint, size| {
            let arrow = if fields.open {
                &glyphs::COLLAPSE
            } else {
                &glyphs::EXPAND
            };
            icon(arrow, size).color(tint).a11y_hidden()
        })
        .configure_container(|el| fields.routes.bounds(el))
        .view_as_trigger(cx, fields.focused, |el| {
            fields.routes.menu_anchor(
                el.on_focus_change(|s: &mut State, focused, _| s.inputs.focused = focused),
                ExposedDropdownMenuAnchorType::PrimaryNotEditable,
                fields.open,
                s.enabled,
                |s: &mut State, open| s.inputs.open = open,
            )
        })
        .map_err(demo_error)?;
    Ok(panel(colors, "18", "Text fields", width, None)
        .child(connected.w_full())
        .child(target.w_full())
        .child(code.w_full()))
}

fn bar(s: &State, width: f32) -> SearchBar<'_, State> {
    SearchBar::new(
        &s.inputs.search,
        |s: &mut State| &mut s.inputs.search,
        |s, query, tx| {
            s.demo.record(format!("Search: {query}"));
            s.inputs.search.animate_to_collapsed();
            tx.request_poll();
        },
    )
    .on_query_change(|s, _| s.inputs.clear_results())
    .enabled(s.enabled)
    .width((width - 2.0 * PANEL_INSET).max(1.0))
    .label("Search trails")
    .placeholder("Search trails")
    .leading_icon(|cx, tint| {
        if s.inputs.search.is_mounted() {
            return IconButton::new("Close search")
                .view_with_interactions(
                    cx,
                    &s.inputs.close_search,
                    |ink, size| icon(&glyphs::CLOSE, size).color(ink),
                    |s| s.inputs.search.animate_to_collapsed(),
                )
                .expect("close search");
        }
        icon(
            &glyphs::RIDGE,
            rune_expressive::SearchBarDefaults::ICON_SIZE_DP,
        )
        .color(tint)
        .a11y_hidden()
    })
}

pub(super) fn search(s: &State, cx: &mut Cx<State>, colors: &ColorScheme, width: f32) -> El {
    let mode = ToggleButton::filled_tonal("Full screen", s.inputs.full_screen)
        .enabled(s.enabled)
        .view_with_interactions(cx, &s.inputs.presentation, |s, full| {
            let mut next = if full {
                remember_contained_search_bar_state()
            } else {
                remember_search_bar_with_gap_state()
            };
            next.set_query(s.inputs.search.query());
            s.inputs.clear_results();
            s.inputs.search = next;
            s.inputs.full_screen = full;
        })
        .expect("search mode");
    panel(colors, "19", "Search", width, Some(mode)).child(bar(s, width).view(cx))
}

pub(super) fn overlays(s: &State, cx: &mut Cx<State>, mut root: El) -> Result<El, RippleError> {
    let fields = &s.inputs;
    if fields.open || fields.routes.is_mounted() {
        let mut places = DropdownMenuGroup::new();
        for (index, name) in PLACES.into_iter().enumerate() {
            places = places.item(
                SelectableDropdownMenuItem::new(
                    name,
                    index == fields.selected,
                    move |s: &mut State| {
                        s.inputs.selected = index;
                        s.inputs.route = TextEdit::new(name);
                        s.inputs.open = false;
                        s.demo.record(format!("Meet at {name}"));
                    },
                )
                .selected_leading_icon(&glyphs::CHECK),
            );
        }
        if let Some(menu) = fields
            .routes
            .view(cx, fields.open, vec![places], |s| s.inputs.open = false)?
        {
            root = root.child(menu);
        }
    }
    let search = bar(s, cx.window_size().0);
    let suggestions = |cx: &mut Cx<State>| {
        let query = fields.search.query().trim().to_lowercase();
        let mut content = col().w_full().h_fit().items_start();
        let mut empty = true;
        for (index, name) in PLACES.into_iter().enumerate() {
            if !name.to_lowercase().contains(&query) {
                continue;
            }
            empty = false;
            let action = Button::text(name)
                .view_with_interactions(cx, &fields.results[index], move |s| {
                    s.inputs.search.set_query(name);
                    s.inputs.search.animate_to_collapsed();
                    s.demo.record(format!("Found {name}"));
                })
                .expect("search result")
                .key(format!("trail-result-{index}"));
            content = content.child(action);
        }
        if empty {
            content.child(
                rune_expressive::text(cx, "No trails found")
                    .expect("theme")
                    .expect("result message")
                    .px(16.0)
                    .py(16.0),
            )
        } else {
            content
        }
    };
    let overlay = if fields.full_screen {
        ExpandedFullScreenContainedSearchBar::new().view(cx, &search, suggestions)
    } else {
        ExpandedDockedSearchBarWithGap::new().view(cx, &search, suggestions)
    };
    if let Some(results) = overlay {
        root = root.child(results);
    }
    Ok(root)
}
