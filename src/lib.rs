//! Material 3 Expressive design foundations and components for Rune.
//!
//! Theme defaults and tokens follow AndroidX Material3 `1.6.0-alpha03`
//! at `eb1a68925b0b9759246783c594a7533e600dbc8c`. The shape catalog uses
//! that release's `androidx.graphics:graphics-shapes:1.1.0` geometry; spring
//! evaluation follows its `animation-core:1.13.0-alpha03` dependency.
//!
//! Material scopes supply inherited values for explicit styling of Rune primitives.
//! Retain scope state at each subtree boundary so unchanged providers preserve Rune
//! memo reuse. Shape paint, child clipping, and shadows have separate renderer
//! contracts; see [`shape`] before applying a custom outline to a container.
//! [`components`] provides themed text, surfaces, buttons, icon buttons,
//! split buttons, button groups, floating action buttons, menus, segmented lists,
//! radio buttons, switches, dividers, short navigation bars, wide navigation rails,
//! app bars, bottom sheets, loading indicators and wavy progress indicators.
//! Text fields, search, scroll fields and time pickers share the same theme.
//! Toggle buttons, chips, floating toolbars and pull-to-refresh use retained
//! interaction and motion state.
//!
//! The optional `extended` Cargo feature exposes `rune_expressive::extended`
//! for original Rune Expressive components. The namespace is currently empty.
//! Material components and shared foundations are available by default.
//!
//! The reference spring evaluator preserves Material sampling and completion rules.
//! Methods named `to_rune_approx` opt into Rune's native motion policy.
//!
//! # Using the foundations
//!
//! Add `rune-expressive` as a path or Git dependency. Use the same direct
//! `rune` dependency at revision `6e57ad774e94b3409cd24ba138678b43e7e9ff5a`
//! with the platform features and fonts your app needs. No dependency patches
//! are required. `cargo tree -i rune` should show a single source and revision.
//!
//! Retain a `Provided<MaterialExpressiveTheme>` and one [`ThemeScope`] per
//! boundary. Build memoized content inside the providers. The first boundary
//! supplies Expressive light, Expressive motion and the default type and shape
//! scales. Nested boundaries inherit omitted slots. Use [`ColorScheme::dark`]
//! for dark mode. [`ThemeValues::current`] reads all four resolved schemes.
//!
//! ```text
//! MaterialExpressiveTheme::provide(&state.theme, &state.scope, cx, |cx| {
//!     let colors = ThemeValues::current(cx).color_scheme;
//!     MaterialExpressiveTheme::apply_body_large(cx, rune::text("Hello"))
//!         .expect("inside the theme")
//!         .color(colors.on_surface)
//! })
//! ```
//!
//! Theme text helpers return `None` outside a theme. Layout helpers also
//! return `Err` for unsupported layout options or invalid font metrics.
//! Retain [`TextStyleScope`] and [`SurfaceScope`] at their own boundaries.
//! A surface supplies the content color and accumulated tonal elevation.
//!
//! Synchronize [`AnimatedValue::sync_live`] on every build after applying
//! reduced motion. Call [`AnimatedValue::animate_to_tx`] in a handler and
//! [`AnimatedValue::poll_live`] in the app poll hook. Bind the live value
//! directly. Use [`MotionSpec::native_binding`] for Rune curve overrides.
//! [`AnimatedShape::poll`] reports when to rebuild geometry. Resolve the same
//! sample at the final size and direction for layout, fill and clipping.
//!
//! Retain an [`IndicationBinding`] for each visual. Use `Cx::layout_size` or
//! `El::on_layout_tx` for its measured bounds. Append the overlay after content,
//! bind input on the outer target and poll for live updates. Send pointer starts
//! and terminals from the gesture owner to its [`PressInteractionSource`].
//!
//! # Scroll feedback
//!
//! Retain one [`ScrollViewport`] per scroll area. Its vertical [`ScrollViewport::view`]
//! stretches content by default at either edge. Rune handles gestures, momentum
//! and spring-back. Give the viewport a bounded height and let its content grow.
//!
//! ```text
//! state.viewport.view(cx, content).key("feed").w_full().h(600.0)
//! ```
//!
//! Use [`ScrollViewport::view_x`] or [`ScrollViewport::view_xy`] for horizontal
//! or two-axis scrolling. [`ScrollViewport::view_in`] accepts an empty, configured
//! Rune viewport, including a bottom-pinned growth stack. Raw Rune scroll elements
//! keep their own behavior. Touch pans and supported phased trackpads can stretch
//! an overflowing viewport. Browser wheels stop at the edge. CPU rendering and
//! reduced motion use Rune's native feedback. To request it in a subtree, retain
//! `Provided::new(OverscrollPolicy::Native)` and provide it around the viewport.
//!
//! ```text
//! cx.provide(&state.native_scroll, |cx| {
//!     state.strip.view_x(cx, content)
//! })
//! ```
//!
//! GPU viewports install the stretch layer before input so both touch and
//! opted-in mouse dragging can deform on their first gesture. Build the viewport
//! after applying any reduced-motion override. Memoize content inside the viewport.
//! See [`StretchOverscroll`] for GPU layer cost and clipping limitations.
//!
//! Enable primary mouse dragging with Rune's `El::scroll_mouse_drag(true)` on
//! the viewport. Rune arbitrates clicks, selection and competing drags and owns
//! cancellation, capture, momentum and pointer timestamps; no host bridge is needed.
//!
//! # Button actions
//!
//! [`Button`] and [`IconButton`] manage their own indication when built with
//! `view_with_interactions`. Keep one [`ButtonInteractions`] per action in
//! application state. Call [`ButtonInteractions::poll_all`] from the poll hook
//! and use its return value to request a rebuild. The button measures its
//! inner visual independently of the outer hit target. Call
//! [`ButtonInteractions::clear`] when removing a retained action.
//!
//! ```text
//! Button::filled_tonal("Save")
//!     .size(ButtonSize::Medium)
//!     .view_with_interactions(cx, &state.save, |s| s.save_document())?
//! ```
//!
//! [`IconToggleButton`] shares the same interactions. Pass the checked value
//! from your model; the callback receives the requested next value.
//! Icon builders receive a tint and a logical size. For right-to-left layouts,
//! see the direction contract in [`components::button`].
//!
//! Give [`SplitButtonLayout::view_with_interactions`] two independent
//! interaction values. The layout reserves the minimum size for the pair.
//! [`ButtonGroup`] retains its own per-action state. Supply resting widths in
//! [`ButtonGroupItem`], build actions through [`ButtonGroupSlot::button`] or
//! [`ButtonGroupSlot::icon_button`], and call [`ButtonGroup::poll`] once per row.
//! Use [`ButtonGroup::connected`] for joined shapes. Width changes take space
//! from adjacent buttons. Call
//! [`ButtonGroup::clear`] before replacing or reordering actions so a pending
//! release cannot activate a different action at the same index.
//!
//! [`MediumFloatingActionButton`] and the extended FABs share
//! [`ButtonInteractions`] for indication and elevation. Retain and poll
//! [`ToggleFloatingActionButton`] and [`FloatingActionButtonMenu`] separately;
//! the caller owns their checked and expanded states. Clear retained controls
//! when removing them. FAB content builders accept retained [`TextStyleScope`]
//! and [`SurfaceScope`] values to scope foreground, typography and tonal elevation.
//!
//! Retain [`LoadingIndicator`], [`ContainedLoadingIndicator`],
//! [`LinearWavyProgressIndicator`] and [`CircularWavyProgressIndicator`] per visual.
//! Their `view` methods accept finite progress or `f32::NAN` for indeterminate
//! operation. Poll mounted controllers from the application poll hook; live paint
//! updates do not require a view rebuild. Call `clear` when removing a controller.
//!
//! # Vertical menus
//!
//! Retain a [`DropdownMenuPopup`] for each keyed trigger. Build its
//! [`DropdownMenuGroup`]s in display order and append the returned overlay at
//! the window root. Keep calling [`DropdownMenuPopup::view`] while collapsed
//! so that the exit transition can finish. Poll it with [`DropdownMenuPopup::poll`].
//! The caller controls expansion, checked values and selection. Anchor groups
//! to an editable or read-only field with [`ExposedDropdownMenuBox`]. See [`components::menu`].
//!
//! # Lists
//!
//! Retain one [`ListItemState`] per logical row, including passive rows. Recompute
//! [`ListItemDefaults::segmented_shapes`] from the visible order and separate rows
//! by [`ListItemDefaults::SEGMENTED_GAP_DP`]. The caller owns selection.
//!
//! ```text
//! let shapes = ListItemDefaults::segmented_shapes(cx, index, count, None);
//! SegmentedListItem::toggleable(shapes, checked, |cx| {
//!     text(cx, "Offline access").expect("theme").expect("text layout")
//! })
//! .view_with_state(cx, &state.rows[index], move |s| s.toggle(index))?
//! ```
//!
//! Use [`ListItemState::poll_all`] in the application poll hook. Rebuild when
//! it returns `true` and call [`ListItemState::clear`] before reusing a row.
//!
//! # Selection and dividers
//!
//! Use [`RadioButton`] for one choice in a group and [`Switch`] for an independent
//! setting. Keep the value in your model. Retain and poll one [`RadioButtonState`]
//! or [`SwitchState`] per control, and clear it on removal. Use `view_with_state`
//! for a standalone control or `view` for an indicator in an interactive row so
//! the row provides the only activation target.
//!
//! ```text
//! Switch::new(state.sync_enabled)
//!     .label("Sync over cellular")
//!     .view_with_state(cx, &state.sync_switch, |s: &mut State, value| {
//!         s.sync_enabled = value;
//!     })?
//! ```
//!
//! Use [`HorizontalDivider`] in a column or [`VerticalDivider`] in a row.
//! Give the parent a bounded width or height along the line.
//!
//! # Navigation
//!
//! Share the selected destination in the app model. Retain a [`ShortNavigationBar`]
//! for compact layouts and a [`WideNavigationRailState`] for a [`WideNavigationRail`]
//! or [`ModalWideNavigationRail`]. Poll each mounted controller and clear it on
//! removal or before reordering destinations. See [`components::navigation`].
//!
//! # App bars and bottom sheets
//!
//! [`TopAppBar`] places the title and subtitle between navigation and actions.
//! Use [`MediumFlexibleTopAppBar`] or [`LargeFlexibleTopAppBar`] for an expanded
//! title, and [`TwoRowsTopAppBar`] to vary the content between rows. Place
//! [`FlexibleBottomAppBar`] after the growing content in a column. Retain a
//! [`TopAppBarScope`] per top bar and a [`SurfaceScope`] per bottom bar. Poll
//! the single-row scope for color changes. For scroll behavior, retain and
//! poll a [`TopAppBarState`] or [`BottomAppBarState`] and attach it to both
//! the bar and its scrolling content.
//!
//! [`BottomSheet`] shares the layout with the rest of the page. Mount a
//! [`ModalBottomSheet`] for a scrim and modal focus. Retain a [`BottomSheetScope`]
//! and a [`SheetState`] per sheet and poll both while mounted. Consume
//! [`SheetState::take_dismissed`] after polling to remove a dismissed modal
//! and clear its retained state.

#![deny(deprecated)]

pub mod color;
pub mod components;
pub mod elevation;
#[cfg(feature = "extended")]
pub mod extended;
pub mod interaction;
pub mod layout;
pub mod material_shapes;
pub mod motion;
pub mod shape;
pub mod theme;
pub mod typography;

pub use color::ColorRole;
pub use color::ColorScheme;
pub use color::ContentColor;
pub use color::PaletteToken;
pub use components::app_bar::AppBarMenuState;
pub use components::app_bar::AppBarRow;
pub use components::app_bar::BottomAppBarArrangement;
pub use components::app_bar::BottomAppBarDefaults;
pub use components::app_bar::BottomAppBarState;
pub use components::app_bar::FlexibleBottomAppBar;
pub use components::app_bar::LargeFlexibleTopAppBar;
pub use components::app_bar::MediumFlexibleTopAppBar;
pub use components::app_bar::TopAppBar;
pub use components::app_bar::TopAppBarAlignment;
pub use components::app_bar::TopAppBarColors;
pub use components::app_bar::TopAppBarDefaults;
pub use components::app_bar::TopAppBarScope;
pub use components::app_bar::TopAppBarState;
pub use components::app_bar::TwoRowsTopAppBar;
pub use components::bottom_sheet::BottomSheet;
pub use components::bottom_sheet::BottomSheetDefaults;
pub use components::bottom_sheet::BottomSheetScope;
pub use components::bottom_sheet::ModalBottomSheet;
pub use components::bottom_sheet::SheetState;
pub use components::bottom_sheet::SheetStateError;
pub use components::bottom_sheet::SheetValue;
pub use components::button::Button;
pub use components::button::ButtonColors;
pub use components::button::ButtonDefaults;
pub use components::button::ButtonElevation;
pub use components::button::ButtonInteractions;
pub use components::button::ButtonShapes;
pub use components::button::ButtonSize;
pub use components::button::ButtonStyle;
pub use components::button_group::ButtonGroup;
pub use components::button_group::ButtonGroupDefaults;
pub use components::button_group::ButtonGroupItem;
pub use components::button_group::ButtonGroupSlot;
pub use components::button_group::VerticalButtonGroup;
pub use components::chip::ChipPalette;
pub use components::chip::ChipShapes;
pub use components::chip::ChipState;
pub use components::chip::ElevatedFilterChip;
pub use components::chip::FilterChip;
pub use components::chip::FilterChipDefaults;
pub use components::chip::InputChip;
pub use components::chip::InputChipDefaults;
pub use components::chip::SelectableChipColors;
pub use components::chip::SelectableChipElevation;
pub use components::divider::DividerDefaults;
pub use components::divider::HorizontalDivider;
pub use components::divider::VerticalDivider;
pub use components::fab::ExtendedFloatingActionButtonExpansion;
pub use components::fab::FloatingActionButtonAlignment;
pub use components::fab::FloatingActionButtonColors;
pub use components::fab::FloatingActionButtonDefaults;
pub use components::fab::FloatingActionButtonElevation;
pub use components::fab::FloatingActionButtonMenu;
pub use components::fab::FloatingActionButtonMenuItem;
pub use components::fab::FloatingActionButtonSize;
pub use components::fab::FloatingActionButtonVisibility;
pub use components::fab::FloatingActionButtonVisibilityAlignment;
pub use components::fab::LargeExtendedFloatingActionButton;
pub use components::fab::MediumExtendedFloatingActionButton;
pub use components::fab::MediumFloatingActionButton;
pub use components::fab::SmallExtendedFloatingActionButton;
pub use components::fab::ToggleFloatingActionButton;
pub use components::fab::ToggleFloatingActionButtonDefaults;
pub use components::floating_toolbar::FloatingToolbarColors;
pub use components::floating_toolbar::FloatingToolbarDefaults;
pub use components::floating_toolbar::FloatingToolbarExitDirection;
pub use components::floating_toolbar::FloatingToolbarHorizontalFabPosition;
pub use components::floating_toolbar::FloatingToolbarScrollBehavior;
pub use components::floating_toolbar::FloatingToolbarScrollThresholds;
pub use components::floating_toolbar::FloatingToolbarState;
pub use components::floating_toolbar::FloatingToolbarVerticalFabPosition;
pub use components::floating_toolbar::HorizontalFloatingToolbar;
pub use components::floating_toolbar::VerticalFloatingToolbar;
pub use components::icon_button::IconButton;
pub use components::icon_button::IconButtonColors;
pub use components::icon_button::IconButtonDefaults;
pub use components::icon_button::IconButtonShapes;
pub use components::icon_button::IconButtonStyle;
pub use components::icon_button::IconButtonWidthOption;
pub use components::icon_button::IconToggleButton;
pub use components::icon_button::IconToggleButtonColors;
pub use components::icon_button::IconToggleButtonShapes;
pub use components::list_item::ListItemColors;
pub use components::list_item::ListItemDefaults;
pub use components::list_item::ListItemElevation;
pub use components::list_item::ListItemShapes;
pub use components::list_item::ListItemState;
pub use components::list_item::ListItemVerticalAlignment;
pub use components::list_item::SegmentedListItem;
pub use components::loading_indicator::ContainedLoadingIndicator;
pub use components::loading_indicator::LoadingIndicator;
pub use components::loading_indicator::LoadingIndicatorDefaults;
pub use components::loading_indicator::LoadingIndicatorError;
pub use components::menu::CheckableDropdownMenuItem;
pub use components::menu::DropdownMenuGroup;
pub use components::menu::DropdownMenuItem;
pub use components::menu::DropdownMenuPopup;
pub use components::menu::DropdownMenuPopupPositionProvider;
pub use components::menu::ExposedDropdownMenuAnchorType;
pub use components::menu::ExposedDropdownMenuBox;
pub use components::menu::MenuAnchorPosition;
pub use components::menu::MenuDefaults;
pub use components::menu::MenuGroupShapes;
pub use components::menu::MenuItem;
pub use components::menu::MenuItemColors;
pub use components::menu::MenuItemPalette;
pub use components::menu::MenuItemShapes;
pub use components::menu::MenuPlacement;
pub use components::menu::MenuPositionScope;
pub use components::menu::SelectableDropdownMenuItem;
pub use components::menu::SelectableMenuItemColors;
pub use components::navigation::ModalWideNavigationRail;
pub use components::navigation::ModalWideNavigationRailProperties;
pub use components::navigation::NavigationItemColors;
pub use components::navigation::NavigationItemIconPosition;
pub use components::navigation::NavigationItemState;
pub use components::navigation::NavigationPadding;
pub use components::navigation::ShortNavigationBar;
pub use components::navigation::ShortNavigationBarArrangement;
pub use components::navigation::ShortNavigationBarDefaults;
pub use components::navigation::ShortNavigationBarItem;
pub use components::navigation::ShortNavigationBarItemDefaults;
pub use components::navigation::WideNavigationRail;
pub use components::navigation::WideNavigationRailArrangement;
pub use components::navigation::WideNavigationRailColors;
pub use components::navigation::WideNavigationRailDefaults;
pub use components::navigation::WideNavigationRailItem;
pub use components::navigation::WideNavigationRailItemDefaults;
pub use components::navigation::WideNavigationRailState;
pub use components::navigation::WideNavigationRailValue;
pub use components::pull_to_refresh::PullToRefreshBox;
pub use components::pull_to_refresh::PullToRefreshDefaults;
pub use components::pull_to_refresh::PullToRefreshError;
pub use components::pull_to_refresh::PullToRefreshState;
pub use components::radio_button::RadioButton;
pub use components::radio_button::RadioButtonColors;
pub use components::radio_button::RadioButtonDefaults;
pub use components::radio_button::RadioButtonState;
pub use components::scroll_field::ScrollField;
pub use components::scroll_field::ScrollFieldColors;
pub use components::scroll_field::ScrollFieldDefaults;
pub use components::scroll_field::ScrollFieldFlingBehavior;
pub use components::scroll_field::ScrollFieldState;
pub use components::scroll_field::remember_scroll_field_state;
pub use components::search::ExpandedDockedSearchBarWithGap;
pub use components::search::ExpandedFullScreenContainedSearchBar;
pub use components::search::SearchBar;
pub use components::search::SearchBarColors;
pub use components::search::SearchBarDefaults;
pub use components::search::SearchBarState;
pub use components::search::SearchBarValue;
pub use components::search::remember_contained_search_bar_state;
pub use components::search::remember_search_bar_with_gap_state;
pub use components::split_button::SplitButtonAction;
pub use components::split_button::SplitButtonDefaults;
pub use components::split_button::SplitButtonLayout;
pub use components::surface::surface;
pub use components::switch::Switch;
pub use components::switch::SwitchColors;
pub use components::switch::SwitchDefaults;
pub use components::switch::SwitchState;
pub use components::text::text;
pub use components::text::with_override as text_with_override;
pub use components::text::with_style as text_with_style;
pub use components::text_field::ConnectedTextFields;
pub use components::text_field::OutlinedSecureTextField;
pub use components::text_field::OutlinedTextField;
pub use components::text_field::OutlinedTextFieldDefaults;
pub use components::text_field::SecureTextField;
pub use components::text_field::TextField;
pub use components::text_field::TextFieldBuilder;
pub use components::text_field::TextFieldColors;
pub use components::text_field::TextFieldDefaults;
pub use components::text_field::TextFieldError;
pub use components::text_field::TextFieldLabelPosition;
pub use components::text_field::TextFieldLineLimits;
pub use components::text_field::TextFieldMotion;
pub use components::text_field::TextFieldPalette;
pub use components::text_field::TextFieldSlot;
pub use components::time_picker::TimeInput;
pub use components::time_picker::TimeInputColors;
pub use components::time_picker::TimeInputDefaults;
pub use components::time_picker::TimePicker;
pub use components::time_picker::TimePickerColors;
pub use components::time_picker::TimePickerDefaults;
pub use components::time_picker::TimePickerDialogDefaults;
pub use components::time_picker::TimePickerDisplayMode;
pub use components::time_picker::TimePickerLayoutType;
pub use components::time_picker::TimePickerSelectionMode;
pub use components::time_picker::TimePickerShapes;
pub use components::time_picker::TimePickerState;
pub use components::time_picker::TimeScroll;
pub use components::time_picker::VibrantTimePickerDialog;
pub use components::toggle_button::ToggleButton;
pub use components::toggle_button::ToggleButtonColors;
pub use components::toggle_button::ToggleButtonDefaults;
pub use components::toggle_button::ToggleButtonShapes;
pub use components::toggle_button::ToggleButtonSize;
pub use components::toggle_button::ToggleButtonStyle;
pub use components::wavy_progress::CircularWavyProgressIndicator;
pub use components::wavy_progress::LinearWavyProgressIndicator;
pub use components::wavy_progress::ProgressIndicatorError;
pub use components::wavy_progress::WavyProgressStroke;
pub use components::wavy_progress::default_wavy_amplitude;
pub use elevation::AbsoluteTonalElevation;
pub use elevation::AnimatedElevation;
pub use elevation::Elevation;
pub use elevation::TonalElevationEnabled;
pub use interaction::FocusIndicator;
pub use interaction::Indication;
pub use interaction::IndicationBinding;
pub use interaction::InsetFocusRing;
pub use interaction::InteractionBatch;
pub use interaction::LocalRippleConfiguration;
pub use interaction::OverscrollPolicy;
pub use interaction::PressEventBatch;
pub use interaction::PressId;
pub use interaction::PressInput;
pub use interaction::PressInteraction;
pub use interaction::PressInteractionReceiver;
pub use interaction::PressInteractionSource;
pub use interaction::ResolvedRipple;
pub use interaction::ResolvedRippleFocus;
pub use interaction::RippleAlpha;
pub use interaction::RippleCircle;
pub use interaction::RippleConfiguration;
pub use interaction::RippleDrawLayer;
pub use interaction::RippleError;
pub use interaction::RippleFocusConfiguration;
pub use interaction::RippleFrame;
pub use interaction::RippleInteraction;
pub use interaction::RippleLayout;
pub use interaction::RippleParameters;
pub use interaction::RippleState;
pub use interaction::RippleThemeConfiguration;
pub use interaction::RippleTokens;
pub use interaction::ScrimTokens;
pub use interaction::ScrollViewport;
pub use interaction::StateLayer;
pub use interaction::StretchOverscroll;
pub use interaction::TextSelectionColors;
pub use interaction::TouchPressAdapter;
pub use interaction::TouchPressCandidate;
pub use interaction::TouchTarget;
pub use interaction::arbitrate_touch_target;
pub use layout::InteractiveComponentLayout;
pub use layout::InteractiveComponentLayoutState;
pub use layout::InteractiveComponentPlacement;
pub use layout::MeasurementToken;
pub use layout::MinimumInteractiveComponentSize;
pub use material_shapes::MaterialShapes;
pub use material_shapes::Morph;
pub use material_shapes::RoundedPolygon;
pub use motion::AnimatedValue;
pub use motion::MaterialEasing;
pub use motion::MaterialValue;
pub use motion::MotionError;
pub use motion::MotionRole;
pub use motion::MotionScheme;
pub use motion::MotionSpec;
pub use motion::SpringSpec;
pub use motion::TweenAnimation;
pub use motion::ValueSample;
pub use shape::AnimatedShape;
pub use shape::CompositorClip;
pub use shape::CornerBasedShape;
pub use shape::CornerSize;
pub use shape::CornerTreatment;
pub use shape::LayoutDirection;
pub use shape::OpticalCentering;
pub use shape::Shape;
pub use shape::ShapeConversionError;
pub use shape::ShapeMaskError;
pub use shape::ShapeOutline;
pub use shape::ShapeRole;
pub use shape::Shapes;
pub use theme::MaterialExpressiveTheme;
pub use theme::SurfaceApplyError;
pub use theme::SurfaceScope;
pub use theme::SurfaceStyle;
pub use theme::TextStyleScope;
pub use theme::ThemeScope;
pub use theme::ThemeValues;
pub use theme::apply_surface;
pub use typography::LayoutDefaults;
pub use typography::TextLayoutError;
pub use typography::TextLayoutOptions;
pub use typography::TextOverflow;
pub use typography::TextStyleOverride;
pub use typography::TypefaceTokens;
pub use typography::Typography;
pub use typography::TypographyRole;
pub use typography::TypographyStyle;
