// Copyright 2021, 2024, 2025 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Expressive top app bars from AndroidX Material3 1.6.0-alpha03 `AppBar.kt`
//! and `AppBar{,Small,MediumFlexible,LargeFlexible}Tokens.kt` (41.1.19).

mod layout;

use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use rune::{Color, Cx, El, Live, Provided, Tx, row};

use super::{BarClip, TopAppBarState};
use crate::motion::{
    ColorLane, MaterialEasing, MaterialValue, MotionError, MotionRole, MotionSpec,
};
use crate::theme::{TextStyleScope, ThemeValues};
use crate::{ContentColor, TypographyRole};

/// Logical alignment of both the title block and its individual slots.
/// Centering uses the entire inset bar, constrained by the navigation and action slots.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TopAppBarAlignment {
    #[default]
    Start,
    Center,
    /// Material constrains title width by both paddings, then places the
    /// title against the unpadded action width plus the start offset. Custom
    /// horizontal padding can therefore put the title under the actions.
    End,
}

/// The container and four independent slot foregrounds. Use struct update
/// syntax with [`TopAppBarDefaults::top_app_bar_colors`] for partial overrides.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TopAppBarColors {
    pub container: Color,
    pub scrolled_container: Color,
    pub navigation_icon: Color,
    pub title: Color,
    pub action_icon: Color,
    pub subtitle: Color,
}

impl TopAppBarColors {
    /// `FastOutLinearIn` followed by Compose's alpha/Oklab interpolation.
    pub fn container_color(self, fraction: f32) -> Color {
        if fraction <= 0.0 || fraction.is_nan() || self.container == self.scrolled_container {
            return self.container;
        }
        if fraction >= 1.0 {
            return self.scrolled_container;
        }
        let t = MaterialEasing::FastOutLinearIn.transform(fraction);
        let start = self.container.to_vector();
        let end = self.scrolled_container.to_vector();
        Color::from_vector(std::array::from_fn(|i| (1.0 - t) * start[i] + t * end[i]))
    }
}

/// Dimensions in logical dp before window insets. The actual height grows
/// when the measured title and subtitle need more space.
pub struct TopAppBarDefaults;

impl TopAppBarDefaults {
    pub const CONTENT_PADDING_DP: [f32; 4] = [0.0; 4];
    pub const EXPANDED_HEIGHT_DP: f32 = 64.0;
    pub const COLLAPSED_HEIGHT_DP: f32 = Self::EXPANDED_HEIGHT_DP;
    pub const MEDIUM_FLEXIBLE_EXPANDED_HEIGHT_DP: f32 = 112.0;
    pub const MEDIUM_FLEXIBLE_WITH_SUBTITLE_EXPANDED_HEIGHT_DP: f32 = 136.0;
    pub const LARGE_FLEXIBLE_EXPANDED_HEIGHT_DP: f32 = 120.0;
    pub const LARGE_FLEXIBLE_WITH_SUBTITLE_EXPANDED_HEIGHT_DP: f32 = 152.0;

    /// Physical `[top, right, bottom, left]` insets. Rune reports the host
    /// safe area, which may include cutouts in addition to system bars.
    pub fn window_insets<S: 'static>(cx: &Cx<S>) -> [f32; 4] {
        let [top, right, _, left] = cx.safe_area();
        [top, right, 0.0, left]
    }

    pub fn top_app_bar_colors<S: 'static>(cx: &Cx<S>) -> TopAppBarColors {
        let scheme = ThemeValues::current(cx).color_scheme;
        TopAppBarColors {
            container: scheme.surface,
            scrolled_container: scheme.surface_container,
            navigation_icon: scheme.on_surface,
            title: scheme.on_surface,
            action_icon: scheme.on_surface_variant,
            subtitle: scheme.on_surface_variant,
        }
    }
}

/// Retain one scope per mounted top bar. It owns the measurement identity,
/// independent slot providers, and the single-row container's color motion.
/// Call [`Self::poll`] from the application poll hook for [`TopAppBar`]. Poll
/// the optional scroll controller and any interactive children separately.
///
/// Rune's keyed layout reads refine the title width, height and alignment
/// during layout. Use a bounded width, including inside a scrolling parent.
/// Rune has no last-baseline query for arbitrary custom content. Medium and
/// large flexible bars estimate its descent from the slot's resolved font;
/// use [`TwoRowsTopAppBar`] to control the expanded bottom padding yourself.
/// Inactive title copies are hidden from accessibility and made inert at the
/// halfway point. Navigation, actions and custom label slots that fall entirely
/// outside the row are inert. Return each action separately: Rune exposes the
/// slot's layout rectangle, not individual targets inside caller content or
/// their animated paint transforms.
pub struct TopAppBarScope {
    key: String,
    text: [[TextStyleScope; 2]; 2],
    baseline: RefCell<Option<layout::BaselineMeasurement>>,
    icons: [RefCell<Option<Provided<ContentColor>>>; 2],
    action_space: RefCell<Option<Provided<super::ActionSpace>>>,
    fill: RefCell<Option<ContainerMotion>>,
}

impl Default for TopAppBarScope {
    fn default() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self {
            key: format!("material-top-bar-{}", NEXT.fetch_add(1, Ordering::Relaxed)),
            text: Default::default(),
            baseline: RefCell::new(None),
            icons: Default::default(),
            action_space: Default::default(),
            fill: RefCell::new(None),
        }
    }
}

struct ContainerMotion {
    live: Live<Color>,
    lane: ColorLane,
    target: Color,
    effects: MotionSpec,
    last_frame: Duration,
}

impl TopAppBarScope {
    pub fn new() -> Self {
        Self::default()
    }

    /// Advance `animateColorAsState` on Rune's scaled clock. The live fill
    /// redraws directly; this call never requires a view rebuild.
    pub fn poll(&self, tx: &mut Tx) -> Result<(), MotionError> {
        if !tx.window_visible() {
            // Rune polls once when the window becomes visible again.
            return Ok(());
        }
        let mut fill = self.fill.borrow_mut();
        let Some(fill) = fill.as_mut() else {
            return Ok(());
        };
        if !fill.lane.needs_frame() && fill.lane.target() == fill.target {
            return Ok(());
        }
        fill.effects.validate()?;
        let now = Duration::try_from_secs_f64(tx.t()).map_err(|_| MotionError::InvalidTime)?;
        let mut lane = fill.lane.clone();
        let color = lane.advance_as_state(fill.target, fill.effects, now, fill.last_frame)?;
        fill.live.snap(color);
        fill.last_frame = now;
        fill.lane = lane;
        if fill.lane.needs_frame() {
            tx.wake_after(Duration::ZERO);
        }
        Ok(())
    }

    fn single_row_fill<S: 'static>(&self, cx: &Cx<S>, bar: El, target: Color) -> El {
        let effects = ThemeValues::current(cx).motion(MotionRole::DefaultEffects);
        let mut retained = self.fill.borrow_mut();
        let fill = retained.get_or_insert_with(|| ContainerMotion {
            live: Live::new(target),
            lane: ColorLane::rest(target),
            target,
            effects,
            last_frame: Duration::ZERO,
        });
        fill.target = target;
        fill.effects = effects;
        if cx.is_reduced_motion() {
            fill.lane = ColorLane::rest(target);
            fill.live.snap(target);
        }
        let bar = bar.live_fill(&fill.live);
        if fill.lane.target() != target {
            bar.child(crate::motion::poll_after_build())
        } else {
            bar
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Single,
    Medium,
    Large,
    Custom,
}

impl Kind {
    fn expanded_height(self, subtitle: bool) -> f32 {
        use TopAppBarDefaults as D;
        match (self, subtitle) {
            (Self::Single, _) => D::EXPANDED_HEIGHT_DP,
            (Self::Medium | Self::Custom, false) => D::MEDIUM_FLEXIBLE_EXPANDED_HEIGHT_DP,
            (Self::Medium | Self::Custom, true) => {
                D::MEDIUM_FLEXIBLE_WITH_SUBTITLE_EXPANDED_HEIGHT_DP
            }
            (Self::Large, false) => D::LARGE_FLEXIBLE_EXPANDED_HEIGHT_DP,
            (Self::Large, true) => D::LARGE_FLEXIBLE_WITH_SUBTITLE_EXPANDED_HEIGHT_DP,
        }
    }

    fn roles(self, expanded: bool) -> [TypographyRole; 2] {
        use TypographyRole::*;
        match (self, expanded) {
            (Self::Single, _) | (_, false) => [TitleLarge, LabelMedium],
            (Self::Medium | Self::Custom, true) => [HeadlineMedium, LabelLarge],
            (Self::Large, true) => [DisplaySmall, TitleMedium],
        }
    }
}

type IconSlot<'a, S> = Box<dyn FnOnce(&mut Cx<S>) -> El + 'a>;
type ActionSlot<'a, S> = Box<dyn FnOnce(&mut Cx<S>, &BarClip<'_>) -> El + 'a>;
type TextSlot<'a, S> = Box<dyn FnMut(&mut Cx<S>, bool) -> El + 'a>;

enum Label<'a, S: 'static> {
    Text(String),
    Custom(TextSlot<'a, S>),
}

struct Bar<'a, S: 'static> {
    kind: Kind,
    title: Label<'a, S>,
    subtitle: Option<Label<'a, S>>,
    navigation: Option<IconSlot<'a, S>>,
    actions: Option<ActionSlot<'a, S>>,
    alignment: TopAppBarAlignment,
    colors: Option<TopAppBarColors>,
    expanded: Option<f32>,
    collapsed: f32,
    padding: [f32; 4],
    insets: Option<[f32; 4]>,
    scroll: Option<TopAppBarState>,
}

impl<'a, S: 'static> Bar<'a, S> {
    fn new(kind: Kind, title: Label<'a, S>) -> Self {
        Self {
            kind,
            title,
            subtitle: None,
            navigation: None,
            actions: None,
            alignment: TopAppBarAlignment::Start,
            colors: None,
            expanded: None,
            collapsed: TopAppBarDefaults::COLLAPSED_HEIGHT_DP,
            padding: TopAppBarDefaults::CONTENT_PADDING_DP,
            insets: None,
            scroll: None,
        }
    }
}

macro_rules! top_bar {
    ($(#[$meta:meta])* $name:ident, $kind:ident) => {
        $(#[$meta])*
        pub struct $name<'a, S: 'static>(Bar<'a, S>);

        impl<'a, S: 'static> $name<'a, S> {
            const KIND: Kind = Kind::$kind;

            /// A single-line title with end ellipsis, as in the Material samples.
            pub fn new(title: impl Into<String>) -> Self {
                Self(Bar::new(Self::KIND, Label::Text(title.into())))
            }

            /// A single-line subtitle with end ellipsis. Omitting this leaves
            /// the subtitle slot empty and selects the shorter flexible height.
            pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
                self.0.subtitle = Some(Label::Text(subtitle.into()));
                self
            }

            /// Build the logical start control with the navigation foreground.
            pub fn navigation_icon(mut self, build: impl FnOnce(&mut Cx<S>) -> El + 'a) -> Self {
                self.0.navigation = Some(Box::new(build));
                self
            }

            /// Build the end-aligned row in logical order. Return one
            /// [`super::AppBarRow`] for adaptive overflow, or supply individual
            /// controls that fit the width.
            pub fn actions<I: IntoIterator<Item = El>>(
                mut self,
                build: impl FnOnce(&mut Cx<S>) -> I + 'a,
            ) -> Self {
                self.0.actions = Some(Box::new(move |cx, clip| {
                    let actions = build(cx).into_iter().enumerate().map(|(i, action)| {
                        clip.slot(cx, layout::ACTIONS, action, i)
                    });
                    row().items_center().justify_end().children(actions)
                }));
                self
            }

            pub fn title_horizontal_alignment(mut self, alignment: TopAppBarAlignment) -> Self {
                self.0.alignment = alignment;
                self
            }

            pub fn colors(mut self, colors: TopAppBarColors) -> Self {
                self.0.colors = Some(colors);
                self
            }

            /// Requested total in dp before insets and content padding.
            /// A negative or non-finite value restores the default.
            pub fn expanded_height(mut self, dp: f32) -> Self {
                self.0.expanded = (dp.is_finite() && dp >= 0.0).then_some(dp);
                self
            }

            /// Physical `[top, right, bottom, left]` as in [`Cx::safe_area`].
            /// Set `[0.0; 4]` when a parent already reserves the safe area.
            pub fn window_insets(mut self, insets: [f32; 4]) -> Self {
                self.0.insets = Some(insets);
                self
            }

            /// Attach a retained scroll controller. Forward content scrolling
            /// to the same state and poll it from the application hook.
            pub fn scroll_behavior(mut self, state: &TopAppBarState) -> Self {
                self.0.scroll = Some(state.clone());
                self
            }

            /// Build in a bounded column with one retained [`TopAppBarScope`].
            /// Custom labels inherit Material text style and content color;
            /// use [`crate::text`] or explicitly style raw Rune primitives.
            /// Use [`crate::LayoutDirection`] for directional icon painting;
            /// slot positions follow Rune's inherited direction automatically.
            ///
            /// # Panics
            /// If a two-row bar's expanded height is below its collapsed height.
            #[track_caller]
            pub fn view(self, cx: &mut Cx<S>, scope: &TopAppBarScope) -> El {
                self.0.render(cx, scope)
            }
        }
    };
}

top_bar!(
    /// Single-row Expressive title and subtitle, centered vertically between
    /// the optional navigation and action slots. Poll [`TopAppBarScope::poll`]
    /// to animate container changes when content passes behind the bar.
    TopAppBar, Single
);
top_bar!(
    /// Flexible medium bar. Its lower row uses `HeadlineMedium` and `LabelLarge`.
    /// The last text baseline targets 24 dp above the bottom when space permits.
    MediumFlexibleTopAppBar, Medium
);
top_bar!(
    /// Flexible large bar. Its lower row uses `DisplaySmall` and `TitleMedium`.
    /// The last text baseline targets 28 dp above the bottom when space permits.
    LargeFlexibleTopAppBar, Large
);
top_bar!(
    /// Custom collapsed and expanded content with medium flexible defaults.
    /// Expanded content is bottom aligned with no automatic baseline padding.
    TwoRowsTopAppBar, Custom
);

macro_rules! shared_labels {
    ($($name:ident),+) => {$(
        impl<'a, S: 'static> $name<'a, S> {
            /// A custom title. Flexible bars build the slot once in each
            /// typography scope, including the currently transparent row.
            pub fn with_title(mut build: impl FnMut(&mut Cx<S>) -> El + 'a) -> Self {
                Self(Bar::new(Self::KIND, Label::Custom(Box::new(move |cx, _| build(cx)))))
            }

            /// Replace the subtitle with caller content.
            pub fn subtitle_content(mut self, mut build: impl FnMut(&mut Cx<S>) -> El + 'a) -> Self {
                self.0.subtitle = Some(Label::Custom(Box::new(move |cx, _| build(cx))));
                self
            }
        }
    )+};
}

shared_labels!(TopAppBar, MediumFlexibleTopAppBar, LargeFlexibleTopAppBar);

impl<S: 'static> TopAppBar<'_, S> {
    /// Extra logical `[start, top, end, bottom]` in dp. Vertical padding
    /// increases the measured height and the available collapse range.
    pub fn content_padding(mut self, padding: [f32; 4]) -> Self {
        self.0.padding = padding;
        self
    }
}

macro_rules! two_rows {
    ($($name:ident),+) => {$(
        impl<S: 'static> $name<'_, S> {
            /// Requested upper row height in dp. Negative or non-finite values
            /// restore the default. This must not exceed the expanded height.
            pub fn collapsed_height(mut self, dp: f32) -> Self {
                self.0.collapsed = if dp.is_finite() && dp >= 0.0 {
                    dp
                } else {
                    TopAppBarDefaults::COLLAPSED_HEIGHT_DP
                };
                self
            }
        }
    )+};
}

two_rows!(
    MediumFlexibleTopAppBar,
    LargeFlexibleTopAppBar,
    TwoRowsTopAppBar
);

impl<'a, S: 'static> TwoRowsTopAppBar<'a, S> {
    /// Build both title slots. `expanded` is false for the upper row and
    /// true for the lower row. Use separate interaction state for each copy.
    pub fn with_title(build: impl FnMut(&mut Cx<S>, bool) -> El + 'a) -> Self {
        Self(Bar::new(Self::KIND, Label::Custom(Box::new(build))))
    }

    /// Replace the subtitle with distinct collapsed and expanded content.
    /// The second argument is `expanded`, as in [`Self::with_title`].
    pub fn subtitle_content(mut self, build: impl FnMut(&mut Cx<S>, bool) -> El + 'a) -> Self {
        self.0.subtitle = Some(Label::Custom(Box::new(build)));
        self
    }
}
