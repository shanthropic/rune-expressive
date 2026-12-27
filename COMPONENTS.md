# Selected Material 3 Expressive components

**20 selected** · [18 added](#added) · [1 deferred](#deferred) · [1 planned](#planned)

Only these 20 components are in scope. **Wait for an explicit implementation request.** Apply the documented defaults to the requested components and stop when the request is complete. Change the selection or its defaults only at the user's request.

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

| Area | Components |
| --- | --- |
| Input and selection | Search |

## How to read the sources

Use the latest Expressive or modern API in [AndroidX Material3 `1.6.0-alpha03`][m3], pinned at `eb1a68925b0b9759246783c594a7533e600dbc8c` in [src/lib.rs](src/lib.rs). The links below work without the gitignored, read-only `sources/` checkouts. For local lookup, open `sources/androidx/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/`.

- Check the exact overload, its defaults, the [tokens][tokens] it consumes, and the [samples][samples]. Prefer current `@material3expressive` declarations. Use an experimental API when it provides the current design. Skip deprecated, hidden, and legacy overloads even if they carry an Expressive annotation.
- Follow the component's actual behavior. For example, the Expressive FAB menu uses `FabMenuBaselineTokens` internally. A shared token name does not authorize a baseline variant. Never expose a baseline or old design as a default, option, or fallback.
- Use the current shared APIs identified below for bottom sheets, divider, radio button and switches. These have no separate Expressive overload at this pin. Use the [Expressive theme][theme] and the component's own defaults.
- A slot, sample, or internal dependency does not expand the selection. Reuse existing foundations or accept caller content. For example, a split button can expose a trailing action without implementing a menu. Apply the vertical menu rule to overflow menus too, even where an upstream sample or component uses `DropdownMenu`.

Both navigation components share [item measurement, indication and selection motion][navigation-item].

## Selected components

Component names link to the implementation references. The Kotlin names identify the behavior to reproduce with public Rune APIs.

| Component | Default and source guidance |
| --- | --- |
| [Button groups][groups] | Use `ButtonGroup` with `animateWidth` for press expansion and neighbor compression. The default expansion ratio is 15%. For connected groups use the leading, middle, and trailing [connected shapes][connected] and `ConnectedSpaceBetween`. Exclude the old segmented button control. |
| [Buttons][buttons] | Use the `ButtonShapes` overloads for filled, elevated, filled tonal, outlined, and text buttons. Resolve resting and pressed shapes by size with [ButtonDefaults][button-defaults]. Press motion uses `DefaultEffects`. Exclude single-shape overloads. |
| [Extended FABs][extended] | Use `SmallExtendedFloatingActionButton`, `MediumExtendedFloatingActionButton`, or `LargeExtendedFloatingActionButton`. The [text and icon overloads][extended-icon] default to expanded. The [small implementation][extended-type] uses `TitleMedium` even though its [token table][extended-token] says `LabelLarge`. |
| [FAB menu][fab-menu] | Use `FloatingActionButtonMenu` with `ToggleFloatingActionButton` and staggered `FloatingActionButtonMenuItem` actions. Align to the logical end by default. Keep the Expressive action list at all widths. |
| [Floating action buttons (FABs)][fab] | `MediumFloatingActionButton` is the explicitly Expressive entry at this pin. Follow its [80 dp minimum size and 28 dp icon][fab-size], shape, and elevation defaults. |
| [Icon buttons][icons] | Use `IconButtonShapes` overloads for standard, filled, filled tonal, and outlined actions. The [size helpers][icon-sizes] default to uniform width and also define narrow and wide widths. Accept icon content from the caller. |
| [Split buttons][split] | Use `SplitButtonLayout` with independently actionable leading and trailing buttons. Follow `SplitButtonDefaults` for size-dependent inner corners, spacing, and optical centering. Reserve minimum size on the parent. |
| [Loading indicator][loading] | Use `LoadingIndicator` or `ContainedLoadingIndicator` with the [official morph sequences][polygons]. Determinate progress morphs a rotated circle into `SoftBurst`. Indeterminate loading cycles through seven shapes with the component's [spring and rotation][loading-motion]. |
| [Progress indicators][progress] | Use `LinearWavyProgressIndicator` and `CircularWavyProgressIndicator` for determinate and indeterminate progress. Preserve the [default amplitude function][amplitude], including its zero targets at or below 10% and at or above 95%. Exclude the flat variants. |
| [Navigation bar][bar] | Use `ShortNavigationBar` and `ShortNavigationBarItem`. Default to equal item weights and icons above labels. Centered arrangement and start icons belong to the same API. Exclude the older `NavigationBar` family. |
| [Navigation rail][rail] | Use `WideNavigationRail` with `contentPadding` and [WideNavigationRailItem][rail-item] with `indicatorPadding`. [State starts collapsed][rail-state]. Icons move from top to start on expansion. Use [ModalWideNavigationRail][modal-rail] for modal presentation. Exclude the older `NavigationRail` family. |
| [Bottom sheets][bottom] | `BottomSheet` renders in the layout without an automatic scrim. [ModalBottomSheet][modal] owns the scrim and focus. Use [rememberBottomSheetState][sheet-state] with `initialValue` and `enabledValues` for both. Skip the deprecated modal and standard state factories. |
| [Side sheets][side-spec] | Selected, with a source gap. The pinned Compose Material3 module has no `SideSheet` API. Use the official side sheet specification to verify the requested presentation and logical start/end behavior. Use [the web port][side-web] in `sources/material/src/components/side-sheet/` for comparison only. Do not substitute a navigation rail or drawer. |
| [App bars][app-bars] | Use the `TopAppBar` overload with subtitle and title alignment, [MediumFlexibleTopAppBar][medium-bar], [LargeFlexibleTopAppBar][large-bar], or [TwoRowsTopAppBar][two-rows]. For bottom placement use [FlexibleBottomAppBar][bottom-bar]. Skip the older fixed layouts. |
| [Lists][lists] | **Segmented lists by default.** Use `SegmentedListItem`, `segmentedColors()`, [`segmentedShapes(index, count)`][list-shapes], and `ListItemDefaults.SegmentedGap`. Apply the correct outer corners for a single item and for the first and last items. Exclude the old `headlineContent` API. |
| [Divider][divider] | Use `HorizontalDivider` or `VerticalDivider` with `DividerDefaults` (1 dp, `outlineVariant`). Skip the deprecated `Divider` alias. |
| [Menus][menus] | **Vertical menus by default.** Use `DropdownMenuPopup` with `DropdownMenuGroup` and [position-dependent group and item shapes][menu-shapes]. Use the `shape` overload of `DropdownMenuItem` for actions, `CheckableDropdownMenuItem` for checks, and `SelectableDropdownMenuItem` for selection. Exclude baseline `DropdownMenu` and legacy items, including in overflow. |
| [Search][search] | Share `SearchBarState` and the input field between the collapsed `SearchBar` and expanded results. Pair `ExpandedFullScreenContainedSearchBar` with `rememberContainedSearchBarState`, or [ExpandedDockedSearchBarWithGap][docked] with `rememberSearchBarWithGapState`. Exclude divided and deprecated search APIs. |
| [Radio button][radio] | Use `RadioButton` with caller-owned selection. Animate the dot with `FastSpatial` and enabled color with `DefaultEffects`. When the parent row handles selection, pass no click handler to the indicator so there is one interactive target. |
| [Switches][switch] | Use `Switch` for [independent on/off settings][switch-overview]. The caller owns the checked state. Default to a plain thumb with optional icon content. Follow the [thumb geometry and colors][switch-defaults], `FastSpatial` motion and horizontal drag anchors. Omit the change handler when the parent owns activation. |

[m3]: https://github.com/androidx/androidx/tree/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3
[tokens]: https://github.com/androidx/androidx/tree/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens
[samples]: https://github.com/androidx/androidx/tree/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/samples/src/main/java/androidx/compose/material3/samples
[theme]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/MaterialTheme.kt#L239-L266
[groups]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/ButtonGroup.kt#L128-L195
[connected]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/ButtonGroup.kt#L197-L277
[buttons]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Button.kt#L234-L288
[button-defaults]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Button.kt#L1561-L1664
[extended]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/FloatingActionButton.kt#L396-L566
[extended-icon]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/FloatingActionButton.kt#L665-L835
[extended-type]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/FloatingActionButton.kt#L1433-L1467
[extended-token]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/ExtendedFabSmallTokens.kt#L23-L34
[fab-menu]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/FloatingActionButtonMenu.kt#L125-L136
[fab]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/FloatingActionButton.kt#L279-L306
[fab-size]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/FabMediumTokens.kt#L23-L37
[icons]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/IconButton.kt#L207-L230
[icon-sizes]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/IconButtonDefaults.kt#L1078-L1220
[split]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/SplitButton.kt#L117-L201
[loading]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/LoadingIndicator.kt#L96-L241
[polygons]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/LoadingIndicator.kt#L548-L573
[loading-motion]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/LoadingIndicator.kt#L399-L443
[progress]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/WavyProgressIndicator.kt#L116-L385
[amplitude]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/WavyProgressIndicator.kt#L492-L500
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
[lists]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/ListItem.kt#L583-L605
[list-shapes]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/ListItemDefaults.kt#L438-L507
[divider]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Divider.kt#L49-L118
[menus]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Menu.kt#L205-L307
[menu-shapes]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/MenuDefaults.kt#L193-L228
[search]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/SearchBar.kt#L612-L632
[docked]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/SearchBar.kt#L790-L805
[radio]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/RadioButton.kt#L76-L149
[switch]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Switch.kt#L112-L326
[switch-defaults]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Switch.kt#L422-L609
[switch-overview]: https://m3.material.io/components/switch/overview
