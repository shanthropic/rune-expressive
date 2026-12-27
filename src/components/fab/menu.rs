// Copyright 2024 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Floating action button menu and item from AndroidX Material3 1.6.0-alpha03
//! `FloatingActionButtonMenu.kt`, token version 41.1.19.
//!
//! [`FloatingActionButtonMenu`] retains one interaction and width/alpha
//! animation per action. Call [`FloatingActionButtonMenu::poll`] from the app
//! poll hook and [`FloatingActionButtonMenu::clear`] when removing the menu.
//! Items compose on the first expansion, then stay retained for collapse. The
//! stagger uses the active `SlowEffects` spring with a visibility threshold of
//! one item; item widths use `FastSpatial` and alpha uses `FastEffects`.
//!
//! Rune has no Compose intrinsic-measure or ruler layout pass. Built-in text
//! and icon items measure their label with Rune's text engine. Custom content
//! needs [`FloatingActionButtonMenuItem::content_width_dp`] for width motion;
//! without it the item uses the 56 dp minimum width while the face is clipped.
//! A height-constrained menu does not scroll its item column automatically;
//! wrap the menu in a bounded [`crate::ScrollViewport`] when needed. Keyboard
//! traversal follows Rune's document order: actions, then trigger. Down from
//! an expanded trigger enters the actions; Tab continues past the trigger.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use rune::text::RichLayoutOptions;
use rune::{Color, Cx, El, Icon, Key, LineHeightMode, Spring, Tx, col, el, icon, text};

use super::super::button::{ButtonInteractions, button_direction, button_label};
use super::FloatingActionButtonAlignment;
use crate::TypographyStyle;
use crate::color::{ColorScheme, content_color_for, material_copy_alpha};
use crate::elevation::{AbsoluteTonalElevation, Elevation, apply_tonal_elevation};
use crate::interaction::{Indication, RippleError, RippleLayout};
use crate::layout::MeasurementToken;
use crate::motion::{MotionRole, MotionScheme, MotionSpec, ScalarMotion};
use crate::shape::CornerBasedShape;
use crate::theme::{TextStyleScope, ThemeValues};

const ITEM_MIN_WIDTH_DP: f32 = 56.0;
const ITEM_MIN_HEIGHT_DP: f32 = 56.0;
const ITEM_PADDING_HORIZONTAL_DP: f32 = 24.0;
const ITEM_ICON_SIZE_DP: f32 = 24.0;
const ITEM_SPACING_VERTICAL_DP: f32 = 4.0;
const MENU_PADDING_HORIZONTAL_DP: f32 = 16.0;
const MENU_BUTTON_PADDING_BOTTOM_DP: f32 = 16.0;
/// `FabMenuBaselineTokens.CloseButtonBetweenSpace`, used as the gap between
/// the item list and the trigger button.
const MENU_BUTTON_GAP_DP: f32 = MeasurementToken::Space100.dp();

/// One action inside [`FloatingActionButtonMenu`].
///
/// The default container is `primaryContainer`, the content color resolves from
/// the scheme or inherited content color, and the label uses `TitleMedium`.
#[derive(Clone)]
pub struct FloatingActionButtonMenuItem {
    label: String,
    icon: Option<&'static Icon>,
    content: Option<El>,
    content_width_dp: Option<f32>,
    container_color: Option<Color>,
    content_color: Option<Color>,
    enabled: bool,
}

impl FloatingActionButtonMenuItem {
    /// Creates an item whose visible text and accessible name are `label`.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            content: None,
            content_width_dp: None,
            container_color: None,
            content_color: None,
            enabled: true,
        }
    }

    /// Adds a 24 dp leading monochrome icon tinted with the item's content color.
    pub fn icon(mut self, glyph: &'static Icon) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// Replaces the icon-and-label row with caller-styled content. Keep `label`
    /// as the item's accessible name and set [`Self::content_width_dp`] when the
    /// menu animates this item.
    pub fn content(mut self, content: El) -> Self {
        self.content = Some(content);
        self
    }

    /// Intrinsic width of custom [`Self::content`] in logical dp, including
    /// internal padding. Built-in text and icon rows measure automatically.
    pub fn content_width_dp(mut self, width_dp: f32) -> Self {
        if width_dp.is_finite() && width_dp > 0.0 {
            self.content_width_dp = Some(width_dp);
        }
        self
    }

    /// Overrides the `primaryContainer` item background.
    pub fn container_color(mut self, color: Color) -> Self {
        self.container_color = Some(color);
        self
    }

    /// Overrides the resolved content color.
    pub fn content_color(mut self, color: Color) -> Self {
        self.content_color = Some(color);
        self
    }

    /// Disables activation and dims the item. Adapter extension; AndroidX
    /// menu items have no disabled parameter.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    fn resolved_colors<S: 'static>(&self, cx: &Cx<S>, scheme: &ColorScheme) -> (Color, Color) {
        let container = self.container_color.unwrap_or(scheme.primary_container);
        if !self.enabled {
            return (
                material_copy_alpha(scheme.on_surface, 0.12),
                material_copy_alpha(scheme.on_surface, 0.38),
            );
        }
        let content = self
            .content_color
            .unwrap_or_else(|| content_color_for(cx, container));
        (container, content)
    }

    fn label_style(theme: &ThemeValues) -> TypographyStyle {
        theme.typography.title_medium
    }

    fn measured_text_width<S: 'static>(&self, cx: &Cx<S>, style: TypographyStyle) -> Option<f32> {
        if self.label.is_empty() {
            return Some(0.0);
        }
        let font = TextStyleScope::current(cx)
            .merge(style.as_override())
            .resolve_scaled_font(style.font, cx.system_text_scale(), cx.env().scale)
            .ok()?;
        let options = RichLayoutOptions::new()
            .line_height_mode(LineHeightMode::Absolute)
            .wrap_anywhere();
        let (width, _) = rune::text::measure_with(&self.label, &[], font, None, options);
        let scale = cx.env().scale;
        width.is_finite().then_some((width * scale).ceil() / scale)
    }

    /// Intrinsic width used for the item's width motion, including padding.
    fn natural_width<S: 'static>(&self, cx: &Cx<S>, theme: &ThemeValues) -> f32 {
        if let Some(width) = self.content_width_dp {
            return width.max(ITEM_MIN_WIDTH_DP);
        }
        if self.content.is_some() {
            return ITEM_MIN_WIDTH_DP;
        }
        let text_width = self
            .measured_text_width(cx, Self::label_style(theme))
            .unwrap_or(0.0);
        let icon_part = if self.icon.is_some() {
            ITEM_ICON_SIZE_DP
                + if self.label.is_empty() {
                    0.0
                } else {
                    MeasurementToken::Space100.dp()
                }
        } else {
            0.0
        };
        (ITEM_PADDING_HORIZONTAL_DP * 2.0 + icon_part + text_width).max(ITEM_MIN_WIDTH_DP)
    }

    /// Builds the item as a standalone compact action with Rune hover and
    /// keyboard focus feedback. The menu uses its retained interaction path.
    pub fn view<S: 'static>(
        self,
        cx: &Cx<S>,
        on_press: impl Fn(&mut S) + 'static,
    ) -> Result<El, RippleError> {
        let item = self.build(cx, None, FloatingActionButtonAlignment::End, on_press)?;
        Ok(super::with_direction(cx, item))
    }

    fn build<S: 'static>(
        self,
        cx: &Cx<S>,
        member: Option<&MenuMember>,
        alignment: FloatingActionButtonAlignment,
        on_press: impl Fn(&mut S) + 'static,
    ) -> Result<El, RippleError> {
        let theme = ThemeValues::current(cx);
        let (container, content_color) = self.resolved_colors(cx, &theme.color_scheme);
        let scale = cx.env().scale;
        if !scale.is_finite() || scale <= 0.0 {
            return Err(RippleError::InvalidScale);
        }
        let full_width = self.natural_width(cx, &theme);
        let progress = member.map_or(1.0, |m| m.width_presented.max(0.0));
        let alpha = member.map_or(1.0, |m| m.alpha_presented.clamp(0.0, 1.0));
        // Only the lower bound is clamped. FastSpatial can expand the surface
        // past the row's measured width while the row stays aligned to its edge.
        let width = (full_width * scale * progress).round() / scale;
        if !width.is_finite() {
            return Err(RippleError::InvalidSize);
        }

        // Keep the full row in flow during the reveal, including at zero
        // width. Its measured height drives the clip, hit target and column.
        let mut line = el()
            .w(full_width)
            .min_h(ITEM_MIN_HEIGHT_DP)
            .center()
            .inert();
        if width > 0.0 {
            // Allow wrapping under an outer width constraint without treating
            // the reveal itself as a request to wrap the label more tightly.
            line = line.max_w_frac((full_width / width).max(1.0));
        }
        if let Some(content) = self.content {
            line = line.child(content);
        } else {
            line = line
                .gap(MeasurementToken::Space100.dp())
                .px(ITEM_PADDING_HORIZONTAL_DP);
            if let Some(glyph) = self.icon {
                line = line.child(icon(glyph, ITEM_ICON_SIZE_DP).color(content_color));
            }
            if !self.label.is_empty() {
                line = line.child(button_label(
                    cx,
                    text(self.label.clone()).wrap_anywhere().shrink(),
                    Self::label_style(&theme),
                    content_color,
                ));
            }
        }
        let mut target = col()
            .w(width)
            .min_w(0.0)
            .max_w_full()
            .items_stretch()
            .motion(Spring::NONE);
        if width <= 0.0 || alpha <= 0.0 {
            if let Some(member) = member {
                member.interactions.clear();
            }
            return Ok(target.inert().a11y_hidden().opacity(0.0).child(line));
        }

        let background = apply_tonal_elevation(
            cx,
            container,
            AbsoluteTonalElevation::current(cx) + Elevation::Level0.dp(),
        );
        // Rune clamps uniform radii to half the final short edge, including
        // when a scaled label or custom row makes the face taller than 56 dp.
        let corners = [width * 0.5; 4];
        let mut visible = match alignment {
            FloatingActionButtonAlignment::Start => el().justify_start(),
            FloatingActionButtonAlignment::Center => el().justify_center(),
            FloatingActionButtonAlignment::End => el().justify_end(),
        }
        .min_w(0.0)
        .motion(Spring::NONE)
        .corners(corners)
        .clip_corners(corners)
        .fill(background)
        .child(line);
        if alpha < 1.0 {
            visible = visible.opacity(alpha);
        }
        target = target
            .role("button")
            .label(self.label)
            .disabled(!self.enabled)
            .focusable(self.enabled)
            .keyboard_focus_only()
            .press_on_return()
            .press_on_space_release();
        if self.enabled {
            target = target.on_press(on_press);
            let configuration = match Indication::current(cx).unwrap_or_default() {
                Indication::None => None,
                Indication::Ripple(params) => {
                    params.resolve_in(cx, content_color, &theme.color_scheme)
                }
            };
            if let Some(member) = member {
                member
                    .interactions
                    .sync(cx, configuration, member.ripple_layout(cx, width)?)?;
                visible = visible.child(member.interactions.overlay()?);
                target = member.interactions.attach::<S>(target, true);
            } else if let Some(ripple) = configuration
                && let Some(alpha) = ripple.hovered_alpha
            {
                let layer = material_copy_alpha(ripple.color, alpha);
                visible = visible.group_fill(overlay_color(background, layer));
                target = target.hover_group_pointer();
            }
        } else {
            if let Some(member) = member {
                member.interactions.clear();
            }
            target = target
                .hit()
                .on_hover_handler(rune::TxHandler::any(|tx| tx.live_only()));
        }
        Ok(target.child(visible))
    }
}

fn overlay_color(container: Color, layer: Color) -> Color {
    let alpha = layer.a + container.a * (1.0 - layer.a);
    if alpha == 0.0 {
        return Color::TRANSPARENT;
    }
    let over =
        |front: f32, back: f32| (front * layer.a + back * container.a * (1.0 - layer.a)) / alpha;
    Color {
        r: over(layer.r, container.r),
        g: over(layer.g, container.g),
        b: over(layer.b, container.b),
        a: alpha,
    }
}

/// Retained floating action button menu. Keep one per menu site in application
/// state and call [`Self::poll`] once from the app poll hook.
pub struct FloatingActionButtonMenu {
    alignment: FloatingActionButtonAlignment,
    key: String,
    state: RefCell<MenuState>,
}

impl Default for FloatingActionButtonMenu {
    fn default() -> Self {
        Self::new()
    }
}

impl FloatingActionButtonMenu {
    /// Creates a menu whose items and trigger align to the logical end.
    pub fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let id = NEXT
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .expect("floating action button menu keys exhausted");
        Self {
            alignment: FloatingActionButtonAlignment::End,
            key: format!("material-fab-menu-{id}"),
            state: RefCell::new(MenuState::default()),
        }
    }

    /// Aligns items and the trigger button within the menu's widest column.
    pub fn horizontal_alignment(mut self, alignment: FloatingActionButtonAlignment) -> Self {
        self.alignment = alignment;
        self
    }

    /// Builds the menu from a trigger button and ordered top-to-bottom items.
    /// `on_press` receives the pressed item's index; the caller owns expansion
    /// and any resulting action.
    pub fn view<S: 'static>(
        &self,
        cx: &mut Cx<S>,
        expanded: bool,
        button: El,
        items: &[FloatingActionButtonMenuItem],
        on_press: impl Fn(&mut S, usize) + 'static,
    ) -> Result<El, RippleError> {
        let theme = ThemeValues::current(cx);
        let fast_spatial = theme.motion(MotionRole::FastSpatial);
        let fast_effects = theme.motion(MotionRole::FastEffects);
        let slow_effects = theme.motion(MotionRole::SlowEffects);
        let count = items.len();
        let mut state = self.state.borrow_mut();

        state.composed |= expanded;
        state.members.truncate(count);
        while state.composed && state.members.len() < count {
            let key = format!("{}-item-{}", self.key, state.members.len());
            state.members.push(MenuMember::new(key));
        }
        state.expanded = expanded;
        state.fast_spatial = fast_spatial;
        state.fast_effects = fast_effects;
        state.slow_effects = slow_effects;
        state.reduced = cx.is_reduced_motion();

        let target_visible = if expanded { count as f32 } else { 0.0 };
        if !state.initialized || state.reduced {
            // Synchronize on every reduced-motion build, including when the
            // animation clock is paused or no poll is pending.
            state.initialized = true;
            state.stagger = ScalarMotion::Rest(target_visible);
            state.visible_count = if expanded { count } else { 0 };
            for member in &mut state.members {
                member.snap(if expanded { 1.0 } else { 0.0 });
            }
        }

        let any_visible = state
            .members
            .iter()
            .any(|member| member.alpha_presented > 0.0);
        let align = |e: El| match self.alignment {
            FloatingActionButtonAlignment::Start => e.items_start(),
            FloatingActionButtonAlignment::Center => e.items_center(),
            FloatingActionButtonAlignment::End => e.items_end(),
        };
        let items_key = format!("{}-items", self.key);
        let mut column = align(col()).w_fit().max_w_full().h_fit();
        if any_visible {
            let callbacks = Rc::new(on_press);
            let mut list = align(col())
                .key(&items_key)
                .w_fit()
                .max_w_full()
                .h_fit()
                .gap(ITEM_SPACING_VERTICAL_DP);
            for (index, (member, item)) in state.members.iter().zip(items).enumerate() {
                let callback = Rc::clone(&callbacks);
                let face = item
                    .clone()
                    .build(cx, Some(member), self.alignment, move |s| {
                        callback(s, index)
                    })?;
                list = list.child(face.key(&member.key));
            }
            column = column
                .child(list)
                .child(el().size(1.0, MENU_BUTTON_GAP_DP).inert().a11y_hidden());
        } else {
            for member in &state.members {
                member.interactions.clear();
            }
        }
        // Keep the trigger path across insertion of the list and spacer. Rune
        // tabs through actions before the trigger, so redirecting Tab here as
        // Compose does would loop. Down can wait for the first shown action.
        let has_enabled_item = items.iter().any(|item| item.enabled);
        let button = el()
            .key(format!("{}-trigger", self.key))
            .w_fit()
            .h_fit()
            .on_key_any(move |event, tx| {
                if expanded && has_enabled_item && event.key == Key::Down {
                    tx.focus_when_shown(&items_key, true);
                    return true;
                }
                false
            })
            .child(button.press_on_space_release());
        let mut root = align(el())
            .key(&self.key)
            .w_fit()
            .max_w_full()
            .h_fit()
            .px(MENU_PADDING_HORIZONTAL_DP)
            .pb(MENU_BUTTON_PADDING_BOTTOM_DP)
            .role("group")
            .child(column.child(button));
        if state.stagger.target() != target_visible {
            root = root.child(crate::motion::poll_after_build());
        }
        Ok(super::with_direction(cx, root))
    }

    /// Advances the item stagger, width and alpha transitions and item
    /// indications. Returns true when a frame changed geometry or alpha and the
    /// app should rebuild.
    pub fn poll(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        let mut state = self.state.borrow_mut();
        if !state.composed || !state.initialized {
            return Ok(false);
        }
        if !tx.window_visible() {
            // The shared input path cancels captures, pending timers and keys.
            // Rune wakes poll on visibility changes; leave motion untouched.
            return state.poll_buttons(tx);
        }
        let now = Duration::try_from_secs_f64(tx.t()).map_err(|_| RippleError::InvalidTime)?;
        let count = state.members.len();
        let target_visible = if state.expanded { count as f32 } else { 0.0 };
        let stagger = state
            .stagger
            .retarget_with_threshold(target_visible, state.slow_effects, now, state.reduced, 1.0)
            .map_err(RippleError::Motion)?;
        let visible_count =
            round_count(stagger.sample(now).map_err(RippleError::Motion)?.0).min(count);
        let mut running = stagger.running(now);
        // Validate every candidate before publishing any trajectory or presented
        // value. A finite override can still produce an unrepresentable sample.
        let mut candidates = Vec::with_capacity(count);
        for (index, member) in state.members.iter().enumerate() {
            let target = if visible_count > 0 && index >= count - visible_count {
                1.0
            } else {
                0.0
            };
            let width = member
                .width
                .retarget(target, state.fast_spatial, now, state.reduced)
                .map_err(RippleError::Motion)?;
            let alpha = member
                .alpha
                .retarget(target, state.fast_effects, now, state.reduced)
                .map_err(RippleError::Motion)?;
            let new_width = width.sample(now).map_err(RippleError::Motion)?.0;
            let new_alpha = alpha.sample(now).map_err(RippleError::Motion)?.0;
            running |= width.running(now) || alpha.running(now);
            candidates.push((width, alpha, new_width, new_alpha));
        }
        let mut rebuild = state.poll_buttons(tx)? || visible_count != state.visible_count;
        state.stagger = settled(stagger, now);
        state.visible_count = visible_count;
        for (member, (width, alpha, new_width, new_alpha)) in
            state.members.iter_mut().zip(candidates)
        {
            member.width = settled(width, now);
            member.alpha = settled(alpha, now);
            if new_width != member.width_presented {
                member.width_presented = new_width;
                rebuild = true;
            }
            if new_alpha != member.alpha_presented {
                member.alpha_presented = new_alpha;
                rebuild = true;
            }
        }
        if running {
            // Keep unfinished motion subscribed while Tx::t is paused so a
            // resumed window animation clock can advance it without new input.
            tx.wake_after(Duration::ZERO);
        }
        Ok(rebuild)
    }

    /// Cancels item presses, detaches indications and discards retained motion.
    pub fn clear(&self) {
        let mut state = self.state.borrow_mut();
        state.members.clear();
        state.composed = false;
        state.initialized = false;
        state.visible_count = 0;
        state.stagger = ScalarMotion::Rest(0.0);
    }
}

impl Drop for FloatingActionButtonMenu {
    fn drop(&mut self) {
        self.clear();
    }
}

struct MenuState {
    members: Vec<MenuMember>,
    stagger: ScalarMotion,
    composed: bool,
    initialized: bool,
    expanded: bool,
    visible_count: usize,
    fast_spatial: MotionSpec,
    fast_effects: MotionSpec,
    slow_effects: MotionSpec,
    reduced: bool,
}

impl MenuState {
    fn poll_buttons(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        let mut rebuild = false;
        for member in &self.members {
            rebuild |= member.interactions.poll_button(tx)?;
        }
        Ok(rebuild)
    }
}

impl Default for MenuState {
    fn default() -> Self {
        let scheme = MotionScheme::expressive();
        Self {
            members: Vec::new(),
            stagger: ScalarMotion::Rest(0.0),
            composed: false,
            initialized: false,
            expanded: false,
            visible_count: 0,
            fast_spatial: scheme.fast_spatial,
            fast_effects: scheme.fast_effects,
            slow_effects: scheme.slow_effects,
            reduced: false,
        }
    }
}

struct MenuMember {
    key: String,
    interactions: ButtonInteractions,
    width: ScalarMotion,
    alpha: ScalarMotion,
    width_presented: f32,
    alpha_presented: f32,
}

impl MenuMember {
    fn new(key: String) -> Self {
        Self {
            key,
            interactions: ButtonInteractions::new(),
            width: ScalarMotion::Rest(0.0),
            alpha: ScalarMotion::Rest(0.0),
            width_presented: 0.0,
            alpha_presented: 0.0,
        }
    }

    fn snap(&mut self, value: f32) {
        self.width = ScalarMotion::Rest(value);
        self.alpha = ScalarMotion::Rest(value);
        self.width_presented = value;
        self.alpha_presented = value;
    }

    fn ripple_layout<S: 'static>(
        &self,
        cx: &Cx<S>,
        width: f32,
    ) -> Result<RippleLayout, RippleError> {
        // The overlay is absolute. Rune can settle this layout read in the
        // same commit without the ripple changing the measured row size.
        let size = cx
            .layout_size(&self.key)
            .filter(|size| size.iter().all(|v| v.is_finite() && *v > 0.0))
            .unwrap_or([width, ITEM_MIN_HEIGHT_DP]);
        let outline = CornerBasedShape::FULL
            .resolve_outline([0.0, 0.0, size[0], size[1]], button_direction(cx))
            .map_err(RippleError::Shape)?;
        Ok(RippleLayout {
            size,
            bounded_clip: Some(outline.clone()),
            focus_ring_shape: Some(outline),
        })
    }
}

impl Drop for MenuMember {
    fn drop(&mut self) {
        self.interactions.clear();
    }
}

fn settled(motion: ScalarMotion, now: Duration) -> ScalarMotion {
    if motion.running(now) {
        motion
    } else {
        ScalarMotion::Rest(motion.target())
    }
}

fn round_count(value: f32) -> usize {
    if !value.is_finite() || value <= 0.0 {
        0
    } else {
        (value + 0.5).floor() as usize
    }
}
