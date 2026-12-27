# Selected Material 3 Expressive components

**33 selected** · [18 added](#added) · [1 deferred](#deferred) · [14 planned](#planned)

Only the [selected components](#selected-components) are in scope. **Wait for an explicit implementation request.** Apply the documented defaults to the requested components and stop when the request is complete. Change the selection or its defaults only at the user's request.

## Added

| Component | Public API | Guide |
| --- | --- | --- |
| Buttons | [`Button`](src/components/button.rs) | [Styles and sizes](site/content/components/buttons.md) |
| Icon buttons | [`IconButton`](src/components/icon_button.rs) | [Styles and widths](site/content/components/icon-buttons.md) |
| Split buttons | [`SplitButtonLayout`](src/components/split_button.rs) | [Independent actions](site/content/components/split-buttons.md) |
| Button groups | [`ButtonGroup`](src/components/button_group.rs) | [Layout and selection](site/content/components/button-groups.md) |
| Floating action buttons (FABs) | [`MediumFloatingActionButton`](src/components/fab.rs) | [Sizes and defaults](site/content/components/floating-action-buttons.md) |
| Extended FABs | [`SmallExtendedFloatingActionButton`](src/components/fab.rs), [`MediumExtendedFloatingActionButton`](src/components/fab.rs), [`LargeExtendedFloatingActionButton`](src/components/fab.rs) | [Sizes and content](site/content/components/extended-fabs.md) |
| FAB menu | [`FloatingActionButtonMenu`](src/components/fab/menu.rs), [`FloatingActionButtonMenuItem`](src/components/fab/menu.rs), [`ToggleFloatingActionButton`](src/components/fab/toggle.rs) | [Items and motion](site/content/components/fab-menu.md) |
| Loading indicator | [`LoadingIndicator`](src/components/loading_indicator.rs), [`ContainedLoadingIndicator`](src/components/loading_indicator.rs) | [Morphs and progress](site/content/components/loading-indicators.md) |
| Progress indicators | [`LinearWavyProgressIndicator`](src/components/wavy_progress/linear.rs), [`CircularWavyProgressIndicator`](src/components/wavy_progress/circular.rs) | [Waves and progress](site/content/components/wavy-progress.md) |
| Lists | [`SegmentedListItem`](src/components/list_item.rs) | [Segmented rows](site/content/components/lists.md) |
| Radio button | [`RadioButton`](src/components/radio_button.rs) | [Single selection](site/content/components/radio-buttons.md) |
| Divider | [`HorizontalDivider`](src/components/divider.rs), [`VerticalDivider`](src/components/divider.rs) | [Dividers](site/content/components/dividers.md) |
| Switches | [`Switch`](src/components/switch.rs) | [Independent settings](site/content/components/switches.md) |
| Menus | [`DropdownMenuPopup`](src/components/menu/mod.rs), [`DropdownMenuGroup`](src/components/menu/group.rs), [action, checkable and selectable items](src/components/menu/item.rs) | [Vertical menus](site/content/components/menus.md) |
| Navigation bar | [`ShortNavigationBar`](src/components/navigation/bar.rs), [`ShortNavigationBarItem`](src/components/navigation/mod.rs) | [Bar arrangements](site/content/components/navigation-bar.md) |
| Navigation rail | [`WideNavigationRail`](src/components/navigation/rail.rs), [`ModalWideNavigationRail`](src/components/navigation/rail.rs), [`WideNavigationRailItem`](src/components/navigation/mod.rs) | [Expansion and modal presentation](site/content/components/navigation-rail.md) |
| App bars | [`TopAppBar`, `MediumFlexibleTopAppBar`, `LargeFlexibleTopAppBar`, `TwoRowsTopAppBar`](src/components/app_bar/top.rs), [`FlexibleBottomAppBar`](src/components/app_bar/bottom.rs) | [App bars and scrolling](site/content/components/app-bars.md) |
| Bottom sheets | [`BottomSheet`, `ModalBottomSheet`](src/components/bottom_sheet/mod.rs), [`SheetState`](src/components/bottom_sheet/state.rs) | [Sheet states and dismissal](site/content/components/bottom-sheets.md) |

## Deferred

**Side sheets** remain in scope. The pinned Compose Material3 module has no `SideSheet` API. See the [side sheet specification][side-spec] for presentation and logical edges.

## Planned

| Order | Component | AndroidX design |
| ---: | --- | --- |
| 1 | [Text fields][fields] | Expressive |
| 2 | [Search][search] | Expressive |
| 3 | [Toggle buttons][toggles] | Expressive |
| 4 | [Chips][chips] | Expressive |
| 5 | [Checkboxes][checkboxes] | Shared |
| 6 | [Sliders][sliders] | Expressive |
| 7 | [Tooltips][tooltips] | Shared |
| 8 | [Dialogs][dialogs] | Shared |
| 9 | [Snackbars][snackbars] | Shared |
| 10 | [Floating toolbars][toolbars] | Expressive |
| 11 | [Navigation suite scaffold][suite] | Expressive |
| 12 | [Scroll field][scroll-field] | Expressive |
| 13 | [Time pickers][time] | Expressive |
| 14 | [Pull-to-refresh][refresh] | Expressive |

The [selection table](#selected-components) also marks six planned improvements to existing families. These count under their current entries.

## How to read the sources

Use the latest Expressive or modern API in [AndroidX Material3 `1.6.0-alpha03`][m3], pinned at `eb1a68925b0b9759246783c594a7533e600dbc8c` in [src/lib.rs](src/lib.rs). The links below work without the gitignored, read-only `sources/` checkouts. For local lookup, open `sources/androidx/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/`.

- **When an Expressive variant exists, use it exclusively.** Check the exact overload, its defaults, the [tokens][tokens] it consumes, and the [samples][samples]. Look for `@material3expressive` and [catalog examples][catalog] marked `isExpressive = true`. Some designs require explicit styling on a shared API. Use an experimental API when it provides the current design. Skip deprecated, hidden, and legacy overloads even if they carry an Expressive annotation.
- Follow the component's actual behavior. For example, the Expressive FAB menu uses `FabMenuBaselineTokens` internally. A shared token name does not authorize a baseline variant. Never expose a baseline or old design as a default, option, or fallback.
- Use shared APIs only for selected components without a separate Expressive variant at this pin: bottom sheets, checkboxes, dialogs, divider, radio button, snackbars, switches and tooltips. Apply the [Expressive theme][theme] and the component's own defaults.
- A slot, sample, or internal dependency does not expand the selection. Reuse existing foundations or accept caller content. For example, a split button can expose a trailing action without implementing a menu. Apply the vertical menu rule to overflow menus too, even where an upstream sample or component uses `DropdownMenu`.

The short navigation bar and wide navigation rail share [item measurement, indication and selection motion][navigation-item].

## Selected components

Component names link to the implementation references. The Kotlin names identify the behavior to reproduce with public Rune APIs.

| Component | Default and source guidance |
| --- | --- |
| [Button groups][groups] | Use `ButtonGroup` with `animateWidth` for press expansion and neighbor compression. The default expansion ratio is 15%. For connected rows use the leading, middle, and trailing [connected shapes][connected] and `ConnectedSpaceBetween`. Exclude the old segmented button control. **Planned:** [vertical connected groups][vertical-group] composed from toggle buttons with rounded outer ends and single-selection semantics. |
| [Buttons][buttons] | Use the `ButtonShapes` overloads for filled, elevated, filled tonal, outlined, and text buttons. Resolve resting and pressed shapes by size with [ButtonDefaults][button-defaults]. Press motion uses `DefaultEffects`. Exclude single-shape overloads. |
| [Extended FABs][extended] | Use `SmallExtendedFloatingActionButton`, `MediumExtendedFloatingActionButton`, or `LargeExtendedFloatingActionButton`. The [text and icon overloads][extended-icon] default to expanded. The [small implementation][extended-type] uses `TitleMedium` even though its [token table][extended-token] says `LabelLarge`. **Planned:** [animate expansion and collapse][extended-motion] with `FastSpatial` for width and `FastEffects` for label opacity. |
| [FAB menu][fab-menu] | Use `FloatingActionButtonMenu` with `ToggleFloatingActionButton` and staggered `FloatingActionButtonMenuItem` actions. Align to the logical end by default. Keep the Expressive action list at all widths. |
| [Floating action buttons (FABs)][fab] | `MediumFloatingActionButton` is the explicitly Expressive entry at this pin. Follow its [80 dp minimum size and 28 dp icon][fab-size], shape, and elevation defaults. **Planned:** [animated visibility][fab-visibility] with alignment, scale and opacity. |
| [Icon buttons][icons] | Use `IconButtonShapes` overloads for standard, filled, filled tonal, and outlined actions. The [size helpers][icon-sizes] default to uniform width and also define narrow and wide widths. Accept icon content from the caller. **Planned:** standalone [icon toggles][icon-toggles] in all four styles using `IconToggleButtonShapes`, checked colors and caller-owned state. |
| [Split buttons][split] | Use `SplitButtonLayout` with independently actionable leading and trailing buttons. Follow `SplitButtonDefaults` for size-dependent inner corners, spacing, and optical centering. Reserve minimum size on the parent. |
| [Toggle buttons][toggles] | Use `ToggleButton`, `ElevatedToggleButton`, `FilledTonalToggleButton` and `OutlinedToggleButton`. Default to small and support all five sizes. Use size-specific `ToggleButtonShapes` and `FastSpatial` for pressed and checked transitions. The caller owns the checked state. |
| [Floating toolbars][toolbars] | Use `HorizontalFloatingToolbar` or `VerticalFloatingToolbar`, with or without a FAB. Support expansion, scrolling and overflow through vertical menus. Default the FAB to the logical end horizontally or bottom vertically. |
| [Loading indicator][loading] | Use `LoadingIndicator` or `ContainedLoadingIndicator` with the [official morph sequences][polygons]. Determinate progress morphs a rotated circle into `SoftBurst`. Indeterminate loading cycles through seven shapes with the component's [spring and rotation][loading-motion]. |
| [Progress indicators][progress] | Use `LinearWavyProgressIndicator` and `CircularWavyProgressIndicator` for determinate and indeterminate progress. Preserve the [default amplitude function][amplitude], including its zero targets at or below 10% and at or above 95%. Exclude the flat variants. |
| [Pull-to-refresh][refresh] | Use `PullToRefreshBox` with `enabled` and `threshold` (80 dp by default). Share `PullToRefreshState` with the [morphing loading indicator][refresh-indicator]. Explicitly replace the default spinner. Follow the [scroll and release behavior][refresh-scroll] and document any Rune gesture handoff limits. |
| [Snackbars][snackbars] | Use `Snackbar` with [SnackbarHost and SnackbarHostState][snackbar-host]. Queue one visible message at a time. Default `showSnackbar` to short duration without an action label and indefinite duration with one. Preserve action and dismissal results. |
| [Tooltips][tooltips] | Use `TooltipBox` with `PlainTooltip` or `RichTooltip`. Start hidden and nonpersistent. Use the [position provider][tooltip-position] that accepts `TooltipAnchorPosition`. Skip deprecated providers. |
| [Navigation bar][bar] | Use `ShortNavigationBar` and `ShortNavigationBarItem`. Default to equal item weights and icons above labels. Centered arrangement and start icons belong to the same API. Exclude the older `NavigationBar` family. |
| [Navigation rail][rail] | Use `WideNavigationRail` with `contentPadding` and [WideNavigationRailItem][rail-item] with `indicatorPadding`. [State starts collapsed][rail-state]. Icons move from top to start on expansion. Use [ModalWideNavigationRail][modal-rail] for modal presentation. Exclude the older `NavigationRail` family. |
| [Navigation suite scaffold][suite] | Use `NavigationSuiteScaffold` with `navigationItems` and `NavigationSuiteItem`. Follow [navigationSuiteType][suite-type]: compact width selects the compact short bar; otherwise tabletop posture or compact height selects the medium short bar. Use the collapsed wide rail elsewhere and allow explicit expansion. Exclude legacy bars, rails and drawers. |
| [Bottom sheets][bottom] | `BottomSheet` renders in the layout without an automatic scrim. [ModalBottomSheet][modal] owns the scrim and focus. Use [rememberBottomSheetState][sheet-state] with `initialValue` and `enabledValues` for both. Skip the deprecated modal and standard state factories. |
| [Dialogs][dialogs] | Use `AlertDialog` with confirmation, optional dismissal, icon, title and text slots. Use `BasicAlertDialog` for caller-defined content. Keep modal focus and dismissal requests separate from button actions. Skip the deprecated content-only `AlertDialog`. |
| [Side sheets][side-spec] | Selected, with a source gap. The pinned Compose Material3 module has no `SideSheet` API. Use the official side sheet specification to verify the requested presentation and logical start/end behavior. Use [the web port][side-web] in `sources/material/src/components/side-sheet/` for comparison only. Do not substitute a navigation rail or drawer. |
| [App bars][app-bars] | Use the `TopAppBar` overload with subtitle and title alignment, [MediumFlexibleTopAppBar][medium-bar], [LargeFlexibleTopAppBar][large-bar], or [TwoRowsTopAppBar][two-rows]. For bottom placement use [FlexibleBottomAppBar][bottom-bar]. Skip the older fixed layouts. **Planned:** [AppBarRow][app-bar-row] for adaptive action overflow into a vertical menu. |
| [Lists][lists] | **Segmented lists by default.** Use `SegmentedListItem`, `segmentedColors()`, [`segmentedShapes(index, count)`][list-shapes], and `ListItemDefaults.SegmentedGap`. Apply the correct outer corners for a single item and for the first and last items. Exclude the old `headlineContent` API. |
| [Divider][divider] | Use `HorizontalDivider` or `VerticalDivider` with `DividerDefaults` (1 dp, `outlineVariant`). Skip the deprecated `Divider` alias. |
| [Menus][menus] | **Vertical menus by default.** Use `DropdownMenuPopup` with `DropdownMenuGroup` and [position-dependent group and item shapes][menu-shapes]. Use the `shape` overload of `DropdownMenuItem` for actions, `CheckableDropdownMenuItem` for checks, and `SelectableDropdownMenuItem` for selection. Exclude baseline `DropdownMenu` and legacy items, including in overflow. **Planned:** [exposed dropdowns][exposed] anchored to Expressive text fields using typed `menuAnchor`, matching anchor width by default. |
| [Text fields][fields] | Default to filled `TextField`. For filled and [outlined][outlined-field] fields, explicitly set [`roundedShape`, `tonalColors()` and `TextFieldLabelPosition.Inside()`][field-style] using the matching defaults object. Apply the same styles to [SecureTextField and OutlinedSecureTextField][secure-fields]. Use a 56 dp minimum height. Exclude underlines and cutout labels. For [connected fields][connected-fields] use 12 dp outer corners, 4 dp inner corners and 2 dp gaps. |
| [Search][search] | Share `SearchBarState` and the input field between the collapsed `SearchBar` and expanded results. Pair `ExpandedFullScreenContainedSearchBar` with `rememberContainedSearchBarState`, or [ExpandedDockedSearchBarWithGap][docked] with `rememberSearchBarWithGapState`. Exclude divided and deprecated search APIs. |
| [Chips][chips] | Use the `ChipShapes` overloads of `FilterChip`, [ElevatedFilterChip][elevated-chip] and [InputChip][input-chip] with tonal colors. Animate between resting, pressed and selected shapes. Exclude single-shape overloads, assist and suggestion chips. |
| [Checkboxes][checkboxes] | Use `Checkbox` for binary values and `TriStateCheckbox` for an indeterminate state. Use `CheckboxDefaults.colors()` and default strokes. Omit the handler when the parent row owns activation. |
| [Sliders][sliders] | Use `SliderState` and `onValueChange` for [centered and track-icon sliders][slider-samples] and [VerticalSlider][vertical-slider]. Use `SliderDefaults.CenteredTrack` for centered values in either orientation. Vertical values increase top to bottom by default. Exclude legacy and range sliders. |
| [Scroll field][scroll-field] | Use `rememberScrollFieldState` and the `ScrollField` overload with `contentDescription` and `fieldAccessibilityDescription`. Preserve wrapping, snapping, selection animation and configurable fling behavior for numbers, units and time. |
| [Time pickers][time] | Use the `TimePickerShapes` overloads of `TimePicker`, `TimeInput` and `TimeScroll` with vibrant colors. Share state across [switchable and uncontained modes][time-modes]. Use [VibrantTimePickerDialog][time-dialog] for modal presentation. Exclude baseline pickers and dialogs. |
| [Radio button][radio] | Use `RadioButton` with caller-owned selection. Animate the dot with `FastSpatial` and enabled color with `DefaultEffects`. When the parent row handles selection, pass no click handler to the indicator so there is one interactive target. |
| [Switches][switch] | Use `Switch` for [independent on/off settings][switch-overview]. The caller owns the checked state. Default to a plain thumb with optional icon content. Follow the [thumb geometry and colors][switch-defaults], `FastSpatial` motion and horizontal drag anchors. Omit the change handler when the parent owns activation. |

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
[snackbars]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Snackbar.kt#L101-L251
[snackbar-host]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/SnackbarHost.kt#L63-L241
[tooltips]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Tooltip.kt#L169-L451
[tooltip-position]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Tooltip.kt#L741-L751
[bar]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/ShortNavigationBar.kt#L94-L284
[navigation-item]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/NavigationItem.kt
[rail]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/WideNavigationRail.kt#L159-L186
[modal-rail]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/WideNavigationRail.kt#L524-L733
[rail-item]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/WideNavigationRail.kt#L846-L865
[rail-state]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/WideNavigationRailState.kt#L83-L91
[suite]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3-adaptive-navigation-suite/src/commonMain/kotlin/androidx/compose/material3/adaptive/navigationsuite/NavigationSuiteScaffold.kt#L193-L232
[suite-type]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3-adaptive-navigation-suite/src/commonMain/kotlin/androidx/compose/material3/adaptive/navigationsuite/NavigationSuiteScaffold.kt#L1168-L1181
[bottom]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/BottomSheet.kt#L70-L136
[modal]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/ModalBottomSheet.kt#L94-L111
[sheet-state]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/SheetDefaults.kt#L714-L734
[dialogs]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/AlertDialog.kt#L93-L152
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
[checkboxes]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Checkbox.kt#L93-L217
[sliders]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Slider.kt#L297-L333
[slider-samples]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/samples/src/main/java/androidx/compose/material3/samples/SliderSamples.kt#L216-L436
[vertical-slider]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Slider.kt#L449-L492
[scroll-field]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/ScrollField.kt#L164-L254
[time]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/TimePicker.kt#L295-L478
[time-modes]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/samples/src/main/java/androidx/compose/material3/samples/TimePickerSamples.kt#L307-L457
[time-dialog]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/TimePickerDialog.kt#L137-L161
[radio]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/RadioButton.kt#L76-L149
[switch]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Switch.kt#L112-L326
[switch-defaults]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Switch.kt#L422-L609
[switch-overview]: https://m3.material.io/components/switch/overview
