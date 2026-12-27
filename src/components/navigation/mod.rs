// Copyright 2024, 2026 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Short navigation bars and wide navigation rails from AndroidX Material3
//! 1.6.0-alpha03, tokens 41.1.19.
//!
//! Keep the selected destination in the application model. The containers keep
//! interaction state by index. Clear their retained state before replacing or
//! reordering destinations. The icon builder receives the index, tint and size
//! in dp; supply decorative content with no input handlers. For an icon without
//! a visible label use `icon_only` and give it a spoken name.
//!
//! ```text
//! let items = ["Inbox", "Sent", "Archive"].map(|name| {
//!     ShortNavigationBarItem::new(name, state.folder == name)
//! });
//! state.bar.view(cx, &items, folder_icon, |s, index| {
//!     s.folder = ["Inbox", "Sent", "Archive"][index];
//! })?
//! ```
//!
//! Rune has no intrinsic pass for arbitrary slot content. The adapters measure
//! plain text with Rune's text engine and reserve the icon token's square. Font
//! fallback and line breaking can differ from Android. Provide [`crate::LayoutDirection`]
//! alongside the Rune subtree direction so measurement and placement agree.

mod bar;
mod item;
mod rail;
mod state;

pub use bar::ShortNavigationBar;
pub use bar::ShortNavigationBarArrangement;
pub use bar::ShortNavigationBarDefaults;
pub use rail::ModalWideNavigationRail;
pub use rail::ModalWideNavigationRailProperties;
pub use rail::WideNavigationRail;
pub use rail::WideNavigationRailArrangement;
pub use rail::WideNavigationRailColors;
pub use rail::WideNavigationRailDefaults;
pub use rail::WideNavigationRailState;
pub use rail::WideNavigationRailValue;
pub use state::NavigationItemState;

use rune::Color;
use std::rc::Rc;

use crate::color::{ColorScheme, material_copy_alpha};
use crate::layout::MeasurementToken;

/// Padding in logical dp. Start and end mirror in right-to-left layouts.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NavigationPadding {
    pub start: f32,
    pub top: f32,
    pub end: f32,
    pub bottom: f32,
}

impl NavigationPadding {
    pub const fn all(dp: f32) -> Self {
        Self::symmetric(dp, dp)
    }

    pub const fn symmetric(horizontal: f32, vertical: f32) -> Self {
        Self {
            start: horizontal,
            top: vertical,
            end: horizontal,
            bottom: vertical,
        }
    }

    fn horizontal(self) -> f32 {
        self.start + self.end
    }

    fn vertical(self) -> f32 {
        self.top + self.bottom
    }

    fn valid(self) -> bool {
        [
            self.start,
            self.end,
            self.top,
            self.bottom,
            self.horizontal(),
            self.vertical(),
        ]
        .into_iter()
        .all(|v| v.is_finite() && v >= 0.0)
    }

    fn interpolate(self, end: Self, progress: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * progress.clamp(0.0, 1.0);
        Self {
            start: mix(self.start, end.start),
            top: mix(self.top, end.top),
            end: mix(self.end, end.end),
            bottom: mix(self.bottom, end.bottom),
        }
    }
}

/// Position of an icon relative to its label.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NavigationItemIconPosition {
    #[default]
    Top,
    Start,
}

/// Navigation item colors. A selected label appears inside the indicator only
/// when the icon is at the start, so it has a separate color in that position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NavigationItemColors {
    pub selected_icon: Color,
    pub selected_text_top: Color,
    pub selected_text_start: Color,
    pub selected_indicator: Color,
    pub unselected_icon: Color,
    pub unselected_text: Color,
    pub disabled_icon: Color,
    pub disabled_text: Color,
}

impl NavigationItemColors {
    fn from_scheme(scheme: &ColorScheme) -> Self {
        let disabled = material_copy_alpha(scheme.on_surface_variant, 0.38);
        Self {
            selected_icon: scheme.on_secondary_container,
            selected_text_top: scheme.secondary,
            selected_text_start: scheme.on_secondary_container,
            selected_indicator: scheme.secondary_container,
            unselected_icon: scheme.on_surface_variant,
            unselected_text: scheme.on_surface_variant,
            disabled_icon: disabled,
            disabled_text: disabled,
        }
    }

    pub fn icon_color(self, selected: bool, enabled: bool) -> Color {
        if !enabled {
            self.disabled_icon
        } else if selected {
            self.selected_icon
        } else {
            self.unselected_icon
        }
    }

    pub fn text_color(
        self,
        selected: bool,
        enabled: bool,
        position: NavigationItemIconPosition,
    ) -> Color {
        if !enabled {
            self.disabled_text
        } else if !selected {
            self.unselected_text
        } else if position == NavigationItemIconPosition::Top {
            self.selected_text_top
        } else {
            self.selected_text_start
        }
    }
}

/// Dimensions of a short navigation bar destination, in dp.
pub struct ShortNavigationBarItemDefaults;

impl ShortNavigationBarItemDefaults {
    pub const ICON_SIZE_DP: f32 = 24.0;
    pub const INDICATOR_WIDTH_DP: f32 = 56.0;
    pub const INDICATOR_HEIGHT_DP: f32 = 32.0;
    pub const START_INDICATOR_HEIGHT_DP: f32 = 40.0;
    pub const VERTICAL_PADDING_DP: f32 = MeasurementToken::Space75.dp();
    pub const ICON_LABEL_SPACE_DP: f32 = 4.0;

    pub fn colors(scheme: &ColorScheme) -> NavigationItemColors {
        NavigationItemColors::from_scheme(scheme)
    }
}

/// Dimensions and animated indicator padding for wide rail destinations.
pub struct WideNavigationRailItemDefaults;

impl WideNavigationRailItemDefaults {
    pub const ICON_SIZE_DP: f32 = 24.0;
    pub const INDICATOR_WIDTH_DP: f32 = 56.0;
    pub const INDICATOR_HEIGHT_DP: f32 = 32.0;
    pub const START_INDICATOR_HEIGHT_DP: f32 = 56.0;
    pub const ITEM_HORIZONTAL_PADDING_DP: f32 = 20.0;
    pub const TOP_ICON_LABEL_SPACE_DP: f32 = MeasurementToken::Space50.dp();
    pub const START_ICON_LABEL_SPACE_DP: f32 = MeasurementToken::Space100.dp();
    pub const INDICATOR_COLLAPSED_PADDING: NavigationPadding = NavigationPadding::symmetric(
        (Self::INDICATOR_WIDTH_DP - Self::ICON_SIZE_DP) / 2.0,
        (Self::INDICATOR_HEIGHT_DP - Self::ICON_SIZE_DP) / 2.0,
    );
    pub const INDICATOR_EXPANDED_PADDING: NavigationPadding = NavigationPadding::symmetric(
        MeasurementToken::Space200.dp(),
        (Self::START_INDICATOR_HEIGHT_DP - Self::ICON_SIZE_DP) / 2.0,
    );

    pub fn colors(scheme: &ColorScheme) -> NavigationItemColors {
        NavigationItemColors::from_scheme(scheme)
    }

    pub const fn icon_position_for(expanded: bool) -> NavigationItemIconPosition {
        if expanded {
            NavigationItemIconPosition::Start
        } else {
            NavigationItemIconPosition::Top
        }
    }

    pub fn indicator_padding(progress: f32) -> NavigationPadding {
        Self::INDICATOR_COLLAPSED_PADDING.interpolate(Self::INDICATOR_EXPANDED_PADDING, progress)
    }
}

#[derive(Clone, Debug)]
struct Destination {
    label: Rc<str>,
    show_label: bool,
    selected: bool,
    enabled: bool,
    position: Option<NavigationItemIconPosition>,
    colors: Option<NavigationItemColors>,
}

impl Destination {
    fn new(label: Rc<str>, selected: bool) -> Self {
        Self {
            label,
            show_label: true,
            selected,
            enabled: true,
            position: None,
            colors: None,
        }
    }
}

/// A destination in a [`ShortNavigationBar`]. Defaults to an icon above the label.
#[derive(Clone, Debug)]
pub struct ShortNavigationBarItem(Destination);

impl ShortNavigationBarItem {
    pub fn new(label: impl Into<Rc<str>>, selected: bool) -> Self {
        Self(Destination::new(label.into(), selected))
    }

    /// Omit visible text while keeping an accessible name on the tab.
    pub fn icon_only(name: impl Into<Rc<str>>, selected: bool) -> Self {
        let mut item = Self::new(name, selected);
        item.0.show_label = false;
        item
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.0.enabled = enabled;
        self
    }

    pub fn icon_position(mut self, position: NavigationItemIconPosition) -> Self {
        self.0.position = Some(position);
        self
    }

    pub fn colors(mut self, colors: NavigationItemColors) -> Self {
        self.0.colors = Some(colors);
        self
    }
}

/// A destination in a [`WideNavigationRail`] or [`ModalWideNavigationRail`].
/// By default its icon moves from above the label to its start on expansion.
#[derive(Clone, Debug)]
pub struct WideNavigationRailItem {
    item: Destination,
    collapsed: NavigationPadding,
    expanded: NavigationPadding,
}

impl WideNavigationRailItem {
    pub fn new(label: impl Into<Rc<str>>, selected: bool) -> Self {
        Self {
            item: Destination::new(label.into(), selected),
            collapsed: WideNavigationRailItemDefaults::INDICATOR_COLLAPSED_PADDING,
            expanded: WideNavigationRailItemDefaults::INDICATOR_EXPANDED_PADDING,
        }
    }

    /// Omit visible text. The circular indicator uses fixed padding in both states.
    pub fn icon_only(name: impl Into<Rc<str>>, selected: bool) -> Self {
        let mut item = Self::new(name, selected);
        item.item.show_label = false;
        item
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.item.enabled = enabled;
        self
    }

    pub fn icon_position(mut self, position: NavigationItemIconPosition) -> Self {
        self.item.position = Some(position);
        self
    }

    pub fn colors(mut self, colors: NavigationItemColors) -> Self {
        self.item.colors = Some(colors);
        self
    }

    /// Apply fixed padding inside the indicator at both icon positions.
    pub fn indicator_padding(self, padding: NavigationPadding) -> Self {
        self.indicator_paddings(padding, padding)
    }

    /// Interpolate between logical insets as the icon moves from top to start.
    /// A fixed top icon always uses `collapsed`; a fixed start icon always
    /// uses `expanded`, regardless of the rail's expansion state.
    pub fn indicator_paddings(
        mut self,
        collapsed: NavigationPadding,
        expanded: NavigationPadding,
    ) -> Self {
        self.collapsed = collapsed;
        self.expanded = expanded;
        self
    }
}
