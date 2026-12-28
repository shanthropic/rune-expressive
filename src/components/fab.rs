// Copyright 2021, 2024 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Material 3 Expressive floating action buttons from AndroidX Material3
//! 1.6.0-alpha03, token version 41.1.19.
//!
//! [`MediumFloatingActionButton`] is the explicitly Expressive FAB entry at this
//! pin. [`SmallExtendedFloatingActionButton`],
//! [`MediumExtendedFloatingActionButton`] and
//! [`LargeExtendedFloatingActionButton`] provide text or text-and-icon extended
//! FABs. Material 3 FABs use a fixed shape and animated elevation;
//! [`ButtonInteractions`] supplies the shared ripple, hover, focus and
//! elevation lifecycle. Keep one interaction value per action and poll it from
//! the app hook. Retain [`ExtendedFloatingActionButtonExpansion`] for the
//! text-and-icon transition and [`FloatingActionButtonVisibility`] for
//! show/hide motion. The first build initializes both at their targets.
//!
//! Rune's box shadow approximates the Android platform shadow. A fill alone
//! does not clip children or supply a matching shadow caster; see
//! [`crate::shape`] for custom outline limits. The optional `enabled` builder
//! is an adapter extension; AndroidX FABs have no disabled parameter.

use rune::{Color, Cx, Direction, El, Spring, el, text};

use super::button::{
    ButtonElevation, ButtonFace, ButtonInteractions, ButtonShapes, ButtonSizing, button_direction,
    button_label,
};
use crate::color::{ColorScheme, material_copy_alpha};
use crate::elevation::{AbsoluteTonalElevation, Elevation, apply_tonal_elevation};
use crate::interaction::RippleError;
use crate::layout::MinimumInteractiveComponentSize;
use crate::motion::poll_after_build;
use crate::shape::{LayoutDirection, Shape, ShapeRole, Shapes};
use crate::theme::{SurfaceScope, TextStyleScope, ThemeValues};

mod menu;
mod motion;
mod toggle;
pub use menu::FloatingActionButtonMenu;
pub use menu::FloatingActionButtonMenuItem;
pub use motion::ExtendedFloatingActionButtonExpansion;
pub use motion::FloatingActionButtonVisibility;
pub use motion::FloatingActionButtonVisibilityAlignment;
pub use toggle::FloatingActionButtonAlignment;
pub use toggle::ToggleFloatingActionButton;
pub use toggle::ToggleFloatingActionButtonDefaults;

// Let Rune mirror the menu's logical alignments, including the row inside an
// animating clip. Without an explicit scope, inherit the parent's direction.
fn with_direction<S: 'static>(cx: &Cx<S>, element: El) -> El {
    match cx.provided::<LayoutDirection>().as_deref() {
        Some(LayoutDirection::Ltr) => element.dir(Direction::Ltr),
        Some(LayoutDirection::Rtl) => element.dir(Direction::Rtl),
        None => element,
    }
}

/// The four selected FAB layouts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FloatingActionButtonSize {
    /// Expressive medium FAB: 80 dp minimum square, 28 dp icon.
    #[default]
    Medium,
    /// Small extended FAB: 56 dp minimum height, 24 dp icon.
    SmallExtended,
    /// Medium extended FAB: 80 dp minimum height, 28 dp icon.
    MediumExtended,
    /// Large extended FAB: 96 dp minimum height, 36 dp icon.
    LargeExtended,
}

impl FloatingActionButtonSize {
    pub const ALL: [Self; 4] = [
        Self::Medium,
        Self::SmallExtended,
        Self::MediumExtended,
        Self::LargeExtended,
    ];

    /// Minimum visual height in logical dp.
    pub const fn height_dp(self) -> f32 {
        match self {
            Self::Medium => 80.0,
            Self::SmallExtended => 56.0,
            Self::MediumExtended => 80.0,
            Self::LargeExtended => 96.0,
        }
    }

    /// Minimum visual width in logical dp. Extended FABs start at this width.
    pub const fn minimum_width_dp(self) -> f32 {
        self.height_dp()
    }

    /// Recommended icon side length in logical dp.
    pub const fn icon_size_dp(self) -> f32 {
        match self {
            Self::Medium | Self::MediumExtended => 28.0,
            Self::SmallExtended => 24.0,
            Self::LargeExtended => 36.0,
        }
    }

    /// Leading and trailing content padding in logical dp.
    pub const fn horizontal_padding_dp(self) -> f32 {
        match self {
            Self::Medium => 0.0,
            Self::SmallExtended => crate::layout::MeasurementToken::Space200.dp(),
            Self::MediumExtended => 26.0,
            Self::LargeExtended => 28.0,
        }
    }

    /// Space between an extended FAB's icon and label in logical dp.
    pub const fn icon_label_space_dp(self) -> f32 {
        match self {
            Self::Medium => 0.0,
            Self::SmallExtended => crate::layout::MeasurementToken::Space100.dp(),
            Self::MediumExtended => crate::layout::MeasurementToken::Space150.dp(),
            Self::LargeExtended => crate::layout::MeasurementToken::Space200.dp(),
        }
    }

    /// Default semantic shape role for this FAB size.
    pub const fn shape_role(self) -> ShapeRole {
        match self {
            Self::Medium | Self::MediumExtended => ShapeRole::LargeIncreased,
            Self::SmallExtended => ShapeRole::Large,
            Self::LargeExtended => ShapeRole::ExtraLarge,
        }
    }
}

/// Enabled and disabled FAB container and content colors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FloatingActionButtonColors {
    pub container: Color,
    pub content: Color,
    pub disabled_container: Color,
    pub disabled_content: Color,
}

impl FloatingActionButtonColors {
    /// Primary container colors from `FabPrimaryContainerTokens`.
    pub fn primary_container(scheme: &ColorScheme) -> Self {
        Self {
            container: scheme.primary_container,
            content: scheme.on_primary_container,
            disabled_container: material_copy_alpha(scheme.on_surface, 0.12),
            disabled_content: material_copy_alpha(scheme.on_surface, 0.38),
        }
    }

    /// Primary colors from `FabPrimaryTokens`.
    pub fn primary(scheme: &ColorScheme) -> Self {
        Self {
            container: scheme.primary,
            content: scheme.on_primary,
            disabled_container: material_copy_alpha(scheme.on_surface, 0.12),
            disabled_content: material_copy_alpha(scheme.on_surface, 0.38),
        }
    }

    /// Secondary container colors from `FabSecondaryContainerTokens`.
    pub fn secondary_container(scheme: &ColorScheme) -> Self {
        Self {
            container: scheme.secondary_container,
            content: scheme.on_secondary_container,
            disabled_container: material_copy_alpha(scheme.on_surface, 0.12),
            disabled_content: material_copy_alpha(scheme.on_surface, 0.38),
        }
    }

    /// Resolves colors for the enabled state.
    pub const fn resolve(self, enabled: bool) -> (Color, Color) {
        if enabled {
            (self.container, self.content)
        } else {
            (self.disabled_container, self.disabled_content)
        }
    }
}

/// FAB shadow elevation targets from the component tokens, in logical dp.
///
/// Tonal elevation stays at the resting value, matching
/// `FloatingActionButtonElevation.tonalElevation()`. Use
/// [`crate::elevation::AnimatedElevation`] or [`ButtonInteractions`] for the
/// animated shadow value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FloatingActionButtonElevation {
    pub resting: f32,
    pub pressed: f32,
    pub focused: f32,
    pub hovered: f32,
    /// Adapter extension for the optional disabled state.
    pub disabled: f32,
}

impl Default for FloatingActionButtonElevation {
    fn default() -> Self {
        FloatingActionButtonDefaults::elevation()
    }
}

impl FloatingActionButtonElevation {
    /// Creates a custom elevation set. The disabled target is zero.
    pub const fn new(
        default_elevation: f32,
        pressed_elevation: f32,
        focused_elevation: f32,
        hovered_elevation: f32,
    ) -> Self {
        Self {
            resting: default_elevation,
            pressed: pressed_elevation,
            focused: focused_elevation,
            hovered: hovered_elevation,
            disabled: 0.0,
        }
    }

    /// Resolves the latest eligible interaction as in `FloatingActionButtonElevation`.
    pub const fn target(self, enabled: bool, pressed: bool, focused: bool, hovered: bool) -> f32 {
        if !enabled {
            self.disabled
        } else if pressed {
            self.pressed
        } else if focused {
            self.focused
        } else if hovered {
            self.hovered
        } else {
            self.resting
        }
    }

    fn button_elevation(self) -> ButtonElevation {
        ButtonElevation {
            resting: self.resting,
            pressed: self.pressed,
            focused: self.focused,
            hovered: self.hovered,
            disabled: self.disabled,
        }
    }
}

/// Shared Material FAB defaults at the pinned revision.
pub struct FloatingActionButtonDefaults;

impl FloatingActionButtonDefaults {
    /// Scale at the hidden endpoint of [`FloatingActionButtonVisibility`].
    pub const SHOW_HIDE_TARGET_SCALE: f32 = 0.2;

    pub const fn minimum_interactive_size_dp() -> f32 {
        crate::layout::MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP
    }

    /// Minimum visual `[width, height]` in logical dp.
    pub const fn container_size_dp(size: FloatingActionButtonSize) -> [f32; 2] {
        [size.minimum_width_dp(), size.height_dp()]
    }

    /// Icon side length in logical dp.
    pub const fn icon_size_dp(size: FloatingActionButtonSize) -> f32 {
        size.icon_size_dp()
    }

    /// Resolves the FAB's default shape from the active theme shape scale.
    pub fn shape(size: FloatingActionButtonSize, shapes: &Shapes) -> Shape {
        shapes.get(size.shape_role())
    }

    /// Primary container colors, the default FAB container.
    pub fn colors(scheme: &ColorScheme) -> FloatingActionButtonColors {
        FloatingActionButtonColors::primary_container(scheme)
    }

    /// Default shadow elevation from `FabPrimaryContainerTokens`.
    pub const fn elevation() -> FloatingActionButtonElevation {
        FloatingActionButtonElevation {
            resting: Elevation::Level3.dp(),
            pressed: Elevation::Level3.dp(),
            focused: Elevation::Level3.dp(),
            hovered: Elevation::Level4.dp(),
            disabled: Elevation::Level0.dp(),
        }
    }

    /// Lowered elevation from `FloatingActionButtonDefaults.loweredElevation`.
    pub const fn lowered_elevation() -> FloatingActionButtonElevation {
        FloatingActionButtonElevation {
            resting: Elevation::Level1.dp(),
            pressed: Elevation::Level1.dp(),
            focused: Elevation::Level1.dp(),
            hovered: Elevation::Level2.dp(),
            disabled: Elevation::Level0.dp(),
        }
    }
}

/// Shared state and rendering for the selected FAB families.
#[derive(Clone)]
pub(super) struct FabStyle {
    pub size: FloatingActionButtonSize,
    pub enabled: bool,
    pub colors: Option<FloatingActionButtonColors>,
    pub elevation: Option<FloatingActionButtonElevation>,
    pub shape: Option<Shape>,
    pub minimum_interactive_size: bool,
    visibility: Option<(FloatingActionButtonVisibility, bool)>,
    expansion: Option<ExtendedFloatingActionButtonExpansion>,
    available_width_dp: Option<f32>,
}

impl FabStyle {
    const fn new(size: FloatingActionButtonSize) -> Self {
        Self {
            size,
            enabled: true,
            colors: None,
            elevation: None,
            shape: None,
            minimum_interactive_size: true,
            visibility: None,
            expansion: None,
            available_width_dp: None,
        }
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn colors(mut self, colors: FloatingActionButtonColors) -> Self {
        self.colors = Some(colors);
        self
    }

    pub fn elevation(mut self, elevation: FloatingActionButtonElevation) -> Self {
        self.elevation = Some(elevation);
        self
    }

    pub fn shape(mut self, shape: Shape) -> Self {
        self.shape = Some(shape);
        self
    }

    /// Respects the scoped layout reservation while keeping the semantic target
    /// at least 48 dp. Rune does not expand hit testing independently of layout.
    pub fn minimum_interactive_size(mut self, enabled: bool) -> Self {
        self.minimum_interactive_size = enabled;
        self
    }

    fn text_style(&self, theme: &ThemeValues) -> crate::TypographyStyle {
        match self.size {
            FloatingActionButtonSize::Medium => theme.typography.label_large,
            FloatingActionButtonSize::SmallExtended => theme.typography.title_medium,
            FloatingActionButtonSize::MediumExtended => theme.typography.title_large,
            FloatingActionButtonSize::LargeExtended => theme.typography.headline_small,
        }
    }

    fn build_content<S: 'static>(
        &self,
        cx: &mut Cx<S>,
        text_scope: &TextStyleScope,
        surface_scope: &SurfaceScope,
        build: impl FnOnce(&mut Cx<S>) -> El,
    ) -> El {
        let theme = ThemeValues::current(cx);
        let (container, foreground) = self
            .colors
            .unwrap_or_else(|| FloatingActionButtonDefaults::colors(&theme.color_scheme))
            .resolve(self.enabled);
        let elevation = self.elevation.unwrap_or_default().resting;
        let text_style = self.text_style(&theme);
        surface_scope.provide(cx, container, Some(foreground), elevation, |cx, _| {
            text_scope.provide(cx, text_style.as_override(), build)
        })
    }

    pub(super) fn render<S: 'static>(
        self,
        cx: &Cx<S>,
        interactions: Option<&ButtonInteractions>,
        label: &str,
        visual: El,
        content: El,
        on_press: impl Fn(&mut S) + 'static,
    ) -> Result<El, RippleError> {
        let visibility = self
            .visibility
            .as_ref()
            .map(|(state, visible)| (state, state.sync(cx, *visible)));
        // Mount one wake for both transitions on the returned root. Expansion
        // can start or reverse even when visibility discards the row.
        let pending = self.motion_pending();
        let wake = |root: El| {
            if pending {
                root.child(poll_after_build())
            } else {
                root
            }
        };
        let interactive = visibility
            .as_ref()
            .is_none_or(|(_, frame)| frame.interactive());
        let interactions = if interactive {
            interactions
        } else {
            // An exiting layer is decorative. Detach first so a pending touch,
            // held Space or pointer release cannot reappear on reversal.
            if let Some(interactions) = interactions {
                interactions.clear();
            }
            None
        };
        if let Some((_, frame)) = &visibility
            && let Some(hidden) = frame.hidden()
        {
            return Ok(wake(hidden));
        }
        let theme = ThemeValues::current(cx);
        let scheme = &theme.color_scheme;
        let colors = self
            .colors
            .unwrap_or_else(|| FloatingActionButtonDefaults::colors(scheme))
            .resolve(self.enabled);
        let elevation = self
            .elevation
            .unwrap_or_else(FloatingActionButtonDefaults::elevation);
        let shape = self
            .shape
            .unwrap_or_else(|| FloatingActionButtonDefaults::shape(self.size, &theme.shapes));
        let minimum = if self.minimum_interactive_size {
            MinimumInteractiveComponentSize::current(cx).dp()
        } else {
            0.0
        }
        .max(FloatingActionButtonDefaults::minimum_interactive_size_dp());
        let [width, height] = FloatingActionButtonDefaults::container_size_dp(self.size);
        let min_width = if self.expansion.is_some() {
            minimum
        } else {
            minimum.max(width)
        };
        let bounds = || {
            el().w_fit()
                .h_fit()
                .shrink()
                .min_w(min_width)
                .min_h(minimum.max(height))
        };
        let mut target = bounds().label(label);
        if self.enabled && interactive {
            target = target.on_press(on_press);
        }
        // FloatingActionButtonElevation.tonalElevation() stays at the default
        // level even while the shadow animates. Pre-apply the local contribution
        // because ButtonFace only understands inherited tonal elevation.
        let container = apply_tonal_elevation(
            cx,
            colors.0,
            AbsoluteTonalElevation::current(cx) + elevation.resting,
        );
        let face = ButtonFace {
            enabled: self.enabled,
            colors: (container, colors.1),
            shapes: ButtonShapes {
                shape: shape.clone(),
                pressed_shape: shape,
            },
            elevation: elevation.button_elevation(),
            border: None,
            size: [width, height],
            direction: button_direction(cx),
            optical: None,
            checked: None,
            sizing: ButtonSizing::Intrinsic,
        };
        let content = content.a11y_hidden();
        let button = if let Some((modifier, frame)) = visibility {
            // Rune scales hit testing with a scaled element. Keep the input
            // owner outside the inert, composited layer, including the shadow.
            // The pivot includes the same minimum reservation as the input owner.
            let mut layer = face.view(cx, interactions, bounds().inert(), visual, content)?;
            target = target
                .role("button")
                .disabled(!self.enabled)
                .focusable(self.enabled && interactive)
                .keyboard_focus_only()
                .press_on_return()
                .press_on_space_release()
                .center()
                .motion(Spring::NONE);
            if !self.enabled {
                target = target.hit();
            } else if let Some(state) = interactions {
                target = state.attach::<S>(target, true);
            } else if interactive {
                target = modifier.hover(target);
                layer = modifier.hover(layer);
            }
            frame.apply(cx, modifier, target, layer)
        } else {
            face.view(cx, interactions, target, visual, content)?
        };
        Ok(wake(with_direction(cx, button)))
    }
}

/// The Expressive medium floating action button.
///
/// It reserves an 80 dp square and centers a 28 dp icon in a
/// `CornerLargeIncreased` container. Use a verb label as its accessible name.
#[derive(Clone)]
pub struct MediumFloatingActionButton {
    style: FabStyle,
    label: String,
}

impl MediumFloatingActionButton {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            style: FabStyle::new(FloatingActionButtonSize::Medium),
            label: label.into(),
        }
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.style = self.style.enabled(enabled);
        self
    }

    pub fn colors(mut self, colors: FloatingActionButtonColors) -> Self {
        self.style = self.style.colors(colors);
        self
    }

    pub fn elevation(mut self, elevation: FloatingActionButtonElevation) -> Self {
        self.style = self.style.elevation(elevation);
        self
    }

    pub fn shape(mut self, shape: Shape) -> Self {
        self.style = self.style.shape(shape);
        self
    }

    pub fn minimum_interactive_size(mut self, enabled: bool) -> Self {
        self.style = self.style.minimum_interactive_size(enabled);
        self
    }

    /// Scale and fade the entire FAB. Retain `state` per action, poll it
    /// alongside any [`ButtonInteractions`], and keep building while hidden.
    pub fn animate_visibility(
        mut self,
        state: &FloatingActionButtonVisibility,
        visible: bool,
    ) -> Self {
        self.style.visibility = Some((state.clone(), visible));
        self
    }

    /// Builds the FAB with Rune hover and keyboard focus feedback. Use
    /// [`Self::view_with_interactions`] for a press ripple and elevation motion.
    pub fn view<S: 'static>(
        self,
        cx: &Cx<S>,
        icon: impl FnOnce(Color, f32) -> El,
        on_press: impl Fn(&mut S) + 'static,
    ) -> El {
        self.view_inner(cx, None, icon, on_press)
            .expect("a resting FAB has no fallible interaction setup")
    }

    /// Retain one [`ButtonInteractions`] per action and poll it from the app hook.
    pub fn view_with_interactions<S: 'static>(
        self,
        cx: &Cx<S>,
        interactions: &ButtonInteractions,
        icon: impl FnOnce(Color, f32) -> El,
        on_press: impl Fn(&mut S) + 'static,
    ) -> Result<El, RippleError> {
        self.view_inner(cx, Some(interactions), icon, on_press)
    }

    /// Builds the entire content inside retained foreground, text-style and tonal-elevation scopes.
    /// Retain both scopes per FAB. The default text style is `LabelLarge`.
    /// Raw Rune text and icons still require explicit styling adapters.
    pub fn view_with_content_builder<S: 'static>(
        self,
        cx: &mut Cx<S>,
        text_scope: &TextStyleScope,
        surface_scope: &SurfaceScope,
        build_content: impl FnOnce(&mut Cx<S>) -> El,
        on_press: impl Fn(&mut S) + 'static,
    ) -> El {
        let content = self
            .style
            .build_content(cx, text_scope, surface_scope, build_content);
        self.render_content(cx, None, content, on_press)
            .expect("a resting FAB has no fallible interaction setup")
    }

    /// Retained interaction counterpart to [`Self::view_with_content_builder`].
    pub fn view_with_interactions_and_content_builder<S: 'static>(
        self,
        cx: &mut Cx<S>,
        text_scope: &TextStyleScope,
        surface_scope: &SurfaceScope,
        interactions: &ButtonInteractions,
        build_content: impl FnOnce(&mut Cx<S>) -> El,
        on_press: impl Fn(&mut S) + 'static,
    ) -> Result<El, RippleError> {
        let content = self
            .style
            .build_content(cx, text_scope, surface_scope, build_content);
        self.render_content(cx, Some(interactions), content, on_press)
    }

    fn view_inner<S: 'static>(
        self,
        cx: &Cx<S>,
        interactions: Option<&ButtonInteractions>,
        icon: impl FnOnce(Color, f32) -> El,
        on_press: impl Fn(&mut S) + 'static,
    ) -> Result<El, RippleError> {
        let theme = ThemeValues::current(cx);
        let colors = self
            .style
            .colors
            .unwrap_or_else(|| FloatingActionButtonDefaults::colors(&theme.color_scheme))
            .resolve(self.style.enabled);
        let content = icon(
            colors.1,
            FloatingActionButtonDefaults::icon_size_dp(FloatingActionButtonSize::Medium),
        );
        self.render_content(cx, interactions, content, on_press)
    }

    fn render_content<S: 'static>(
        self,
        cx: &Cx<S>,
        interactions: Option<&ButtonInteractions>,
        content: El,
        on_press: impl Fn(&mut S) + 'static,
    ) -> Result<El, RippleError> {
        let [width, height] =
            FloatingActionButtonDefaults::container_size_dp(FloatingActionButtonSize::Medium);
        let visual = el().min_w(width).min_h(height).center();
        self.style.render(
            cx,
            interactions,
            &self.label,
            visual,
            content.shrink(),
            on_press,
        )
    }
}

#[derive(Clone)]
struct ExtendedFabContent {
    label: String,
    content: Option<El>,
    expanded: bool,
}

/// Shared extended FAB state. The three public extended FAB types forward here.
#[derive(Clone)]
pub(super) struct ExtendedFab {
    style: FabStyle,
    content: ExtendedFabContent,
}

impl ExtendedFab {
    pub(super) fn new(size: FloatingActionButtonSize, label: impl Into<String>) -> Self {
        Self {
            style: FabStyle::new(size),
            content: ExtendedFabContent {
                label: label.into(),
                content: None,
                expanded: true,
            },
        }
    }

    pub(super) fn enabled(mut self, enabled: bool) -> Self {
        self.style = self.style.enabled(enabled);
        self
    }

    pub(super) fn colors(mut self, colors: FloatingActionButtonColors) -> Self {
        self.style = self.style.colors(colors);
        self
    }

    pub(super) fn elevation(mut self, elevation: FloatingActionButtonElevation) -> Self {
        self.style = self.style.elevation(elevation);
        self
    }

    pub(super) fn shape(mut self, shape: Shape) -> Self {
        self.style = self.style.shape(shape);
        self
    }

    pub(super) fn minimum_interactive_size(mut self, enabled: bool) -> Self {
        self.style = self.style.minimum_interactive_size(enabled);
        self
    }

    /// Replaces visible row content while keeping `label` as the accessible name.
    pub(super) fn content(mut self, content: El) -> Self {
        self.content.content = Some(content);
        self
    }

    /// Controls the text-and-icon overload's expansion. Defaults to `true`.
    pub(super) fn expanded(mut self, expanded: bool) -> Self {
        self.content.expanded = expanded;
        self.style.expansion = None;
        self
    }

    fn resolved_colors<S: 'static>(&self, cx: &Cx<S>) -> (Color, Color) {
        let theme = ThemeValues::current(cx);
        self.style
            .colors
            .unwrap_or_else(|| FloatingActionButtonDefaults::colors(&theme.color_scheme))
            .resolve(self.style.enabled)
    }

    pub(super) fn view_inner<S: 'static, F: FnOnce(Color, f32) -> El>(
        mut self,
        cx: &Cx<S>,
        interactions: Option<&ButtonInteractions>,
        icon: Option<F>,
        on_press: impl Fn(&mut S) + 'static,
    ) -> Result<El, RippleError> {
        if (self.content.content.is_some() || icon.is_none())
            && let Some(state) = self.style.expansion.take()
        {
            state.clear();
        }
        let theme = ThemeValues::current(cx);
        let (_, foreground) = self.resolved_colors(cx);
        let [width, height] = FloatingActionButtonDefaults::container_size_dp(self.style.size);
        let padding = self.style.size.horizontal_padding_dp();
        let text_style = self.style.text_style(&theme);
        let label = self.content.label.clone();
        let visual;
        let content;

        if let Some(child) = self.content.content {
            content = el()
                .center()
                .shrink()
                .min_w(width)
                .min_h(height)
                .pl(padding)
                .pr(padding)
                .child(child.shrink());
            visual = el().min_w(width).min_h(height);
        } else if let Some(icon) = icon {
            let size = self.style.size.icon_size_dp();
            let icon = icon(foreground, size);
            let text = button_label(
                cx,
                text(label.clone()).wrap_anywhere().shrink(),
                text_style,
                foreground,
            );
            let row = el()
                .items_center()
                .justify_start()
                .min_h(height)
                .pl(padding)
                .pr(padding);
            let label_row = el()
                .shrink()
                .pl(self.style.size.icon_label_space_dp())
                .child(text);
            if let Some(state) = &self.style.expansion {
                content = state.row(
                    cx,
                    &self.style,
                    self.content.expanded,
                    row.child(state.icon(icon)),
                    &label,
                    label_row,
                );
            } else if self.content.expanded {
                content = row.shrink().child(icon).child(label_row);
            } else {
                content = row.shrink().min_w(width).child(icon);
            }
            // FastSpatial can briefly undershoot the collapsed width. The
            // outer input target still reserves the minimum interactive size.
            visual = el()
                .min_w(if self.style.expansion.is_some() {
                    0.0
                } else {
                    width
                })
                .min_h(height);
        } else {
            let child = button_label(
                cx,
                text(label.clone()).wrap_anywhere().shrink(),
                text_style,
                foreground,
            );
            content = el()
                .center()
                .shrink()
                .min_w(width)
                .min_h(height)
                .pl(padding)
                .pr(padding)
                .child(child);
            visual = el().min_w(width).min_h(height);
        }

        self.style
            .render(cx, interactions, &label, visual, content, on_press)
    }
}

macro_rules! extended_fab {
    ($(#[$meta:meta])* $name:ident, $size:ident) => {
        $(#[$meta])*
        #[derive(Clone)]
        pub struct $name {
            inner: ExtendedFab,
        }

        impl $name {
            /// Creates an extended FAB with a text label.
            pub fn new(label: impl Into<String>) -> Self {
                Self {
                    inner: ExtendedFab::new(FloatingActionButtonSize::$size, label),
                }
            }

            pub fn enabled(mut self, enabled: bool) -> Self {
                self.inner = self.inner.enabled(enabled);
                self
            }

            pub fn colors(mut self, colors: FloatingActionButtonColors) -> Self {
                self.inner = self.inner.colors(colors);
                self
            }

            pub fn elevation(mut self, elevation: FloatingActionButtonElevation) -> Self {
                self.inner = self.inner.elevation(elevation);
                self
            }

            pub fn shape(mut self, shape: Shape) -> Self {
                self.inner = self.inner.shape(shape);
                self
            }

            pub fn minimum_interactive_size(mut self, enabled: bool) -> Self {
                self.inner = self.inner.minimum_interactive_size(enabled);
                self
            }

            /// Replaces the entire visible row, including any icon, while keeping the label
            /// as its accessible name. The icon closure is not called when content is set.
            /// Raw content is caller-styled; use [`Self::view_with_content_builder`] for
            /// scoped foreground, typography and accumulated tonal elevation.
            pub fn content(mut self, content: El) -> Self {
                self.inner = self.inner.content(content);
                self
            }

            /// Set expansion immediately (default `true`). Use [`Self::animate_expansion`]
            /// instead for a retained width and label opacity transition.
            pub fn expanded(mut self, expanded: bool) -> Self {
                self.inner = self.inner.expanded(expanded);
                self
            }

            /// Animate the icon overload's width and label opacity. The label
            /// remains the accessible name when collapsed. Custom content and
            /// text-only overloads ignore expansion. Poll `state` from the app hook.
            pub fn animate_expansion(mut self, state: &ExtendedFloatingActionButtonExpansion, expanded: bool) -> Self {
                self.inner.style.expansion = Some(state.clone());
                self.inner.content.expanded = expanded;
                self
            }

            /// Maximum width in dp available to the animated icon-and-label row,
            /// including padding. Pass the parent allocation on each build when
            /// the label needs to wrap. Rune does not expose incoming constraints
            /// during view construction, so the default is the intrinsic width.
            /// The outer hit target still reserves at least 48 dp. Negative or non-finite
            /// values are ignored.
            pub fn available_width_dp(mut self, width: f32) -> Self {
                if width.is_finite() && width >= 0.0 {
                    self.inner.style.available_width_dp = Some(width);
                }
                self
            }

            /// Show or hide the entire action, independently of expansion. Keep
            /// building the FAB and polling `state` through the exit transition.
            pub fn animate_visibility(mut self, state: &FloatingActionButtonVisibility, visible: bool) -> Self {
                self.inner.style.visibility = Some((state.clone(), visible));
                self
            }

            /// Builds the text-only overload with Rune hover and keyboard focus feedback.
            pub fn view<S: 'static>(
                self,
                cx: &Cx<S>,
                on_press: impl Fn(&mut S) + 'static,
            ) -> El {
                self.inner
                    .view_inner(cx, None, None::<fn(Color, f32) -> El>, on_press)
                    .expect("a resting FAB has no fallible interaction setup")
            }

            /// Retained interaction counterpart to [`Self::view`].
            pub fn view_with_interactions<S: 'static>(
                self,
                cx: &Cx<S>,
                interactions: &ButtonInteractions,
                on_press: impl Fn(&mut S) + 'static,
            ) -> Result<El, RippleError> {
                self.inner
                    .view_inner(cx, Some(interactions), None::<fn(Color, f32) -> El>, on_press)
            }

            /// Builds the entire visible row inside retained foreground, typography and
            /// accumulated tonal-elevation scopes. Retain both scopes per FAB.
            /// Replaces any raw `content`; `expanded` does not alter this custom row.
            /// Raw Rune text and icons still require explicit styling adapters.
            pub fn view_with_content_builder<S: 'static>(
                self,
                cx: &mut Cx<S>,
                text_scope: &TextStyleScope,
                surface_scope: &SurfaceScope,
                build_content: impl FnOnce(&mut Cx<S>) -> El,
                on_press: impl Fn(&mut S) + 'static,
            ) -> El {
                let content = self.inner.style.build_content(
                    cx,
                    text_scope,
                    surface_scope,
                    build_content,
                );
                self.content(content).view(cx, on_press)
            }

            /// Retained interaction counterpart to [`Self::view_with_content_builder`].
            pub fn view_with_interactions_and_content_builder<S: 'static>(
                self,
                cx: &mut Cx<S>,
                text_scope: &TextStyleScope,
                surface_scope: &SurfaceScope,
                interactions: &ButtonInteractions,
                build_content: impl FnOnce(&mut Cx<S>) -> El,
                on_press: impl Fn(&mut S) + 'static,
            ) -> Result<El, RippleError> {
                let content = self.inner.style.build_content(
                    cx,
                    text_scope,
                    surface_scope,
                    build_content,
                );
                self.content(content)
                    .view_with_interactions(cx, interactions, on_press)
            }

            /// Builds the text-and-icon overload. `expanded` defaults to `true`.
            /// If [`Self::content`] is set, it replaces the row and `icon` is not called.
            pub fn view_with_icon<S: 'static>(
                self,
                cx: &Cx<S>,
                icon: impl FnOnce(Color, f32) -> El,
                on_press: impl Fn(&mut S) + 'static,
            ) -> El {
                self.inner
                    .view_inner(cx, None, Some(icon), on_press)
                    .expect("a resting FAB has no fallible interaction setup")
            }

            /// Retained interaction counterpart to [`Self::view_with_icon`].
            pub fn view_with_interactions_and_icon<S: 'static>(
                self,
                cx: &Cx<S>,
                interactions: &ButtonInteractions,
                icon: impl FnOnce(Color, f32) -> El,
                on_press: impl Fn(&mut S) + 'static,
            ) -> Result<El, RippleError> {
                self.inner
                    .view_inner(cx, Some(interactions), Some(icon), on_press)
            }
        }
    };
}

extended_fab! {
    /// The small extended floating action button: 56 dp high with a 24 dp icon
    /// and `TitleMedium` label.
    SmallExtendedFloatingActionButton,
    SmallExtended
}

extended_fab! {
    /// The medium extended floating action button: 80 dp high with a 28 dp icon
    /// and `TitleLarge` label.
    MediumExtendedFloatingActionButton,
    MediumExtended
}

extended_fab! {
    /// The large extended floating action button: 96 dp high with a 36 dp icon
    /// and `HeadlineSmall` label.
    LargeExtendedFloatingActionButton,
    LargeExtended
}
