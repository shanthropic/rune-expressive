// Copyright 2024 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Horizontal and vertical floating toolbars from AndroidX Material3
//! 1.6.0-alpha03 `FloatingToolbar.kt`, tokens 41.1.19.
//!
//! Retain a [`FloatingToolbarState`] per toolbar and poll it from the app
//! hook. Without a FAB, expansion reveals optional leading and trailing
//! groups. With a FAB, it reveals the entire strip next to the anchored
//! button. Use [`crate::components::app_bar::AppBarRow`] in the content
//! slot for adaptive overflow. Observe the scrolling page separately using
//! [`FloatingToolbarState::bind_viewport`] or [`FloatingToolbarState::bind_expansion`].
//!
//! Give the toolbar a bounded main axis with `max_extent` for placement in a
//! panel. Rune cannot query the parent's incoming constraints or its edge
//! distance before layout. Defaults assume a window with 16 dp insets. For RTL
//! use both `El::dir` and an inherited [`crate::shape::LayoutDirection`].
//! Screen-reader activity approximates touch exploration; on hosts without
//! detection use `touch_exploration(true)`. Rune supplies rectangular hit
//! targets and approximates platform shadows. Unsupported path clips return
//! [`RippleError::Shape`]; see [`crate::shape`].
//!
//! During partial exit without a FAB, the toolbar removes keyboard focus from
//! direct slot controls and adaptive actions while leaving pointer input active.
//! Rune's `focusable(false)` does not propagate through custom wrappers. Apply
//! it to nested controls yourself if they should also skip focus during exit.
//! With snapping enabled, a released displacement under 1% returns to zero
//! without animation so the controls can take focus again.

mod layout;
mod state;

pub use state::FloatingToolbarExitDirection;
pub use state::FloatingToolbarScrollBehavior;
pub use state::FloatingToolbarScrollThresholds;
pub use state::FloatingToolbarState;

use rune::{Color, Cx, El, el};

use super::button::{
    ButtonElevation, ButtonFace, ButtonInteractions, ButtonShapes, ButtonSizing, button_direction,
};
use super::fab::FloatingActionButtonSize;
use crate::color::ColorScheme;
use crate::elevation::Elevation;
use crate::interaction::{Indication, RippleError, RippleLayout};
use crate::layout::MeasurementToken;
use crate::motion::MotionSpec;
use crate::shape::{Shape, ShapeRole};
use crate::theme::ThemeValues;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FloatingToolbarHorizontalFabPosition {
    Start,
    #[default]
    End,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FloatingToolbarVerticalFabPosition {
    Top,
    #[default]
    Bottom,
}

/// Standard or vibrant toolbar and companion FAB colors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FloatingToolbarColors {
    pub toolbar_container: Color,
    pub toolbar_content: Color,
    pub fab_container: Color,
    pub fab_content: Color,
}

impl FloatingToolbarColors {
    pub fn standard(scheme: &ColorScheme) -> Self {
        Self {
            toolbar_container: scheme.surface_container,
            toolbar_content: scheme
                .content_color_for(scheme.surface_container)
                .unwrap_or(scheme.on_surface),
            fab_container: scheme.primary_container,
            fab_content: scheme
                .content_color_for(scheme.primary_container)
                .unwrap_or(scheme.on_primary_container),
        }
    }

    pub fn vibrant(scheme: &ColorScheme) -> Self {
        Self {
            toolbar_container: scheme.primary_container,
            toolbar_content: scheme
                .content_color_for(scheme.primary_container)
                .unwrap_or(scheme.on_primary_container),
            fab_container: scheme.tertiary_container,
            fab_content: scheme
                .content_color_for(scheme.tertiary_container)
                .unwrap_or(scheme.on_tertiary_container),
        }
    }
}

/// `FloatingToolbarDefaults` uses explicit elevations in preference to the
/// generic toolbar elevation token. Padding order: start, top, end, bottom.
pub struct FloatingToolbarDefaults;

impl FloatingToolbarDefaults {
    pub const CONTAINER_SIZE_DP: f32 = 64.0;
    pub const CONTENT_PADDING_DP: [f32; 4] = [MeasurementToken::Space100.dp(); 4];
    pub const SCREEN_OFFSET_DP: f32 = MeasurementToken::Space200.dp();
    pub const TOOLBAR_TO_FAB_GAP_DP: f32 = MeasurementToken::Space100.dp();
    pub const SCROLL_DISTANCE_THRESHOLD_DP: f32 = 40.0;
    pub const EXPANDED_ELEVATION_DP: f32 = Elevation::Level0.dp();
    pub const EXPANDED_ELEVATION_WITH_FAB_DP: f32 = Elevation::Level1.dp();
    pub const COLLAPSED_ELEVATION_DP: f32 = Elevation::Level0.dp();
    pub const FAB_SIZE_DP: f32 = 56.0;
    pub const COLLAPSED_FAB_SIZE_DP: f32 = FloatingActionButtonSize::Medium.height_dp();
}

type Slot<'a, S> = Box<dyn FnOnce(&mut Cx<S>) -> Vec<El> + 'a>;
type FabSlot<'a, S> = Box<
    dyn FnOnce(
            &mut Cx<S>,
            &ButtonInteractions,
            f32,
            FloatingToolbarColors,
        ) -> Result<El, RippleError>
        + 'a,
>;

enum Content<'a, S: 'static> {
    Groups {
        leading: Option<Slot<'a, S>>,
        trailing: Option<Slot<'a, S>>,
    },
    Fab(FabSlot<'a, S>),
}

impl<'a, S: 'static> Content<'a, S> {
    fn set_group(&mut self, first: bool, slot: Slot<'a, S>) {
        match self {
            Self::Groups { leading, .. } if first => *leading = Some(slot),
            Self::Groups { trailing, .. } => *trailing = Some(slot),
            Self::Fab(_) => {
                let (leading, trailing) = if first {
                    (Some(slot), None)
                } else {
                    (None, Some(slot))
                };
                *self = Self::Groups { leading, trailing };
            }
        }
    }
}

struct Toolbar<'a, S: 'static> {
    vertical: bool,
    expanded: bool,
    content: Content<'a, S>,
    fab_first: bool,
    colors: Option<FloatingToolbarColors>,
    padding: [f32; 4],
    shape: Option<Shape>,
    max_extent: Option<f32>,
    elevations: Option<[f32; 2]>,
    spec: Option<MotionSpec>,
    scroll: Option<FloatingToolbarScrollBehavior>,
    exploration: bool,
    action_labels: [String; 2],
    alignment_lines: [f32; 2],
}

macro_rules! toolbar {
    ($name:ident, $vertical:expr, $position:ty, $first:path) => {
        /// An Expressive floating action strip. Build content in logical order
        /// so Rune can mirror horizontal layout and preserve keyboard order.
        pub struct $name<'a, S: 'static>(Toolbar<'a, S>);

        impl<'a, S: 'static> $name<'a, S> {
            pub fn new(expanded: bool) -> Self {
                Self(Toolbar {
                    vertical: $vertical,
                    expanded,
                    content: Content::Groups {
                        leading: None,
                        trailing: None,
                    },
                    fab_first: false,
                    colors: None,
                    padding: FloatingToolbarDefaults::CONTENT_PADDING_DP,
                    shape: None,
                    max_extent: None,
                    elevations: None,
                    spec: None,
                    scroll: None,
                    exploration: false,
                    action_labels: ["Expand toolbar".into(), "Collapse toolbar".into()],
                    alignment_lines: [0.0; 2],
                })
            }

            /// Optional actions revealed before the main content. Setting a
            /// side group switches back to the layout without a companion FAB.
            pub fn leading_content<I: IntoIterator<Item = El>>(
                mut self,
                build: impl FnOnce(&mut Cx<S>) -> I + 'a,
            ) -> Self {
                self.0
                    .content
                    .set_group(true, Box::new(move |cx| build(cx).into_iter().collect()));
                self
            }

            /// Optional actions revealed after the main content. Setting a
            /// side group switches back to the layout without a companion FAB.
            pub fn trailing_content<I: IntoIterator<Item = El>>(
                mut self,
                build: impl FnOnce(&mut Cx<S>) -> I + 'a,
            ) -> Self {
                self.0
                    .content
                    .set_group(false, Box::new(move |cx| build(cx).into_iter().collect()));
                self
            }

            /// Switch to the companion FAB layout, replacing the optional side
            /// groups. The builder receives the resolved tint and 24 dp icon size.
            pub fn floating_action_button(
                mut self,
                label: impl Into<String>,
                icon: impl FnOnce(Color, f32) -> El + 'a,
                on_click: impl Fn(&mut S) + 'static,
            ) -> Self {
                let label = label.into();
                self.0.content = Content::Fab(Box::new(move |cx, interactions, size, colors| {
                    fab(cx, interactions, size, colors, label, icon, on_click)
                }));
                self
            }

            /// Supply your own independently interactive button. Fill the animated
            /// square of the given size, including spring overshoot beyond the
            /// resting sizes. Retain and poll custom interactions yourself.
            pub fn custom_floating_action_button(
                mut self,
                build: impl FnOnce(&mut Cx<S>, f32, FloatingToolbarColors) -> El + 'a,
            ) -> Self {
                self.0.content = Content::Fab(Box::new(move |cx, interactions, size, colors| {
                    interactions.clear();
                    Ok(build(cx, size, colors))
                }));
                self
            }

            /// Defaults to logical end horizontally and bottom vertically.
            pub fn floating_action_button_position(mut self, position: $position) -> Self {
                self.0.fab_first = matches!(position, $first);
                self
            }

            pub fn colors(mut self, colors: FloatingToolbarColors) -> Self {
                self.0.colors = Some(colors);
                self
            }
            pub fn content_padding(mut self, padding: [f32; 4]) -> Self {
                self.0.padding = padding;
                self
            }
            pub fn shape(mut self, shape: Shape) -> Self {
                self.0.shape = Some(shape);
                self
            }

            /// Total available width (vertical: height) in dp including padding,
            /// gap and any companion button. Defaults to the window less two
            /// screen offsets. Keep at least one action accessible when expanded.
            pub fn max_extent(mut self, dp: f32) -> Self {
                self.0.max_extent = dp.is_finite().then_some(dp.max(0.0));
                self
            }
            pub fn shadow_elevations(mut self, collapsed: f32, expanded: f32) -> Self {
                self.0.elevations = Some([collapsed, expanded]);
                self
            }
            pub fn animation_spec(mut self, spec: impl Into<MotionSpec>) -> Self {
                self.0.spec = Some(spec.into());
                self
            }
            pub fn scroll_behavior(mut self, behavior: FloatingToolbarScrollBehavior) -> Self {
                self.0.scroll = Some(behavior);
                self
            }
            pub fn touch_exploration(mut self, active: bool) -> Self {
                self.0.exploration = active;
                self
            }
            pub fn accessibility_labels(
                mut self,
                expand: impl Into<String>,
                collapse: impl Into<String>,
            ) -> Self {
                self.0.action_labels = [expand.into(), collapse.into()];
                self
            }

            /// Rune does not propagate custom alignment lines. For asymmetric
            /// minimum-target padding, supply the inset from left and top to the
            /// main visual in dp. The default assumes symmetric icon targets.
            pub fn minimum_interactive_insets(mut self, left: f32, top: f32) -> Self {
                self.0.alignment_lines = [left, top];
                self
            }

            /// Return the central actions in logical order. This slot inherits
            /// the toolbar content color. A companion FAB leaves the expanded
            /// footprint in place while collapsing towards its fixed edge.
            pub fn view<I: IntoIterator<Item = El>>(
                self,
                cx: &mut Cx<S>,
                state: &FloatingToolbarState,
                build: impl FnOnce(&mut Cx<S>) -> I,
            ) -> Result<El, RippleError> {
                self.0.render(cx, state, build)
            }
        }
    };
}

toolbar!(
    HorizontalFloatingToolbar,
    false,
    FloatingToolbarHorizontalFabPosition,
    FloatingToolbarHorizontalFabPosition::Start
);
toolbar!(
    VerticalFloatingToolbar,
    true,
    FloatingToolbarVerticalFabPosition,
    FloatingToolbarVerticalFabPosition::Top
);

fn fab<S: 'static>(
    cx: &Cx<S>,
    interactions: &ButtonInteractions,
    size: f32,
    colors: FloatingToolbarColors,
    label: String,
    icon: impl FnOnce(Color, f32) -> El,
    on_click: impl Fn(&mut S) + 'static,
) -> Result<El, RippleError> {
    // The toolbar's own companion always uses the large shape and Level2
    // elevation, even at the medium endpoint of its animated size range.
    let theme = ThemeValues::current(cx);
    let shape = theme.shapes.get(ShapeRole::Large);
    let direction = button_direction(cx);
    // Both dimensions change each frame. Feed the current bounds to the
    // indication before the face reads the previous layout's measured height.
    let outline = shape
        .resolve_outline([0.0, 0.0, size, size], direction)
        .map_err(RippleError::Shape)?;
    let configuration = match Indication::current(cx).unwrap_or_default() {
        Indication::None => None,
        Indication::Ripple(params) => {
            params.resolve_in(cx, colors.fab_content, &theme.color_scheme)
        }
    };
    interactions.sync(
        cx,
        configuration,
        RippleLayout {
            size: [size; 2],
            bounded_clip: Some(outline.clone()),
            focus_ring_shape: Some(outline),
        },
    )?;
    let resting = Elevation::Level2.dp();
    ButtonFace {
        enabled: true,
        colors: (colors.fab_container, colors.fab_content),
        shapes: ButtonShapes {
            shape: shape.clone(),
            pressed_shape: shape,
        },
        elevation: ButtonElevation {
            resting,
            pressed: resting,
            focused: resting,
            hovered: Elevation::Level3.dp(),
            disabled: 0.0,
        },
        border: None,
        size: [size; 2],
        direction,
        optical: None,
        checked: None,
        sizing: ButtonSizing::Icon,
    }
    .view(
        cx,
        Some(interactions),
        el().size(size, size)
            .label(&label)
            .help(label)
            .help_above()
            .on_press(on_click),
        el().size(size, size),
        icon(colors.fab_content, 24.0),
    )
}
