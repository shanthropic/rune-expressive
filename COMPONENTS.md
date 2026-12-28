# Rune Expressive components

Only components selected in the [Material](#material-components) or [Extended](#extended-components) catalog are in scope. **Wait for an explicit implementation request.** Apply the documented defaults to the requested components and stop when the request is complete. Change the selection or its defaults only at the user's request.

## Material components

**27 selected** · [26 added](#added) · [1 deferred](#deferred) · [Defaults and sources](#selected-components)

The default [Material catalog](src/components/mod.rs) covers official Material APIs, sample compositions and specifications, including designs without a matching Compose API. Extended FABs belong here.

### Added

| Component | Public API | Guide |
| --- | --- | --- |
| Buttons | [`Button`](src/components/button.rs) | [Styles and sizes](site/content/components/buttons.md) |
| Icon buttons | [`IconButton`, `IconToggleButton`](src/components/icon_button.rs) | [Styles, widths and toggles](site/content/components/icon-buttons.md) |
| Split buttons | [`SplitButtonLayout`](src/components/split_button.rs) | [Independent actions](site/content/components/split-buttons.md) |
| Button groups | [`ButtonGroup`, `VerticalButtonGroup`](src/components/button_group.rs) | [Layout and selection](site/content/components/button-groups.md) |
| Floating action buttons (FABs) | [`MediumFloatingActionButton`](src/components/fab.rs) | [Sizes and defaults](site/content/components/floating-action-buttons.md) |
| Extended FABs | [`SmallExtendedFloatingActionButton`](src/components/fab.rs), [`MediumExtendedFloatingActionButton`](src/components/fab.rs), [`LargeExtendedFloatingActionButton`](src/components/fab.rs) | [Sizes and content](site/content/components/extended-fabs.md) |
| FAB menu | [`FloatingActionButtonMenu`](src/components/fab/menu.rs), [`FloatingActionButtonMenuItem`](src/components/fab/menu.rs), [`ToggleFloatingActionButton`](src/components/fab/toggle.rs) | [Items and motion](site/content/components/fab-menu.md) |
| Loading indicator | [`LoadingIndicator`](src/components/loading_indicator.rs), [`ContainedLoadingIndicator`](src/components/loading_indicator.rs) | [Morphs and progress](site/content/components/loading-indicators.md) |
| Progress indicators | [`LinearWavyProgressIndicator`](src/components/wavy_progress/linear.rs), [`CircularWavyProgressIndicator`](src/components/wavy_progress/circular.rs) | [Waves and progress](site/content/components/wavy-progress.md) |
| Lists | [`SegmentedListItem`](src/components/list_item.rs) | [Segmented rows](site/content/components/lists.md) |
| Radio button | [`RadioButton`](src/components/radio_button.rs) | [Single selection](site/content/components/radio-buttons.md) |
| Divider | [`HorizontalDivider`](src/components/divider.rs), [`VerticalDivider`](src/components/divider.rs) | [Dividers](site/content/components/dividers.md) |
| Switches | [`Switch`](src/components/switch.rs) | [Independent settings](site/content/components/switches.md) |
| Menus | [`DropdownMenuPopup`](src/components/menu/mod.rs), [`DropdownMenuGroup`](src/components/menu/group.rs), [action, checkable and selectable items](src/components/menu/item.rs), [`ExposedDropdownMenuBox`](src/components/menu/exposed.rs) | [Vertical menus and exposed dropdowns](site/content/components/menus.md) |
| Navigation bar | [`ShortNavigationBar`](src/components/navigation/bar.rs), [`ShortNavigationBarItem`](src/components/navigation/mod.rs) | [Bar arrangements](site/content/components/navigation-bar.md) |
| Navigation rail | [`WideNavigationRail`](src/components/navigation/rail.rs), [`ModalWideNavigationRail`](src/components/navigation/rail.rs), [`WideNavigationRailItem`](src/components/navigation/mod.rs) | [Expansion and modal presentation](site/content/components/navigation-rail.md) |
| App bars | [`TopAppBar`, `MediumFlexibleTopAppBar`, `LargeFlexibleTopAppBar`, `TwoRowsTopAppBar`](src/components/app_bar/top.rs), [`FlexibleBottomAppBar`](src/components/app_bar/bottom.rs), [`AppBarRow`](src/components/app_bar/row.rs) | [App bars and scrolling](site/content/components/app-bars.md) |
| Bottom sheets | [`BottomSheet`, `ModalBottomSheet`](src/components/bottom_sheet/mod.rs), [`SheetState`](src/components/bottom_sheet/state.rs) | [Sheet states and dismissal](site/content/components/bottom-sheets.md) |
| Text fields | [`TextField`, `OutlinedTextField`, `SecureTextField`, `OutlinedSecureTextField`, `ConnectedTextFields`](src/components/text_field.rs) | [Editing and connected fields](site/content/components/text-fields.md) |
| Search | [`SearchBar`](src/components/search.rs), [`ExpandedFullScreenContainedSearchBar`, `ExpandedDockedSearchBarWithGap`](src/components/search/expanded.rs) | [Search presentations](site/content/components/search.md) |
| Toggle buttons | [`ToggleButton`](src/components/toggle_button.rs) | [Styles and checked state](site/content/components/toggle-buttons.md) |
| Chips | [`FilterChip`, `ElevatedFilterChip`, `InputChip`](src/components/chip.rs) | [Selection and content](site/content/components/chips.md) |
| Floating toolbars | [`HorizontalFloatingToolbar`, `VerticalFloatingToolbar`](src/components/floating_toolbar.rs) | [Expansion and overflow](site/content/components/floating-toolbars.md) |
| Scroll field | [`ScrollField`, `ScrollFieldState`](src/components/scroll_field.rs) | [Wrapping and snapping](site/content/components/scroll-field.md) |
| Time pickers | [`TimePicker`, `TimeInput`, `TimeScroll`](src/components/time_picker.rs), [`VibrantTimePickerDialog`](src/components/time_picker/dialog.rs) | [Time entry and dialogs](site/content/components/time-pickers.md) |
| Pull-to-refresh | [`PullToRefreshBox`, `PullToRefreshState`](src/components/pull_to_refresh.rs) | [Pull gestures and refresh](site/content/components/pull-to-refresh.md) |

### Deferred

**Side sheets** remain in scope. The pinned Compose Material3 module has no `SideSheet` API. See the [side sheet specification][side-spec] for presentation and logical edges.

### How to read the sources

Use the latest Expressive or modern API in [AndroidX Material3 `1.6.0-alpha03`][m3], pinned at `eb1a68925b0b9759246783c594a7533e600dbc8c` in [src/lib.rs](src/lib.rs). The links below work without the gitignored, read-only `sources/` checkouts. For local lookup, open `sources/androidx/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/`.

- **When an Expressive variant exists, use it exclusively.** Check the exact overload, its defaults, the [tokens][tokens] it consumes, and the [samples][samples]. Look for `@material3expressive` and [catalog examples][catalog] marked `isExpressive = true`. Some designs require explicit styling on a shared API. Use an experimental API when it provides the current design. Skip deprecated, hidden, and legacy overloads even if they carry an Expressive annotation.
- Follow the component's actual behavior. For example, the Expressive FAB menu uses `FabMenuBaselineTokens` internally. A shared token name does not authorize a baseline variant. Never expose a baseline or old design as a default, option, or fallback.
- Use shared APIs only for selected components without a separate Expressive variant at this pin: bottom sheets, divider, radio button and switches. Apply the [Expressive theme][theme] and the component's own defaults.
- A slot, sample, or internal dependency does not expand the selection. Reuse existing foundations or accept caller content. For example, a split button can expose a trailing action without implementing a menu. Apply the vertical menu rule to overflow menus too, even where an upstream sample or component uses `DropdownMenu`.

The short navigation bar and wide navigation rail share [item measurement, indication and selection motion][navigation-item].

### Selected components

Component names link to the implementation references. The Kotlin names identify the behavior to reproduce with public Rune APIs.

| Component | Default and source guidance |
| --- | --- |
| [Button groups][groups] | Use `ButtonGroup` with `animateWidth` for press expansion and neighbor compression. The default expansion ratio is 15%. For connected rows use the leading, middle, and trailing [connected shapes][connected] and `ConnectedSpaceBetween`. Exclude the old segmented button control. Compose [vertical connected groups][vertical-group] from toggle buttons with rounded outer ends and single-selection semantics. |
| [Buttons][buttons] | Use the `ButtonShapes` overloads for filled, elevated, filled tonal, outlined, and text buttons. Resolve resting and pressed shapes by size with [ButtonDefaults][button-defaults]. Press motion uses `DefaultEffects`. Exclude single-shape overloads. |
| [Extended FABs][extended] | Use `SmallExtendedFloatingActionButton`, `MediumExtendedFloatingActionButton`, or `LargeExtendedFloatingActionButton`. The [text and icon overloads][extended-icon] default to expanded. The [small implementation][extended-type] uses `TitleMedium` even though its [token table][extended-token] says `LabelLarge`. [Animate expansion and collapse][extended-motion] with `FastSpatial` for width and `FastEffects` for label opacity. |
| [FAB menu][fab-menu] | Use `FloatingActionButtonMenu` with `ToggleFloatingActionButton` and staggered `FloatingActionButtonMenuItem` actions. Align to the logical end by default. Keep the Expressive action list at all widths. |
| [Floating action buttons (FABs)][fab] | `MediumFloatingActionButton` is the explicitly Expressive entry at this pin. Follow its [80 dp minimum size and 28 dp icon][fab-size], shape, and elevation defaults. Support [animated visibility][fab-visibility] with alignment, scale and opacity. |
| [Icon buttons][icons] | Use `IconButtonShapes` overloads for standard, filled, filled tonal, and outlined actions. The [size helpers][icon-sizes] default to uniform width and also define narrow and wide widths. Accept icon content from the caller. Support standalone [icon toggles][icon-toggles] in all four styles using `IconToggleButtonShapes`, checked colors and caller-owned state. |
| [Split buttons][split] | Use `SplitButtonLayout` with independently actionable leading and trailing buttons. Follow `SplitButtonDefaults` for size-dependent inner corners, spacing, and optical centering. Reserve minimum size on the parent. |
| [Toggle buttons][toggles] | Use `ToggleButton`, `ElevatedToggleButton`, `FilledTonalToggleButton` and `OutlinedToggleButton`. Default to small and support all five sizes. Use size-specific `ToggleButtonShapes` and `FastSpatial` for pressed and checked transitions. The caller owns the checked state. |
| [Floating toolbars][toolbars] | Use `HorizontalFloatingToolbar` or `VerticalFloatingToolbar`, with or without a FAB. Support expansion, scrolling and overflow through vertical menus. Default the FAB to the logical end horizontally or bottom vertically. |
| [Loading indicator][loading] | Use `LoadingIndicator` or `ContainedLoadingIndicator` with the [official morph sequences][polygons]. Determinate progress morphs a rotated circle into `SoftBurst`. Indeterminate loading cycles through seven shapes with the component's [spring and rotation][loading-motion]. |
| [Progress indicators][progress] | Use `LinearWavyProgressIndicator` and `CircularWavyProgressIndicator` for determinate and indeterminate progress. Preserve the [default amplitude function][amplitude], including its zero targets at or below 10% and at or above 95%. Exclude the flat variants. |
| [Pull-to-refresh][refresh] | Use `PullToRefreshBox` with `enabled` and `threshold` (80 dp by default). Share `PullToRefreshState` with the [morphing loading indicator][refresh-indicator]. Explicitly replace the default spinner. Follow the [scroll and release behavior][refresh-scroll] and document any Rune gesture handoff limits. |
| [Navigation bar][bar] | Use `ShortNavigationBar` and `ShortNavigationBarItem`. Default to equal item weights and icons above labels. Centered arrangement and start icons belong to the same API. Exclude the older `NavigationBar` family. |
| [Navigation rail][rail] | Use `WideNavigationRail` with `contentPadding` and [WideNavigationRailItem][rail-item] with `indicatorPadding`. [State starts collapsed][rail-state]. Icons move from top to start on expansion. Use [ModalWideNavigationRail][modal-rail] for modal presentation. Exclude the older `NavigationRail` family. |
| [Bottom sheets][bottom] | `BottomSheet` renders in the layout without an automatic scrim. [ModalBottomSheet][modal] owns the scrim and focus. Use [rememberBottomSheetState][sheet-state] with `initialValue` and `enabledValues` for both. Skip the deprecated modal and standard state factories. |
| [Side sheets][side-spec] | Selected, with a source gap. The pinned Compose Material3 module has no `SideSheet` API. Use the official side sheet specification to verify the requested presentation and logical start/end behavior. Use [the web port][side-web] in `sources/material/src/components/side-sheet/` for comparison only. Do not substitute a navigation rail or drawer. |
| [App bars][app-bars] | Use the `TopAppBar` overload with subtitle and title alignment, [MediumFlexibleTopAppBar][medium-bar], [LargeFlexibleTopAppBar][large-bar], or [TwoRowsTopAppBar][two-rows]. For bottom placement use [FlexibleBottomAppBar][bottom-bar]. Skip the older fixed layouts. Use [AppBarRow][app-bar-row] for adaptive action overflow into a vertical menu. |
| [Lists][lists] | **Segmented lists by default.** Use `SegmentedListItem`, `segmentedColors()`, [`segmentedShapes(index, count)`][list-shapes], and `ListItemDefaults.SegmentedGap`. Apply the correct outer corners for a single item and for the first and last items. Exclude the old `headlineContent` API. |
| [Divider][divider] | Use `HorizontalDivider` or `VerticalDivider` with `DividerDefaults` (1 dp, `outlineVariant`). Skip the deprecated `Divider` alias. |
| [Menus][menus] | **Vertical menus by default.** Use `DropdownMenuPopup` with `DropdownMenuGroup` and [position-dependent group and item shapes][menu-shapes]. Use the `shape` overload of `DropdownMenuItem` for actions, `CheckableDropdownMenuItem` for checks, and `SelectableDropdownMenuItem` for selection. Exclude baseline `DropdownMenu` and legacy items, including in overflow. Anchor [exposed dropdowns][exposed] to Expressive text fields using typed `menuAnchor`, matching anchor width by default. |
| [Text fields][fields] | Default to filled `TextField`. For filled and [outlined][outlined-field] fields, explicitly set [`roundedShape`, `tonalColors()` and `TextFieldLabelPosition.Inside()`][field-style] using the matching defaults object. Apply the same styles to [SecureTextField and OutlinedSecureTextField][secure-fields]. Use a 56 dp minimum height. Exclude underlines and cutout labels. For [connected fields][connected-fields] use 12 dp outer corners, 4 dp inner corners and 2 dp gaps. |
| [Search][search] | Share `SearchBarState` and the input field between the collapsed `SearchBar` and expanded results. Pair `ExpandedFullScreenContainedSearchBar` with `rememberContainedSearchBarState`, or [ExpandedDockedSearchBarWithGap][docked] with `rememberSearchBarWithGapState`. Exclude divided and deprecated search APIs. |
| [Chips][chips] | Use the `ChipShapes` overloads of `FilterChip`, [ElevatedFilterChip][elevated-chip] and [InputChip][input-chip] with tonal colors. Animate between resting, pressed and selected shapes. Exclude single-shape overloads, assist and suggestion chips. |
| [Scroll field][scroll-field] | Use `rememberScrollFieldState` and the `ScrollField` overload with `contentDescription` and `fieldAccessibilityDescription`. Preserve wrapping, snapping, selection animation and configurable fling behavior for numbers, units and time. |
| [Time pickers][time] | Use the `TimePickerShapes` overloads of `TimePicker`, `TimeInput` and `TimeScroll` with vibrant colors. Share state across [switchable and uncontained modes][time-modes]. Use [VibrantTimePickerDialog][time-dialog] for modal presentation. Exclude baseline pickers and dialogs. |
| [Radio button][radio] | Use `RadioButton` with caller-owned selection. Animate the dot with `FastSpatial` and enabled color with `DefaultEffects`. When the parent row handles selection, pass no click handler to the indicator so there is one interactive target. |
| [Switches][switch] | Use `Switch` for [independent on/off settings][switch-overview]. The caller owns the checked state. Default to a plain thumb with optional icon content. Follow the [thumb geometry and colors][switch-defaults], `FastSpatial` motion and horizontal drag anchors. Omit the change handler when the parent owns activation. |

## Extended components

The opt-in `extended` feature exposes [`rune_expressive::extended`](src/extended/mod.rs) for original, reusable Rune Expressive designs. Keep application-specific content in the demo or consuming app.

Follow the [Extended component rules](AGENTS.md#component-scope-and-authorization). Resolve default colors from the active `ColorScheme`, typography, shapes and motion from the theme, and spacing from `MeasurementToken`. Developers may explicitly override supported properties. New design tokens, palettes and visual modes each require explicit approval.

### Data visualization

Use four builders and retain one corresponding state per mounted view. Share the low container, `LargeIncreased` shape, 16 dp padding, 8 dp section gap, `TitleMedium`, `HeadlineMediumEmphasized`, body and label roles, application-owned header action and live drawing. Use theme motion, synchronize reduced motion, respect RTL and stop idle wakes. See [architecture](EXTENDED_COMPONENTS_PLAN.md).

#### [Column charts](src/extended/column_chart/mod.rs)

`ColumnChart::new` uses ordered points, a 120 dp plot, 6 dp preferred gaps, `Small` primary fills and `surface_container_highest` tracks. Show the current interval and value, defaulting to the last measurement. Use slow spatial entrance, optional fixed maximum and labeled ticks, and one adjustable inspection target. `ColumnChart::segmented` shares `ColumnChartState`, `ColumnChartDefaults` and `ColumnChartError`.

Show ordered series from the baseline upward. Sum only the upper values in the headline. Scale the optional lower metric independently. Start enabled, with 120 dp above a 1 dp baseline, 24 dp below when configured, 6 dp preferred column gaps and 2 dp segment spacing. Use a low surface container with `LargeIncreased` corners, 16 dp padding, `ExtraSmall` segments and a `Medium` high surface for inspection. Use `TitleMedium`, `HeadlineMediumEmphasized` and supporting body and label styles.

Cycle through `primary`, `secondary` and `tertiary` in series order. Use `on_surface_variant` for the lower metric and `outline_variant` for the baseline. `ColumnSeries::color` and `ColumnChart::below_color` override their respective marks and inspection swatches without shifting other series. Use `outline` for inspection and `primary` for keyboard focus.

Use Rune live drawing, intersection observation and horizontal drag arbitration. Use slow spatial entrance, default spatial travel and data transitions, fast spatial headline changes and fast effects for emphasis and visibility. Respect reduced motion. Provide one keyboard target with adjustable range semantics for multiple columns and expose every series on inspection. The app owns formatting and optional header controls. The [playground](demo/src/extended/) starts with Week and 20 columns.

#### [Trend charts](src/extended/trend_chart/mod.rs)

`TrendChart` shares points, axes and inspection with single-value columns. Use a 120 dp plot, smooth monotone runs, a 2 dp primary line, fading primary container area, dashed 1 dp outline variant guide and 10 dp full marker. Preserve gaps. Show first paint at rest, then use default spatial changes.

#### [Intensity grids](src/extended/intensity_grid/mod.rs)

`IntensityGrid` accepts keyed axes and row-major optional measurements. Use extra-small cells, 4 dp preferred gaps, 24 dp preferred row height, five intensity levels from highest surface container to primary, a matching legend, caller summary and change, and two-dimensional inspection. Animate intensity changes with default effects. Use `row_height` to give a shorter matrix taller cells, as in the four-region, six-month example.

Default to `IntensityGridCellLayout::Fill` with both axes and the legend visible. `Square` fits equal sides down to 12 dp by default and scrolls horizontally with the column axis when necessary. Support grouped column labels, independently hidden axes and legend, and a row-major mask that excludes padding from inspection. The contribution calendar supplies dates and period controls in the playground.

#### [Capacity indicators](src/extended/capacity_indicator/mod.rs)

`CapacityIndicator` shows exact ordered counts against a fixed capacity. Default to `CapacityIndicatorLayout::Linear` with 40 dp visual height, 2 dp gaps, small exterior and extra-small interior corners. `Grid` fills 16 × 8 full-shaped cells down columns. Use the ordered accent cycle, outline variant remainder, tonal filter chips and one shared selection. Use default spatial data changes and fast effects emphasis.

[m3]: https://github.com/androidx/androidx/tree/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3
[tokens]: https://github.com/androidx/androidx/tree/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens
[samples]: https://github.com/androidx/androidx/tree/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/samples/src/main/java/androidx/compose/material3/samples
[catalog]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/integration-tests/material3-catalog/src/main/java/androidx/compose/material3/catalog/library/model/Examples.kt
[theme]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/MaterialTheme.kt#L239-L266
[groups]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/ButtonGroup.kt#L128-L195
[connected]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/ButtonGroup.kt#L197-L277
[vertical-group]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/samples/src/main/java/androidx/compose/material3/samples/ButtonGroupSamples.kt#L257-L290
[buttons]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Button.kt#L234-L288
[button-defaults]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Button.kt#L1561-L1664
[extended]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/FloatingActionButton.kt#L396-L566
[extended-icon]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/FloatingActionButton.kt#L665-L835
[extended-motion]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/FloatingActionButton.kt#L960-L999
[extended-type]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/FloatingActionButton.kt#L1433-L1467
[extended-token]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/ExtendedFabSmallTokens.kt#L23-L34
[fab-menu]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/FloatingActionButtonMenu.kt#L125-L136
[fab]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/FloatingActionButton.kt#L279-L306
[fab-size]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/FabMediumTokens.kt#L23-L37
[fab-visibility]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/FloatingActionButton.kt#L1134-L1152
[icons]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/IconButton.kt#L207-L230
[icon-toggles]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/IconButton.kt#L409-L436
[icon-sizes]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/IconButtonDefaults.kt#L1078-L1220
[split]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/SplitButton.kt#L117-L201
[toggles]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/ToggleButton.kt#L155-L522
[toolbars]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/FloatingToolbar.kt#L174-L481
[loading]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/LoadingIndicator.kt#L96-L241
[polygons]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/LoadingIndicator.kt#L548-L573
[loading-motion]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/LoadingIndicator.kt#L399-L443
[progress]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/WavyProgressIndicator.kt#L116-L385
[amplitude]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/WavyProgressIndicator.kt#L492-L500
[refresh]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/pulltorefresh/PullToRefresh.kt#L139-L169
[refresh-indicator]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/pulltorefresh/PullToRefresh.kt#L643-L695
[refresh-scroll]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/pulltorefresh/PullToRefresh.kt#L307-L411
[bar]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/ShortNavigationBar.kt#L94-L284
[navigation-item]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/NavigationItem.kt
[rail]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/WideNavigationRail.kt#L159-L186
[modal-rail]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/WideNavigationRail.kt#L524-L733
[rail-item]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/WideNavigationRail.kt#L846-L865
[rail-state]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/WideNavigationRailState.kt#L83-L91
[bottom]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/BottomSheet.kt#L70-L136
[modal]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/ModalBottomSheet.kt#L94-L111
[sheet-state]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/SheetDefaults.kt#L714-L734
[side-spec]: https://m3.material.io/components/side-sheets/specs
[side-web]: https://github.com/floor/material/blob/fb3661eede1011286667f4943f5fd3d8b812dd9e/src/components/side-sheet/constants.ts#L3-L42
[app-bars]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/AppBar.kt#L438-L454
[medium-bar]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/AppBar.kt#L618-L666
[large-bar]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/AppBar.kt#L814-L862
[two-rows]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/AppBar.kt#L934-L980
[bottom-bar]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/AppBar.kt#L1288-L1303
[app-bar-row]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/AppBarRow.kt#L50-L98
[lists]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/ListItem.kt#L583-L605
[list-shapes]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/ListItemDefaults.kt#L438-L507
[divider]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Divider.kt#L49-L118
[menus]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Menu.kt#L205-L307
[menu-shapes]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/MenuDefaults.kt#L193-L228
[exposed]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/ExposedDropdownMenu.kt#L137-L357
[fields]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/TextField.kt#L210-L301
[field-style]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/samples/src/main/java/androidx/compose/material3/samples/TextFieldSamples.kt#L668-L707
[outlined-field]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/OutlinedTextField.kt#L165-L258
[secure-fields]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/samples/src/main/java/androidx/compose/material3/samples/TextFieldSamples.kt#L934-L975
[connected-fields]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/samples/src/main/java/androidx/compose/material3/samples/TextFieldSamples.kt#L979-L1038
[search]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/SearchBar.kt#L612-L632
[docked]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/SearchBar.kt#L790-L805
[chips]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Chip.kt#L727-L760
[elevated-chip]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Chip.kt#L1002-L1035
[input-chip]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Chip.kt#L1295-L1332
[scroll-field]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/ScrollField.kt#L164-L254
[time]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/TimePicker.kt#L295-L478
[time-modes]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/samples/src/main/java/androidx/compose/material3/samples/TimePickerSamples.kt#L307-L457
[time-dialog]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/TimePickerDialog.kt#L137-L161
[radio]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/RadioButton.kt#L76-L149
[switch]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Switch.kt#L112-L326
[switch-defaults]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Switch.kt#L422-L609
[switch-overview]: https://m3.material.io/components/switch/overview
