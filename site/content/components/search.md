# Search

Let people edit a query and choose a suggestion without losing their place on the page.

## One editor, two presentations

Keep a [`SearchBarState`](/api/rune_expressive/components/search/struct.SearchBarState.html) in your app model. It owns the Rune editor, selection and expansion motion. Choose one pairing for each search control:

| State initializer | Results view |
| --- | --- |
| `remember_search_bar_with_gap_state()` | [`ExpandedDockedSearchBarWithGap`](/api/rune_expressive/components/search/struct.ExpandedDockedSearchBarWithGap.html) |
| `remember_contained_search_bar_state()` | [`ExpandedFullScreenContainedSearchBar`](/api/rune_expressive/components/search/struct.ExpandedFullScreenContainedSearchBar.html) |

The docked view follows the field and leaves a 2 dp gap above its scrollable results. The full-screen view moves the field into the safe area and gives the remaining space to results. Include a labelled close action in the full-screen field so touch users can return to the page.

## Docked results

Initialize `state.search` with `remember_search_bar_with_gap_state()`. Build one [`SearchBar`](/api/rune_expressive/components/search/struct.SearchBar.html) each frame. The second argument selects the same state for edits; the third handles submission. Here, `state.destination` is a `String`.

```rust
use rune_expressive::components::button::Button;
use rune_expressive::components::search::{ExpandedDockedSearchBarWithGap, SearchBar};

let bar = SearchBar::new(
    &state.search,
    |s: &mut State| &mut s.search,
    |s, query, tx| {
        s.destination = query;
        s.search.animate_to_collapsed();
        tx.request_poll();
    },
)
.label("Find a trail")
.placeholder("Trail name");

let mut root = rune::col().w_full().h_full().child(bar.view(cx));
let query = state.search.query().to_lowercase();
let popup = ExpandedDockedSearchBarWithGap::new().view(cx, &bar, |cx| {
    let mut rows = rune::col().w_full().h_fit();
    for name in ["Alder Ridge", "Fern Loop", "West Lake"] {
        if name.to_lowercase().contains(&query) {
            let choice = Button::text(name).view(cx, move |s| {
                s.search.set_query(name);
                s.destination = name.into();
                s.search.animate_to_collapsed();
            });
            rows = rows.child(choice);
        }
    }
    rows
});
if let Some(popup) = popup {
    root = root.child(popup);
}
root
```

Keep `bar.view(cx)` in the layout. Add the expanded view last at the unpadded window root, outside any scrolling parent. It returns `None` when closed. Give the results a natural height; the component supplies the scroll viewport. Keep the anchor free of paint transforms so its window coordinates stay accurate.

## Full screen

Initialize `state.search` with `remember_contained_search_bar_state()`. Keep the same editor binding and result actions. Add a back action to the shared bar, then use the full-screen view in place of the popup. Here `back_icon` draws your own icon at the requested color and size.

```rust
use rune_expressive::components::icon_button::IconButton;
use rune_expressive::components::search::ExpandedFullScreenContainedSearchBar;

let bar = if state.search.is_mounted() {
    bar.leading_icon(|cx, _| {
        IconButton::standard("Close search")
            .view(cx, back_icon, |s| s.search.animate_to_collapsed())
            .expect("back action")
    })
} else {
    bar
};
let mut root = rune::col().w_full().h_full().child(bar.view(cx));
let dialog = ExpandedFullScreenContainedSearchBar::new()
    .view(cx, &bar, |cx| trail_results(cx, state.search.query()));
if let Some(dialog) = dialog {
    root = root.child(dialog);
}
root
```

## Input and motion

Include `state.search.poll(tx).expect("search motion")` in the app poll hook's rebuild flag. Call `tx.request_poll()` after a programmatic transition. A rebuild of the anchor also schedules pending motion. The two presentations respect reduced motion.

Tab focuses the collapsed field. Click, tap, type a longer query or press Down to open. Press Down again to enter the suggestions. If the results are still opening, focus moves when they become visible. Return submits the current query. Escape and Back dismiss either presentation; an outside click also closes the docked view. Dismissal preserves the query. Touch dismissal releases the editor; keyboard dismissal returns focus to the field.

Use `read_only(true)` for a query people can select and copy, or `enabled(false)` to disable the field. The default input scrolls horizontally. Use `line_limits` for wrapping. In either expanded view a long query scrolls inside the editor to leave space for suggestions. Use `on_query_change` for filtering and `set_query` to replace the text and put the caret at the end.

When you paste plain text into single-line search, Rune strips line feeds, carriage returns and Unicode line and paragraph separators (U+2028 and U+2029). Rich HTML paste can turn line feeds into spaces. `set_query` preserves the original text for `query()` and submission. The field displays carriage returns as zero-width characters and other hard breaks as spaces.

The placeholder appears when the displayed query is empty, even if concealed ranges or replacements hide the entire value. If you set replacement ranges on an editable `SearchBarState::input`, supply a single-line display yourself so Rune can keep those ranges aligned across edits.

On Windows, tap the editor itself to request the touch keyboard. Tapping the surrounding padding opens search and may require another tap in the editor. A host may restart an active input-method composition when focus moves between the page and the dialog.
