# Extended components: data visualization

**Approved four-component architecture.** The [catalog](COMPONENTS.md#extended-components) records the selection and defaults.

## Decision

Create **one catalog group, Data visualization**, under **Components → Extended**. Each of its four components has one builder, retained state, defaults object and error type. Import them from `rune_expressive::extended::{…}`. Group by what the reader wants to learn. Share the smaller parts that draw, measure and respond to input.

| Family | Builder | Question it answers | Example composition |
| --- | --- | --- | --- |
| Column charts | `ColumnChart` | How do individual values compare? | Seven daily values, full-height tracks, weekday labels and a date pager. |
| Column charts | `ColumnChart` | How do values compare against a labeled scale? | Twelve monthly values, currency ticks and a period selector. Same builder. |
| Column charts | `ColumnChart::segmented` | What contributes to each total? | Ordered contributions, fixed aggregate, optional independent metric below the baseline. |
| Trend charts | `TrendChart` | How does a measurement change over successive intervals? | A smooth line with an area fill, point marker, vertical guide and period selector. |
| Intensity grids | `IntensityGrid` | Where is activity concentrated across two dimensions? | Seven days by twelve time bands, labeled scale, reported total, change and date menu. |
| Intensity grids | `.cell_layout(IntensityGridCellLayout::Square)` | Which days contributed to a period? | A weekday-by-week calendar with month labels and app-owned ranges. |
| Capacity indicators | `CapacityIndicator::new` | How much of a fixed budget is used, and by what? | Counts, remaining space, selectable categories and an application action. |
| Capacity indicators | `.layout(CapacityIndicatorLayout::Grid)` | How many equal units of that budget are occupied? | The same information and controls in a 16 × 8 field. |

The first two examples differ in axis labels, formatting and the action slot. A second component would duplicate their behavior. A segmented column needs different input and a different headline. An intensity cell represents an independent observation; a capacity cell represents a fraction of one total. These distinctions determine where the public APIs split.

## Material precedents and ownership

The pinned Compose Material3 `1.6.0-alpha03` module at `eb1a68925b0b9759246783c594a7533e600dbc8c` has no matching chart family. The names, chart behavior and dimensions proposed here are original Extended decisions. Use these patterns from the [pinned Material sources](COMPONENTS.md#how-to-read-the-sources):

| Precedent | Application here |
| --- | --- |
| `ShortNavigationBar` and `WideNavigationRail` share [item layout and interaction](src/components/navigation/mod.rs). | Give related views concrete names. Share measurement, selection and drawing where the behavior agrees. |
| [App bars](src/components/app_bar/mod.rs) place related builders in one module with named slots. | Keep both column builders together. Accept a header action; the application composes controls. |
| [Wavy indicators](src/components/wavy_progress.rs) name the geometry first. [Time entry](src/components/time_picker.rs) shares one logical state across presentations. | Name the two capacity presentations explicitly. Reuse the same capacity data, state, legend and accessibility contract when switching. |
| [Segmented list defaults](src/components/list_item/defaults.rs) and [connected groups](src/components/button_group.rs) resolve shapes by position. | Derive outer and inner corners from the active shapes and visible segment order. Keep the semantics of the actual control or plot. |
| [Theme](src/theme.rs) and [motion](src/motion.rs) provide roles. Component defaults decide where to apply them. | Resolve defaults at the call site on every build. Keep extension-specific dimensions and recipes inside Extended. |

Use singular nouns and meaningful qualifiers: `Segmented` describes composition; `Linear` and `Grid` describe geometry. Reserve domain terms such as tokens, steps, dates and revenue for application copy. Keep the `extended` feature opt-in, the [Rune dependency](Cargo.toml) pinned, and the Material catalog and crate-root exports independent of extensions. Write original Rust, examples, prose and artwork under the existing Apache-2.0 license. Preserve existing attribution.

## Code organization

Catalog groups organize guides. Rust modules organize families. Declare the four family modules and re-export their public types in [extended/mod.rs](src/extended/mod.rs). Keep shared implementation private to Extended.

```text
src/extended/
├── mod.rs                  public family modules and sorted re-exports
├── capacity_indicator/     capacity, segments, chip legend, linear and grid layouts
├── column_chart/           single and segmented constructors, vertical layout, segmented detail
├── intensity_grid/         matrix, intensity mapping, legend, two-dimensional navigation
├── trend_chart/            contiguous runs, interpolation, area, guide and marker
└── visualization/          private shared components and geometry, added as used
```

Dependency direction: **family → private visualization helpers → existing foundations, public Material controls and Rune**. Families can use those foundations directly. No family imports a sibling's internals. Keep helpers local until two actual callers need the same contract. Move a helper above `visualization/` only when a second group needs it.

The frame composes ordinary Rune elements. Its caller decides which slots exist; an absent slot reserves no space. For example, a column chart supplies a current value, axis and track plot. A capacity indicator supplies a usage phrase, segment plot and chip row. Both get the same typography, wrapping and motion without a second card around them.

```text
┌───────────────────────────────────────────────┐
│ Title or current label          Header action │
│ Value  Unit  Supporting text                  │
│                                               │
│ Optional axis  │ Plot and inspection overlays │
│                │ Optional interval labels     │
│ Optional inline detail or legend              │
└───────────────────────────────────────────────┘
```

### What to share

| Shared part | Contract | Consumers |
| --- | --- | --- |
| [Frame and headline](src/extended/visualization/frame.rs) | Themed surface, wrapping title/action row, formatted value and unit, empty content. | All four components. |
| Plot lifecycle | Per-instance key, visibility, mount generation, redraw revision, pending poll and teardown. | Each family owns its data and scene. |
| [Motion helpers](src/extended/visualization/motion.rs) | Retarget from the displayed sample, stage a sample, validate and publish. Reuse `AnimatedValue`. | All four. Keep stagger policy, curve construction and cell changes local. |
| [Bands](src/extended/visualization/geometry.rs) | Logical index ↔ physical center, width, gap compression and nearest index. | Columns and trends. |
| Point inspection | Remember the keyboard cursor separately from pointer preview. Resolve steps, limits, dismissal, cancellation and key remapping. | Single columns and trends. Segmented columns have their own release and detail behavior. |
| [Mark and swatch](src/extended/visualization/paint.rs) | Append a resolved shape to the supplied Rune buffer at final bounds. Use the same shape and color for a corresponding key. | Columns, intensity cells and capacity segments. |
| Segment insets and accents | Taper each inset to the minimum of half the gap, a quarter of the span and the adjacent room. Resolve an ordered accent, optional override and subdued color. | Segmented columns and linear capacity. Each painter maps the result to its own axis. |
| Cell layout | Fit rows and columns into measured bounds, account for gaps, mirror columns once, and map points back to cells. | Intensity uses rectangular cells in row order; capacity uses squares filled down columns. |

Keep data validation, scale selection, summaries, legend semantics, interaction rules and animation targets with the family. Avoid a public `Chart` trait, a chart-kind switch, an orientation flag, a global chart theme and an all-purpose configuration struct.

**Where the vertical and horizontal layouts meet:** both column presentations use the same band placement. Single columns draw a background track. Segmented columns separately place their lower metric. Linear capacity shares the one-dimensional inset function and mark painter. A value of 30 can fill the tallest of several columns while using only 30% of a budget of 100. The scale belongs to the caller of the geometry function.

## Public API

Use a short-lived builder borrowing the input slice, a retained state per mounted instance and window, fallible `view_with_state(cx, &state)`, `state.poll(tx)` and `state.clear()`. Keep only owned data needed for current rendering, events and an interrupted transition. Stable keys identify data independently of translated labels and indices.

| Builder and input | Retained state | Defaults and error type |
| --- | --- | --- |
| `ColumnChart::new(&points)` | `ColumnChartState` | `ColumnChartDefaults`, `ColumnChartError` |
| `ColumnChart::segmented(&series, &columns)` | `ColumnChartState` | `ColumnChartDefaults`, `ColumnChartError` |
| `TrendChart::new(&points)` | `TrendChartState` | `TrendChartDefaults`, `TrendChartError` |
| `IntensityGrid::new(&rows, &columns, &values)` | `IntensityGridState` | `IntensityGridDefaults`, `IntensityGridError` |
| `CapacityIndicator::new(capacity, &segments)` | `CapacityIndicatorState` | `CapacityIndicatorDefaults`, `CapacityIndicatorError` |

- `ChartLabel`: key, full label and optional short label. `ChartPoint` pairs a label with one nonnegative, finite `f64`. `ChartPoint::new(key, label, value)` and `ChartPoint::missing(key, label)` keep simple call sites short. Columns and trends accept the same slice. Declare these shared input types in `visualization/mod.rs` and re-export them directly from `extended`; keep the module private.
- `ColumnSeries`: key, label and optional color. `SegmentedColumn`: key, full and optional short label, ordered `f64` values and optional `.below(value)`. Keep existing constructors and overrides.
- Grid axes each take a `ChartLabel` slice. Values are row-major `Option<f64>` entries. The pair of row and column keys identifies a cell.
- `CapacitySegment`: key, label, exact `u64` count and optional color. The unit can be bytes, minutes, tokens or another count. Keep order stable; the caller supplies the capacity.

All builders accept `.title(…)`, `.header_action(El)` and `.enabled(…)`. Use `.unit(…)` and `.format_value(…)` where a number is displayed. Keep formatting callbacks typed to the input. Support localized phrases for totals, missing data, empty content and exact accessible values. Reformat when locale changes even if geometry is unchanged.

Each `*Defaults` exposes dimensions and role resolvers specific to that family. Share the frame defaults privately. Allow `.color(…)` for a single series or the grid accent, per-series or per-segment overrides in categorical views, `.gap(…)` for columns and `.plot_height(…)` for the new single-value and trend plots. Validate dimensions in logical dp. An override affects only its named property. Keep resolved styles private until a caller needs a reusable group of overrides.

**Call sites.** The same observations can drive two views. Retain independent state for each visible plot.

```rust
let daily = ColumnChart::new(&sessions)
    .title("Listening time")
    .unit("min")
    .current_key("thu")
    .header_action(week_pager)
    .view_with_state(cx, &state.daily)?;

let visits = ColumnChart::segmented(&series, &columns)
    .title("Trail visits")
    .below_label("Cancellations")
    .view_with_state(cx, &state.visits)?;

let trend = TrendChart::new(&sessions)
    .title("Listening time")
    .unit("min")
    .maximum(120.0)
    .value_ticks(&[0.0, 30.0, 60.0, 90.0, 120.0])
    .header_action(period_group)
    .view_with_state(cx, &state.trend)?;

let activity = IntensityGrid::new(&days, &time_bands, &counts)
    .title("Listeners")
    .summary("1,260")
    .supporting_text("+4%")
    .header_action(range_trigger)
    .view_with_state(cx, &state.activity)?;

let usage = CapacityIndicator::new(128_000, &segments)
    .title("Writing context")
    .unit("tokens")
    .header_action(summarize_or_undo)
    .view_with_state(cx, &state.usage)?;
```

### Control composition

The app owns period selection, paging, filters, aggregates, business operations, localization and independent action enablement. It builds, polls and clears the header controls. A display-only change such as “+4%” is supporting text; the application determines its meaning. Use these existing APIs:

- Previous and next: two labeled [IconButton](src/components/icon_button.rs) actions and a themed date label. Disable each at its own limit.
- Mutually exclusive periods: [ButtonGroup::connected](src/components/button_group.rs) with `view_single_select` and `ToggleButton`. Retain the group and respect minimum member widths. Move it to its own row when space is tight.
- Range choice: a button trigger and [DropdownMenuPopup](src/components/menu/mod.rs) with selectable items. Mount the popup at the window root, outside the scrolling card.
- Summarize and Undo: [Button](src/components/button.rs) with retained interactions. The application replaces the slice when the operation succeeds. The indicator never edits content or stores an undo history.

## Family behavior

### Column and trend charts

Use equally spaced ordered intervals. Reserve one band per key even for a missing measurement. Use zero as the lower bound and the largest present value as the upper bound unless the caller supplies a positive `.maximum(…)`. Reject a maximum below the data. With all zero values, draw zero without division. Show category labels by default. Optional `.value_ticks(…)` supplies ordered, finite, in-range values and `.format_tick(…)` can abbreviate them. Position ticks by numerical value, including uneven intervals. Reserve a measured leading gutter only when needed.

At rest, show `.current_key(…)` or the last measured point when omitted or stale. If every interval is missing, keep the labels and show “No measurement”. Keep the chart title available to accessibility while displaying the current interval label and value. Resolve inspection in this order: active gesture or keyboard navigation, hover, last completed touch selection, resting key. A completed tap or horizontal touch scrub holds the inspected key. Dismiss it on a repeat tap, Escape, a changed resting key or removal of the interval. Preview never writes the application's resting key.

- **Column:** give each measured interval a neutral full-height track. Scale the foreground from the bottom. Outline the whole current track, including for zero. Leave a missing band empty. Keep the filled height independent of hover and focus.
- **Trend:** draw one smooth, shape-preserving piecewise cubic through each contiguous run. Compute monotone tangents between extrema, flatten slopes at reversals and flat intervals, and constrain the curve between adjacent samples. Use a straight segment for two points and a marker for one. Close each fill separately to zero. Never bridge gaps. Target the nearest interval with the guide; keep the marker on the curve during travel. At a missing interval hide the marker and report the missing status. Use `Path::cubic_to`, `Shape::stroke_path`, `ShapeGradient::linear`, `fill_path_gradient` and a dashed `StrokeStyle` on the guide. Construct paths at final drawing size.

### Segmented column chart

Scale each upper stack by the largest column total. The headline sums all upper values. The optional lower region has its own maximum and requires a label; missing and zero remain distinct. Draw series in supplied order from the baseline up. Keep endpoint labels and omit full-height tracks.

Inspection keeps the total visible and shows the column label, sum, two largest positive contributions in stable tie order and any lower value. Expose the complete breakdown to accessibility. Use an inline reserved detail area when a side overlay will not fit. Keep the existing hover, horizontal scrub, release, keyboard and dismissal behavior. The new single-value chart may share its geometry without inheriting this detail surface.

### Intensity grid

Validate `rows × columns` with checked arithmetic against the supplied length. Accept nonnegative finite measurements and explicit gaps. Fill rows top to bottom, columns from logical start. Keep missing cells blank and measured zero visible. The application supplies any summary and delta: summing unique visitors across time bands can count the same person repeatedly. Keep that summary visible and reserve a separate line for the inspected row, column and exact value.

**Intensity encoding:** use five levels derived from the active `primary` accent and `surface_container_highest`. Level zero represents zero. For positive values use `ceil(4 × (value / maximum))` bounded to 1–4. Composite the accent at `level / 4` of its alpha over the base using the [packed color helper](src/color.rs). Use the same calculation for the legend and cells. The maximum defaults to the largest present value; allow a fixed positive maximum covering the data across periods. With an automatic maximum of zero, show only the zero level and label it. Include localized scale endpoints and exact values on inspection. No stored swatch palette or automatic color choice.

### Capacity indicators

Reject zero capacity, checked-sum overflow and totals above capacity. Form cumulative counts in integer space before converting to layout coordinates. Empty or all-zero data leaves all capacity available. Keep zero-count categories in the legend. Unused space is a distinct noninteractive remainder. It has no chip. A full budget has no remainder.

- **Linear:** divide the width by capacity, preserve category order and taper gaps only between visible spans. Pin the final endpoint to the allocated width. Mirror after computing logical boundaries. Interpolate all boundaries with one clamped progress sample so they stay ordered. Pick from the displayed spans, excluding gaps and unused space. Subpixel segments remain available through chips.
- **Grid, optional:** use 128 equal positions. For a cumulative count `b`, the boundary is `round(b × 128 / capacity)` with widened integer arithmetic. Adjacent boundaries allocate cells without accumulating rounding errors. Fill down each column from logical start. Center equal square bounds with device-pixel gaps. Animate only changed ownership with one bounded stagger. A category may round to zero cells. Keep exact counts in the readout and chips. Preserve selection by key on a presentation switch and replace incompatible geometry immediately.
- **Both:** at rest show usage and capacity as one localized phrase, such as “96,000 of 128,000 tokens”. Hover or keyboard focus temporarily previews a category's name and count. A completed plot tap or chip activation pins it; repeating clears it. Preview overrides a pin until leave or blur. Escape clears inspection and suppresses immediate re-entry until a new interaction. Chips show checked state only for a pin. Keep visual widths stable while inspecting.

Example: a writing window has 128,000 tokens. History, sources and instructions use 64,000, 24,000 and 8,000. Reducing history to 16,000 takes usage from **96,000 (75%) to 48,000 (37.5%)**. The last two spans retain their widths and move toward the start. Undo reverses the transition. The optional grid shows 96 then 48 occupied cells.

## Expressive defaults

Read `ThemeValues::current(cx)` on every build. Use one retained `SurfaceScope` per surface and `TextStyleScope` per text boundary. Use the resolved surface background for compositing. Respect nested themes, system text scaling, logical direction and overrides. Preserve the existing segmented defaults.

| Element | Default and sizing |
| --- | --- |
| Frame | `surface_container_low`, `on_surface`, `LargeIncreased`, zero added tonal elevation, `Space200` inset (16 dp), `Space100` section gap (8 dp). |
| Text | `TitleMedium` heading, `HeadlineMediumEmphasized` value, `BodySmall` unit, `LabelSmall` axes, `LabelMedium` legend and `LabelMediumEmphasized` detail heading. Supporting text uses `on_surface_variant`. A reported change uses `secondary_container` with `on_secondary_container` and explicit signed text. |
| Inspection | `outline` for the inspected bounds, `primary` for keyboard focus. Use a visible outline or marker plus text. Segmented details retain `surface_container_high`, `Medium` and `Space125` padding (10 dp). |
| Columns | Retain the existing 120 dp plot height above the baseline. Use `Space50` plot inset (4 dp), `Space75` preferred column gap (6 dp). Single columns use `Small`, `primary` and `surface_container_highest` tracks. |
| Segmented columns | `ExtraSmall`, `Space25` inner spacing (2 dp), 1 dp `outline_variant` baseline, optional `Space300` lower region (24 dp) in `on_surface_variant`. Preserve explicit series and lower overrides. |
| Trend | Same 120 dp data height. `primary` 2 dp stroke with round joins, `primary_container` fading to transparent toward zero, 1 dp `outline_variant` guide, `Full` marker with `Space125` diameter and a contrasting surface ring. Reserve marker clearance at edges. |
| Intensity grid | `ExtraSmall` cells, `Space50` preferred gaps. Start at `Space300` row height and grow with measured labels. Fit column widths to the remaining plot. Align the legend at logical end and wrap below the plot. |
| Capacity | `Space500` linear visual (40 dp), `Space25` preferred gaps, `Small` outer and `ExtraSmall` inner corners. Use the inner shape's treatment and copy exterior corner sizes for the first and last visible spans. Optional cells use `Full`. Remainder uses `outline_variant`. |
| Categories | Cycle `primary`, `secondary`, `tertiary` in caller order. An override affects that mark and its swatch alone. Labels distinguish repeated colors. Use tonal [FilterChip](src/components/chip.rs) controls with leading swatches, `Space75` wrapping gap and one retained `ChipState` per capacity key. |

Use [MeasurementToken](src/layout.rs) for spacing, [shape roles](src/shape.rs) at final positive bounds and [typography](src/typography.rs) for measurement and drawing. Component dimensions remain local. No new theme slots, global tokens, size tiers, palettes or alternate appearance modes. Preserve cut and custom shapes. A fill provides no child clip, shadow or shape hit test. Document the existing rectangular inspection outline for shapes Rune's native border cannot represent.

### Responsive layout

Measure the keyed plot with `Cx::layout_with` and render at the drawing callback's actual size and scale. Fit the action using normal wrapping layout. Reserve the measured readout height across likely labels so moving the cursor cannot move its own target. Use identical scaled fonts and rounded line heights for measurement and rendering. Invalidate measurements when labels, locale, font, scale or width change.

Fit short labels before thinning at a regular stride. Retain endpoints when they fit; preserve full names in the readout and accessible text. Compress gaps before sacrificing data width. Fit grid labels without deleting cells or reordering data. Keep the segmented chart's existing endpoint policy. Place logical start labels, points, overlays and hit regions consistently in RTL. Rune mirrors element layout; resolve standalone paint direction explicitly. Maintain at least 48 dp actual interactive targets for controls and the plot owner, independently of [minimum layout reservation](src/layout.rs). Center the 40 dp capacity visual inside that target.

## Rendering, motion and accessibility

The public Rune APIs at `6e57ad774e94b3409cd24ba138678b43e7e9ff5a` cover the planned rendering and semantics. The separate Rune Kit chart module owns its own styling and hover model; its scale and frame helpers are private. Use Rune's drawing and input primitives directly. No dependency or renderer changes are planned.

1. **Validate before replacement.** Reject blank labels or keys, duplicate keys within a dimension, invalid counts, nonfinite totals, invalid colors, unsupported geometry and inconsistent ticks. A missing observation differs from zero. Show a localized empty state for an empty observation set. Preserve the last valid state on failure. Reconcile surviving keys, retire removed controls and clear invalid previews. Keep data changes separate from label, style and size updates.
2. **Draw once per plot.** A keyed input owner contains one inert `El::shape_with_live` drawing leaf, hidden from accessibility. Reuse the supplied `Shape` buffer. Use live rectangle, offset and opacity bindings for independent overlays. Share presented geometry between marks, overlays and picking. Publish validated changes before bumping `LiveRev` once outside paint. Keep formatting, sorting and measuring off the per-frame paint path.
3. **Apply the [motion runtime](src/motion/runtime.rs).** Queue targets from a build until a `Tx` exists. Use `animate_to_tx`, scaled `Tx::t`, the active `MotionScheme` and direct live bindings. Preserve finite curve overrides. Retarget from the presented frame. Keep numerical interpolation bounded to valid data geometry. Validate samples and velocities together before publication. Snap on reduced motion, including changes mid-transition.
4. **Schedule only active work.** Use `on_intersection_any` and window visibility to suspend drawing work offscreen. Request a poll on return. Guard `on_unmount_any` against stale generations. Unfinished paused motion can resume. Stop wakes when settled or detached. Poll every retained child control and combine rebuild flags. Rebuild for changed text, semantics, structure or layout; keep paint-only frames live.

| Change | Motion |
| --- | --- |
| Entrance | Keep the existing segmented `SlowSpatial` stagger on first visibility. Single columns rise together with `SlowSpatial`. Trend, intensity and capacity show measured data at rest on first paint. |
| Data | `DefaultSpatial` for column heights, trend positions and capacity boundaries. `DefaultEffects` for changed intensities. Interpolate compatible points in normalized space. Break lines at missing values. Replace incompatible topology without inventing intermediate observations. Preserve the existing positional period transition for compatible segmented series. |
| Inspection | Place the first indicator immediately. Use `DefaultSpatial` for subsequent travel, `FastEffects` for fading detail and emphasis. Keep the grid's intensity scale legible during inspection. |
| Readout | `FastSpatial` for a short offset and `FastEffects` for opacity. Animate one shaped run for localized text. During rapid scrubbing update the value immediately. Keep one semantic phrase. Defer digit-by-digit effects and blur. |

### Input contracts

- **Columns and trends:** one keyboard stop. For multiple intervals use the existing adjustable index with `range_value`, step, limit and set-value handlers. Home/End follow data order. Let Rune mirror horizontal steps once. Expose a single interval as a group. Use local hover, genuine horizontal scrubbing and vertical scroll handoff. Keep keyboard position separate from hover. Clear transient input on cancellation, window focus loss, disable or removal.
- **Intensity grid:** one focusable `grid`, real keyed `row` and `gridcell` semantics, row and column counts, one-based indices and `active_descendant`. Use non-tabbable semantic cells aligned to the plot; they need no separate drawing, gesture handlers or animation clocks. Arrows move in two dimensions, Home/End within the row. Include both full labels and exact value or missing status. Use hover and completed taps; preserve vertical scrolling. `chain_on_background_press` preserves an existing focusable owner.
- **Capacity:** expose the committed usage as a read-only `meter` with `range_value` and exact `a11y_value` text, including counts beyond floating-point integer precision. Keep chip controls as siblings of that semantic node. Use `on_background_press` and `Tx::press_point` for plot taps without a second tab stop. Chain hover and focus handlers on each chip, preserving native activation, indication and checked semantics. No per-cell control for the optional capacity grid.
- **All:** hide decorative duplicates. Announce committed changes politely where useful. Avoid live announcements on pointer movement or each animation sample. Escape handles only active inspection. Disabling inspection leaves data readable and action enablement caller-owned.

## Acceptance checks

1. **Segmented columns:** verify the three-day example: 120 total, upper maximum 50, lower maximum 3. Preserve the Week demo with 20 columns.
2. **Single columns:** check daily and monthly compositions, measured labels, missing versus zero, fixed scale, wrapping controls and stable inspection.
3. **Trends:** check monotonic runs, plateaus, isolated points, gaps, gradient bounds, interrupted changes and guides at both ends.
4. **Intensity:** check a 7 × 12 grid, zero, missing cells, constant data, scale boundaries, keyboard navigation, screen readers and summary independence.
5. **Capacity:** check empty, full, subpixel and over-budget cases, exact counts, keyboard chip selection, rapid undo and category replacement. Verify non-divisible capacities, changed-cell motion, interrupted reversal and selection across layout switches.

## Catalog and verification checklist

- **Library:** review [README](README.md), [crate docs](src/lib.rs), exported paths and internal keys. Follow [root checks](AGENTS.md#library-checks) in both feature configurations. Use existing tests. Leave new test work and dependency changes outside this plan.
- **Playground:** follow [demo guidance](demo/AGENTS.md). Replace the single example's generic `Controls` and `Selection` re-exports with family-scoped names as examples arrive. Keep original data under `demo/src/extended/`. Wire every mounted state into [poll, reset and enablement](demo/src/lib.rs). Update [host text](demo/index.html). Audit existing custom UI for public replacements.
- **Site:** follow [site guidance](site/AGENTS.md). Reuse the catalog grouping logic in [catalog.ts](site/catalog.ts) for Extended entries and render a Data visualization section in [pages.ts](site/pages.ts). Keep the existing catalog switch. Use one guide per implemented family: `column-charts`, `trend-charts`, `intensity-grids`, `capacity-indicators`. Register the actual rustdoc symbol and family module in [previews.ts](site/previews.ts). Derive original static previews from the same roles and dimensions in [previews.css](site/styles/previews.css). Update the [Extended overview](site/content/extended.md). List only shipped builders.
- **Links:** check each guide in navigation, search, sitemap and `llms.txt`. Verify root and base-path hosting without JavaScript.
- **Release checks:** [build the playground and site](site/README.md) against the local crate, including the metadata override and fresh generated docs and web artifacts. Check keyboard, pointer, touch, scroll cancellation, screen readers, multiple instances, narrow widths, large and bidirectional text, fractional scale, light/dark and custom schemes, cut shapes, live theme changes, reduced motion, reversals, offscreen resume, idle scheduling and unmount. Headless checks alone cannot establish rendering or accessibility quality.
