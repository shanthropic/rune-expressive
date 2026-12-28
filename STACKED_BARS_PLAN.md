# Stacked Bars implementation plan

**Status: implemented.** The scope is one opt-in, data-driven component, `rune_expressive::extended::StackedBars`, with a playground example and a site guide. [COMPONENTS.md](COMPONENTS.md) records the approved component and defaults.

## Design contract

An app supplies ordered columns of values. Each column shows how its total divides among the same ordered series. A single optional metric appears below the baseline, on its own scale. The headline always shows the sum of the upper series across the supplied columns. Inspecting a column changes the detail view and leaves that headline in place.

Write original Rust, comments, documentation, artwork, and examples under the project's Apache-2.0 license. Use the public Rune API at the revision in [Cargo.toml](Cargo.toml) and the existing Expressive foundations. Keep dependencies, feature defaults, Material APIs, and global theme slots unchanged.

## Public API and ownership

Expose `pub mod stacked_bars` and its public types through [src/extended/mod.rs](src/extended/mod.rs). Keep the crate root free of extension re-exports. The following illustrates the call site.

```rust
let chart = StackedBars::new(&series, &columns)
    .title("Trail visits")
    .unit("visits")
    .below_label("Cancellations")
    .header_action(period_selector)
    .view_with_state(cx, &state.chart)?;
```

| Type | Responsibility |
| --- | --- |
| `StackedSeries` | Stable key, display label, optional color override. Order determines stacking from the baseline upward. |
| `StackedBar` | Stable key, full inspection label, optional short axis label, one nonnegative `f64` per series, optional lower value. |
| `StackedBars` | Short-lived builder borrowing the current series and columns. Accept a meaningful title, optional unit and header action, lower metric label and color, formatting, preferred gap and enabled state. |
| `StackedBarsState` | Retain one instance per chart and window. `new`, `poll(&mut Tx)` and `clear` manage scopes, layout identity, inspection and animation. |
| `StackedBarsError` | Report invalid input, unsupported geometry, text layout and motion failures through fallible view and poll calls. |

The application owns data preparation, localization, period selection and the optional header control. The chart derives the column count from the slice. Use the same formatter for the headline, details and accessible values, with separate formatting available for the lower metric. Precompute totals and the two largest positive contributions per column when data changes. Break ties in series order. Keep retained data bounded to the current display and any in-flight transition. Event and paint closures must never retain borrowed view input.

Compose the period control with a separately retained `ButtonGroup::connected()` and `view_single_select` using `ToggleButton::filled`, following [the playground example](demo/src/extended/stacked_bars.rs). The caller polls and clears the group independently and supplies the selected dataset. The chart also works without a header action.

## Module boundaries

Keep the implementation in `src/extended/stacked_bars/`.

| File | Scope |
| --- | --- |
| `mod.rs` | Builder, public exports, data synchronization and card composition. |
| `data.rs` | Input types, validation, summaries and stable identity. |
| `defaults.rs` | Local defaults resolved from the active theme. |
| `layout.rs` | Pure geometry for bars, picking and inspection outline. |
| `paint.rs` | Live Rune drawing for segments, the baseline and matching swatches. |
| `inspection.rs` | Pointer, gesture and keyboard transitions and accessibility. |
| `state.rs` | Retained scopes and bindings, detail placement, lifecycle, synchronization and polling. |
| `motion.rs` | Stagger, interruption, emphasis and presentation samples. |
| `view.rs` | Header, headline, axis labels, plot overlays, detail content and text measurement. |

Reuse the existing surface, text, controls, motion and color helpers. Keep the animated value, inspection detail and stagger private. Consider sharing a helper within `extended` once a second approved component needs the same behavior. Promote a public component only when its independent use and API are clear.

## Expressive defaults

Resolve `ThemeValues::current(cx)` on each build. Retain a `SurfaceScope` per surface boundary. Use the surface's resolved background for compositing. Apply theme typography explicitly to Rune text and measure with the same scaled font and line-height policy used for drawing.

| Element | Default |
| --- | --- |
| Card | `surface_container_low`, `on_surface`, `LargeIncreased`, 16 dp inset from `MeasurementToken`. |
| Title and total | `TitleMedium` and `HeadlineMediumEmphasized`. Keep the total one accessible phrase. |
| Unit, details and endpoints | `BodySmall`, `LabelMedium` and `LabelSmall`; use `on_surface_variant` for supporting text. |
| Plot | Fill available width. Start with 120 dp above the baseline, 24 dp below when configured, a 1 dp `outline_variant` baseline, 6 dp preferred column gap and 2 dp segment spacing. |
| Segments | `ExtraSmall` resolved at final size. Constrain corners to the available geometry; preserve supported custom treatments and logical direction. |
| Color | Repeat `primary`, `secondary` and `tertiary` from the active scheme in series order. Use `on_surface_variant` for the lower metric. Apply explicit caller overrides to the corresponding bars and swatches. |
| Inspection | `outline` for the column, `primary` for keyboard focus. Use `surface_container_high`, `Medium` and `on_surface` text for the detail surface. |

Use the shared packed-sRGB compositing helper for subdued column colors. Animate emphasis using existing color motion. Keep chart-specific decisions local to this extension.

## Data and layout rules

- Reject duplicate keys, mismatched series lengths, negative or nonfinite values, nonfinite totals, and invalid geometry options. Require a label for a configured lower metric. Distinguish missing values from measured zero.
- Empty columns produce an accessible empty state. A single column remains inspectable without advertising a movable range. Zero values paint no marks. When either maximum is zero, skip division on that scale.
- Scale upper columns by their maximum sum and the lower values by their own maximum. Omit the lower region when unconfigured. Explain the independent scale in the accessible description and guide.
- Measure the plot with a stable key and `Cx::layout_size` or `layout_with`. Use one geometry calculation for drawing, nearest-column picking and overlay targets. Reduce gaps before narrowing bars, keep all sizes nonnegative, and fit spacing within each stack's height. Never fabricate positive values to fill space.
- Resolve standalone paint direction explicitly. Keep logical order, axis labels, picking and keyboard movement consistent in RTL. Recalculate on resize, scale or direction changes without replaying entrance.
- Show the full column label, total, two largest positive contributions and available lower metric. Measure the detail surface with scaled fonts. Prefer the side with sufficient room; if neither side fits, use an inline detail area with reserved space so inspection never moves the plot under the pointer. Allow the header to wrap at narrow widths.

## Rune rendering and interaction

Use an ordinary Rune column for the card. The plot is one keyed, focusable input owner with three visual children:

1. An inert, accessibility-hidden `El::shape_with_live` leaf for the baseline and bars. Reuse the supplied `Shape` buffer and draw at the callback's actual size. Use native rounded rectangles for compatible shapes and preserve path outlines. A fill alone does not clip child drawing; follow [the shape contract](src/shape.rs).
2. An inert inspection outline with `live_rect` and `live_opacity`. Reserve space at the plot edges. Keep its center transparent.
3. One inert detail surface with themed text, `live_offset` and `live_opacity`. Update text and semantics when the inspected column changes. Keep content available through the exit fade.

Use an explicit inspection state machine (`Idle`, `Hovered`, `Scrubbing`, `Keyboard`) with a separately remembered keyboard position. Process events through one transition function. Bind local hover movement with `on_pointer_move_any` and leave with `on_hover_change_any`. Use `on_drag_any` for genuine scrubbing and `.touch_drag_axis(true).claims_drag_axis(true)` for horizontal ownership. Respect cancelled releases and vertical scroll handoff. On release, clear touch or pen inspection; keep mouse preview only while inside. Ignore redundant moves within a column.

Provide a single keyboard stop for the plot. For multiple columns use Rune's adjustable range semantics, `on_step`, `on_step_limit` and `on_set_value`. Support arrows, Home, End and dismissal. Expose the full breakdown to assistive technology, including categories omitted from the compact visual detail. Clear transient inspection on disable, cancellation or removal. Preserve inspection by key when possible and drop stale selections on data replacement.

## Motion and lifecycle

- Start the entrance once on first visibility with `on_intersection_any`. Avoid a threshold that an oversized card cannot reach. Skip the headline entrance on initial display.
- Use `SlowSpatial` for entrance, `DefaultSpatial` for data changes and overlay travel, `FastEffects` for opacity and emphasis, and `FastSpatial` for a changed total. Keep staggering brief and bounded as column count grows. Honor theme curve overrides and synchronize reduced motion on every build.
- Sample a single progress value per column to interpolate both segment heights and offsets. Retarget from the presented geometry during interruptions. Preserve stable series identity; for a new period with compatible columns, morph corresponding display positions. Resolve inspection by data identity independently of visual interpolation.
- Snap the outline and detail to the first inspected position, then glide between columns. Animate the headline only when the total changes. Preserve text shaping and a single accessible value; animate the whole formatted run when individual glyph motion would interfere with shaping.
- Follow [the motion runtime](src/motion/runtime.rs) and [live indicator precedent](src/components/wavy_progress/linear.rs). Advance on scaled `Tx::t`. Stage and validate samples before publication. Bump `LiveRev` once when the drawn plot changes. Bind sampled live values directly. Request a view rebuild only for changed layout, text, semantics or structure.
- Stop wakes when settled, hidden or detached. Keep unfinished motion able to resume after a paused clock. Guard unmount cleanup against a newer attachment and release retained data on `clear`.

## Delivery and acceptance

1. Record the approved selection and defaults in `COMPONENTS.md`. Add the data contract, geometry and themed chart behind `extended`.
2. Add inspection, accessibility and retained motion. Verify empty, single, all-zero and changing datasets, fast reversals, cancellation, and disabled behavior.
3. Add an original example under `demo/src/extended/` using two caller-owned periods, initially Week, with 20 columns. Connect the existing app poll, enable and reset paths. Add `site/content/extended/stacked-bars.md` and register `extendedPreviews` in `site/build.ts`. Update empty-catalog wording and review both catalogs for superseded custom implementations.
4. Run the root formatting and diff checks, and library build, existing tests, Clippy and rustdoc with default features and with `extended`. Build the playground against the local crate and rebuild the site as described in [site/README.md](site/README.md).
5. Verify pointer, touch, vertical scrolling, keyboard and accessibility behavior in the running example. Inspect narrow and wide layouts, fractional display scales, large text, light, dark and custom themes, explicit overrides, RTL, reduced motion and multiple instances. Check idle frame scheduling and confirm static documentation, Markdown, search and API links work without the live playground.
