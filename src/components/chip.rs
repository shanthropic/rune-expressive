// Copyright 2022, 2026 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Expressive selectable chips from AndroidX Material3 1.6.0-alpha03, `Chip.kt`
//! at `eb1a68925b0b9759246783c594a7533e600dbc8c`, token version 41.1.19.
//!
//! Retain one [`ChipState`] per chip and call [`ChipState::poll`] in the app poll
//! hook. The caller controls selection. All slots share one checkbox target;
//! include any meaning conveyed by icons in the accessible name.
//! Rune activates Enter on key-down and Space on key-up. Compose activates
//! both on key-up. Leaving the target cancels a pointer press until the next down.
//!
//! Rune has no touch expansion outside layout, so the target reserves at least
//! 48 dp in both dimensions. A keyed size read refines the initial 32 dp high
//! visual's clip and ripple after layout. Provide [`LayoutDirection`] alongside
//! an RTL Rune subtree for asymmetric ripple masks. Live clips require native
//! rounded corners; other outlines return [`RippleError::Shape`]. Shadows use
//! Rune's blur approximation of platform elevation.

mod defaults;
mod state;

pub use defaults::ChipPalette;
pub use defaults::ChipShapes;
pub use defaults::FilterChipDefaults;
pub use defaults::InputChipDefaults;
pub use defaults::SelectableChipColors;
pub use defaults::SelectableChipElevation;
pub use state::ChipState;

use rune::{Color, Cx, Direction, El, Icon, Spring, TxHandler, el, icon, text};

use crate::color::{ColorScheme, content_color_for, material_copy_alpha};
use crate::components::button::{button_direction, button_label};
use crate::elevation::{AbsoluteTonalElevation, apply_tonal_elevation};
use crate::interaction::{DISABLED_CONTENT_OPACITY, RippleError, RippleLayout, RippleParameters};
use crate::layout::{MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP, MinimumInteractiveComponentSize};
use crate::shape::LayoutDirection;
use crate::theme::{ThemeValues, surface_border};
use state::Style;

/// A flat filter with an outline when unselected.
pub struct FilterChip<'a>(Chip<'a>);

/// A filter with a raised surface and no default outline.
pub struct ElevatedFilterChip<'a>(Chip<'a>);

/// A selected or unselected input value, optionally represented by an avatar.
pub struct InputChip<'a>(Chip<'a>);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Filter,
    Elevated,
    Input,
}

type Decoration<'a> = Box<dyn FnOnce(Color, f32) -> El + 'a>;

struct Chip<'a> {
    kind: Kind,
    label: String,
    semantic_label: Option<String>,
    selected: bool,
    enabled: bool,
    leading: Option<Decoration<'a>>,
    trailing: Option<Decoration<'a>>,
    avatar: Option<Decoration<'a>>,
    icon_size: f32,
    avatar_size: f32,
    colors: Option<SelectableChipColors>,
    shapes: Option<ChipShapes>,
    elevation: SelectableChipElevation,
    border: Option<Option<(f32, Color)>>,
    padding: Option<[f32; 4]>,
    spacing: Option<[f32; 2]>,
}

macro_rules! chip_builder {
    ($name:ident, $kind:ident, $levels:expr) => {
        impl<'a> $name<'a> {
            /// The label also names the checkbox. Rebuild with the caller's selection.
            pub fn new(label: impl Into<String>, selected: bool) -> Self {
                Self(Chip {
                    kind: Kind::$kind,
                    label: label.into(),
                    semantic_label: None,
                    selected,
                    enabled: true,
                    leading: None,
                    trailing: None,
                    avatar: None,
                    icon_size: FilterChipDefaults::ICON_SIZE_DP,
                    avatar_size: InputChipDefaults::AVATAR_SIZE_DP,
                    colors: None,
                    shapes: None,
                    elevation: $levels,
                    border: None,
                    padding: None,
                    spacing: None,
                })
            }

            pub fn enabled(mut self, enabled: bool) -> Self {
                self.0.enabled = enabled;
                self
            }

            pub fn semantic_label(mut self, name: impl Into<String>) -> Self {
                self.0.semantic_label = Some(name.into());
                self
            }

            pub fn leading_icon(self, glyph: &'static Icon) -> Self {
                self.leading_content(move |color, size| icon(glyph, size).color(color))
            }

            pub fn trailing_icon(self, glyph: &'static Icon) -> Self {
                self.trailing_content(move |color, size| icon(glyph, size).color(color))
            }

            /// Decorative content at the logical start. Receives tint and square side in dp.
            pub fn leading_content(mut self, build: impl FnOnce(Color, f32) -> El + 'a) -> Self {
                self.0.leading = Some(Box::new(build));
                self
            }

            /// Decorative content at the logical end. Receives tint and square side in dp.
            pub fn trailing_content(mut self, build: impl FnOnce(Color, f32) -> El + 'a) -> Self {
                self.0.trailing = Some(Box::new(build));
                self
            }

            /// Override the 18 dp icon boxes. Avatar sizing is independent.
            pub fn icon_size(mut self, dp: f32) -> Self {
                self.0.icon_size = dp;
                self
            }

            pub fn colors(mut self, colors: SelectableChipColors) -> Self {
                self.0.colors = Some(colors);
                self
            }

            pub fn shapes(mut self, shapes: ChipShapes) -> Self {
                self.0.shapes = Some(shapes);
                self
            }

            /// Set shadow distances or pass `None` to remove elevation.
            pub fn elevation(mut self, levels: Option<SelectableChipElevation>) -> Self {
                self.0.elevation = levels.unwrap_or_default();
                self
            }

            /// Override the current state's outline with `(width_dp, color)` or remove it.
            pub fn border(mut self, stroke: Option<(f32, Color)>) -> Self {
                self.0.border = Some(stroke);
                self
            }

            /// Logical `[start, top, end, bottom]` padding in dp, outside the slot gaps.
            pub fn content_padding(mut self, dp: [f32; 4]) -> Self {
                self.0.padding = Some(dp);
                self
            }

            /// Override `[leading, trailing]` gaps in dp. Empty boxes still reserve a gap.
            pub fn horizontal_arrangement(mut self, spacing: [f32; 2]) -> Self {
                self.0.spacing = Some(spacing);
                self
            }

            /// Activate once per click, including activation while already selected.
            pub fn view_with_state<S: 'static>(
                self,
                cx: &Cx<S>,
                state: &ChipState,
                on_click: impl Fn(&mut S) + 'static,
            ) -> Result<El, RippleError> {
                self.0.view(cx, state, None, on_click)
            }

            /// Replace the visible label inside a retained LabelLarge and content-color
            /// scope. The constructor label remains the default accessible name.
            pub fn view_with_label_builder<S: 'static>(
                self,
                cx: &mut Cx<S>,
                state: &ChipState,
                build: impl FnOnce(&mut Cx<S>) -> El,
                on_click: impl Fn(&mut S) + 'static,
            ) -> Result<El, RippleError> {
                let theme = ThemeValues::current(cx);
                let color = self.0.palette(&theme.color_scheme).label;
                let label = state.label_scope().provide_content_color(
                    cx,
                    color,
                    theme.typography.label_large.as_override(),
                    build,
                );
                self.0.view(cx, state, Some(label), on_click)
            }
        }
    };
}

chip_builder!(
    FilterChip,
    Filter,
    FilterChipDefaults::filter_chip_elevation()
);
chip_builder!(
    ElevatedFilterChip,
    Elevated,
    FilterChipDefaults::elevated_filter_chip_elevation()
);
chip_builder!(InputChip, Input, InputChipDefaults::input_chip_elevation());

impl<'a> InputChip<'a> {
    /// Overrides the leading icon. Receives the label color and avatar side in dp.
    /// The chip clips the artwork to the theme's full shape and applies disabled opacity.
    pub fn avatar(mut self, build: impl FnOnce(Color, f32) -> El + 'a) -> Self {
        self.0.avatar = Some(Box::new(build));
        self
    }

    pub fn avatar_size(mut self, dp: f32) -> Self {
        self.0.avatar_size = dp;
        self
    }
}

impl Chip<'_> {
    fn palette(&self, scheme: &ColorScheme) -> ChipPalette {
        self.colors
            .unwrap_or_else(|| match self.kind {
                Kind::Filter => FilterChipDefaults::tonal_filter_chip_colors(scheme),
                Kind::Elevated => FilterChipDefaults::tonal_elevated_filter_chip_colors(scheme),
                Kind::Input => InputChipDefaults::tonal_input_chip_colors(scheme),
            })
            .resolve(self.enabled, self.selected)
    }

    fn view<S: 'static>(
        self,
        cx: &Cx<S>,
        state: &ChipState,
        label: Option<El>,
        on_click: impl Fn(&mut S) + 'static,
    ) -> Result<El, RippleError> {
        let theme = ThemeValues::current(cx);
        let scheme = &theme.color_scheme;
        let palette = self.palette(scheme);
        let border = self.border.unwrap_or_else(|| match self.kind {
            Kind::Elevated => None,
            Kind::Filter => {
                FilterChipDefaults::filter_chip_border(scheme, self.enabled, self.selected)
            }
            Kind::Input => {
                InputChipDefaults::input_chip_border(scheme, self.enabled, self.selected)
            }
        });
        let avatar = self.avatar.is_some();
        let leading = self.leading.is_some();
        let trailing = self.trailing.is_some();
        let padding = self.padding.unwrap_or_else(|| match self.kind {
            Kind::Input => InputChipDefaults::content_padding(avatar, leading, trailing),
            _ => FilterChipDefaults::CONTENT_PADDING,
        });
        let gaps = self.spacing.unwrap_or_else(|| {
            FilterChipDefaults::horizontal_arrangement(avatar || leading, trailing)
        });
        let scale = cx.env().scale;
        if !scale.is_finite() || scale <= 0.0 || !scale.recip().is_finite() {
            return Err(RippleError::InvalidScale);
        }
        if padding
            .into_iter()
            .chain(gaps)
            .chain([self.icon_size, self.avatar_size])
            .any(|dp| dp < 0.0 || !(dp * scale).is_finite())
        {
            return Err(RippleError::InvalidSize);
        }
        if [
            palette.container,
            palette.label,
            palette.leading_icon,
            palette.trailing_icon,
        ]
        .into_iter()
        .chain(border.map(|(_, c)| c))
        .any(|c| ![c.r, c.g, c.b, c.a].into_iter().all(f32::is_finite))
        {
            return Err(RippleError::InvalidColor);
        }
        let size = state.size(cx);
        let border = surface_border(border, size, scale).map_err(|_| RippleError::InvalidSize)?;
        let start = if let Some(build) = self.avatar {
            let side = self.avatar_size;
            let corners = theme
                .shapes
                .full
                .rune_element_corners([side; 2])
                .map_err(RippleError::Shape)?;
            let content = el()
                .size(side, side)
                .center()
                .clip_corners(corners)
                .layer_opacity(if self.enabled {
                    1.0
                } else {
                    DISABLED_CONTENT_OPACITY
                })
                .child(build(palette.label, side));
            Some((content, side))
        } else {
            self.leading
                .map(|build| (build(palette.leading_icon, self.icon_size), self.icon_size))
        };
        let end = self
            .trailing
            .map(|build| (build(palette.trailing_icon, self.icon_size), self.icon_size));
        let style = Style {
            selected: self.selected,
            enabled: self.enabled,
            shapes: self
                .shapes
                .unwrap_or_else(|| FilterChipDefaults::shapes(&theme.shapes)),
            levels: self.elevation,
            size,
            scale,
            scheme: *theme.motion_scheme,
        };
        let motion = state.prepare(cx, style, [start, end])?;
        let shape = motion.shape();
        let corners = shape
            .rune_element_corners(size)
            .map_err(RippleError::Shape)?;
        let minimum = MinimumInteractiveComponentSize::current(cx)
            .dp()
            .max(MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP);
        let name = self
            .semantic_label
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| self.label.clone());
        let mut target = el()
            .key(state.target_key())
            .w_fit()
            .h_fit()
            .shrink()
            .center()
            .min_w(minimum)
            .motion(Spring::NONE)
            .role("checkbox")
            .checked(self.selected)
            .label(name)
            .disabled(!self.enabled)
            .focusable(self.enabled)
            .keyboard_focus_only()
            .press_on_return()
            .press_on_space_release();
        if let Some(direction) = cx.provided::<LayoutDirection>() {
            target = target.dir(match *direction {
                LayoutDirection::Ltr => Direction::Ltr,
                LayoutDirection::Rtl => Direction::Rtl,
            });
        }
        let label = label.unwrap_or_else(|| {
            button_label(
                cx,
                text(self.label).wrap_anywhere(),
                theme.typography.label_large,
                palette.label,
            )
        });
        // Row reserves the rounded average twice. ChipArrangement then positions
        // the label using trailingSpacing if the leading box measures zero.
        let reserved = ((gaps[0] + gaps[1]) * 0.5 * scale).round() * 2.0;
        let before = (gaps[usize::from(motion.leading_width() == 0.0)] * scale).round();
        let gaps = [before / scale, (reserved - before).max(0.0) / scale];
        if !gaps.into_iter().all(f32::is_finite) {
            return Err(RippleError::InvalidSize);
        }
        let [start, top, end, bottom] = padding;
        let row = el()
            .shrink()
            .items_center()
            .inert()
            .a11y_hidden()
            .min_h(FilterChipDefaults::HEIGHT_DP)
            .max_w(1000.0)
            .pl(start)
            .pt(top)
            .pr(end)
            .pb(bottom)
            .clip_corners(corners)
            .child(motion.slot(true))
            .child(
                el().pl(gaps[0])
                    .pr(gaps[1])
                    .shrink()
                    .min_w(0.0)
                    .child(label.shrink()),
            )
            .child(motion.slot(false));
        let background =
            apply_tonal_elevation(cx, palette.container, AbsoluteTonalElevation::current(cx));
        let mut visual = el()
            .key(state.visual_key())
            .shrink()
            .center()
            .corners(corners)
            .fill(background)
            .child(row);
        if motion.shadow > 0.0 {
            visual = visual
                .shadow(
                    motion.shadow,
                    2.0 * motion.shadow,
                    material_copy_alpha(Color::BLACK, 0.24),
                )
                .shadow_outside();
        }
        let border = border.map(|(width, color)| {
            let edge = Some(0.0);
            el().pin(edge, edge, edge, edge)
                .corners(corners)
                .border(width, color)
                .a11y_hidden()
                .inert()
        });
        if self.enabled {
            let outline = shape
                .resolve_outline([0.0, 0.0, size[0], size[1]], button_direction(cx))
                .map_err(RippleError::Shape)?;
            // Selectable Surface resolves its own content color before the chip
            // overrides it for the label and icon slots.
            let config = RippleParameters::default().resolve_in(
                cx,
                content_color_for(cx, palette.container),
                scheme,
            );
            visual = state.bind_visual(
                cx,
                visual,
                border,
                config,
                RippleLayout {
                    size,
                    bounded_clip: Some(outline.clone()),
                    focus_ring_shape: Some(outline),
                },
            )?;
            target = state.bind_input(target, on_click);
        } else {
            state.detach();
            visual = visual.children(border);
            // Block click-through without advertising activation on a disabled checkbox.
            target = target
                .hit()
                .on_hover_handler(TxHandler::any(|tx| tx.live_only()));
        }
        if motion.needs_retarget(state.press_source().is_pressed()) {
            target = target.child(crate::motion::poll_after_build());
        }
        let target = state.commit(motion, target);
        // Keep the target's automatic minimum height for wrapped labels in a scroll column.
        Ok(target
            .child(visual)
            .child(el().size(0.0, minimum).inert().a11y_hidden()))
    }
}
