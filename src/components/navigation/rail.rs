// Copyright 2024 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Wide rails from AndroidX Material3 1.6.0-alpha03, `WideNavigationRail.kt`
//! and `WideNavigationRailState.kt` (tokens 41.1.19).

mod state;

pub use state::WideNavigationRailState;
pub use state::WideNavigationRailValue;

use std::rc::Rc;

use rune::{
    Color, Cx, Direction, El, FocusGroupAxis, Orientation, OverlayTarget, Spring, Transition,
    TxHandler, col, el,
};

use super::item::direction;
use super::{NavigationItemState, NavigationPadding, WideNavigationRailItem};
use crate::color::{ColorScheme, material_copy_alpha};
use crate::layout::MeasurementToken;
use crate::shape::{Shape, Shapes};
use crate::{RippleError, ThemeValues};
use WideNavigationRailDefaults as D;
use state::{Frame, Presentation};

/// Placement of the destination group. The header always stays at the top.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WideNavigationRailArrangement {
    #[default]
    Top,
    /// Center in the entire inset rail, independently of header height and vertical padding.
    Center,
    Bottom,
    SpaceAround,
    SpaceBetween,
    SpaceEvenly,
}

/// Surface colors for both presentations. Use struct update syntax with
/// [`WideNavigationRailDefaults::colors`] to override individual roles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WideNavigationRailColors {
    pub container: Color,
    pub content: Color,
    pub modal_container: Color,
    pub modal_scrim: Color,
    pub modal_content: Color,
}

/// System back behavior. Escape and scrim activation always request collapse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModalWideNavigationRailProperties {
    pub should_dismiss_on_back_press: bool,
}

impl Default for ModalWideNavigationRailProperties {
    fn default() -> Self {
        D::MODAL_EXPANDED_PROPERTIES
    }
}

/// Token dimensions in dp and theme defaults shared by both rail builders.
pub struct WideNavigationRailDefaults;

impl WideNavigationRailDefaults {
    pub const COLLAPSED_WIDTH_DP: f32 = 96.0;
    pub const EXPANDED_MIN_WIDTH_DP: f32 = 220.0;
    pub const EXPANDED_MAX_WIDTH_DP: f32 = 360.0;
    pub const COLLAPSED_ITEM_MIN_HEIGHT_DP: f32 = 64.0;
    pub const ITEM_VERTICAL_SPACE_DP: f32 = MeasurementToken::Space50.dp();
    pub const HEADER_SPACE_DP: f32 = MeasurementToken::Space500.dp();
    pub const ARRANGEMENT: WideNavigationRailArrangement = WideNavigationRailArrangement::Top;
    pub const CONTENT_PADDING: NavigationPadding = NavigationPadding {
        top: 44.0,
        ..NavigationPadding::all(0.0)
    };
    pub const MODAL_EXPANDED_PROPERTIES: ModalWideNavigationRailProperties =
        ModalWideNavigationRailProperties {
            should_dismiss_on_back_press: true,
        };

    pub fn colors(scheme: &ColorScheme) -> WideNavigationRailColors {
        WideNavigationRailColors {
            container: scheme.surface,
            content: scheme
                .content_color_for(scheme.surface)
                .unwrap_or(scheme.on_surface),
            modal_container: scheme.surface_container,
            modal_content: scheme
                .content_color_for(scheme.surface_container)
                .unwrap_or(scheme.on_surface),
            modal_scrim: material_copy_alpha(scheme.scrim, 0.32),
        }
    }

    pub fn shape(shapes: &Shapes) -> Shape {
        shapes.none.clone()
    }

    pub fn modal_collapsed_shape(shapes: &Shapes) -> Shape {
        Self::shape(shapes)
    }

    pub fn modal_expanded_shape(shapes: &Shapes) -> Shape {
        shapes.large.as_shape()
    }

    /// Vertical and logical start safe areas. Provide [`crate::LayoutDirection`] for RTL.
    pub fn window_insets<S: 'static>(cx: &Cx<S>) -> NavigationPadding {
        let [top, right, bottom, left] = cx.safe_area();
        NavigationPadding {
            start: if direction(cx) == Some(Direction::Rtl) {
                right
            } else {
                left
            },
            top,
            end: 0.0,
            bottom,
        }
    }
}

/// In-layout rail. Supply a bounded height, normally as the first child of a
/// full-height row. Keep [`WideNavigationRailState`] across builds and call
/// [`WideNavigationRailState::poll`] in the app poll hook.
///
/// Rune reports arbitrary header measurements after layout. Expanded width
/// initially uses destination widths, then includes the measured header.
/// Compact heights clip overflow; choose a short bar when destinations cannot
/// fit. Custom shapes must support Rune's native child clipping.
pub struct WideNavigationRail {
    header: Option<El>,
    colors: Option<WideNavigationRailColors>,
    shape: Option<Shape>,
    insets: Option<NavigationPadding>,
    padding: NavigationPadding,
    arrangement: WideNavigationRailArrangement,
}

impl Default for WideNavigationRail {
    fn default() -> Self {
        Self::new()
    }
}

impl WideNavigationRail {
    pub const fn new() -> Self {
        Self {
            header: None,
            colors: None,
            shape: None,
            insets: None,
            padding: D::CONTENT_PADDING,
            arrangement: D::ARRANGEMENT,
        }
    }

    /// A prebuilt header keeps its own styling. Use the surface content color
    /// when constructing raw Rune text or icons.
    pub fn header(mut self, header: El) -> Self {
        self.header = Some(header);
        self
    }

    pub fn content_padding(mut self, padding: NavigationPadding) -> Self {
        self.padding = padding;
        self
    }

    /// Replace the default safe areas. Use zero if a parent consumed them.
    pub fn window_insets(mut self, insets: NavigationPadding) -> Self {
        self.insets = Some(insets);
        self
    }

    pub fn arrangement(mut self, arrangement: WideNavigationRailArrangement) -> Self {
        self.arrangement = arrangement;
        self
    }

    pub fn colors(mut self, colors: WideNavigationRailColors) -> Self {
        self.colors = Some(colors);
        self
    }

    pub fn shape(mut self, shape: Shape) -> Self {
        self.shape = Some(shape);
        self
    }

    /// Build a vertical tab group. Both closures receive logical slice indices.
    pub fn view<S: 'static>(
        self,
        cx: &mut Cx<S>,
        state: &WideNavigationRailState,
        items: &[WideNavigationRailItem],
        icon: impl FnMut(usize, Color, f32) -> El,
        on_select: impl Fn(&mut S, usize) + 'static,
    ) -> Result<El, RippleError> {
        self.build(cx, state, None, items, icon, on_select)
    }
}

/// A rail that expands above the page. The collapsed width remains reserved
/// unless [`Self::hide_on_collapse`] is enabled. Scrim, Escape and system back
/// collapse the shared state. Selection itself leaves dismissal to the caller.
///
/// The default overlay is a raised window backdrop. For a rail inside a scroll
/// viewport, clip or transformed ancestor use [`Self::overlay_target`]. This is
/// a same-window Rune dialog; platform-specific secure window flags are outside
/// its scope. Rune supplies gesture slop, velocity and focus restoration.
/// Supply [`crate::LayoutDirection`] for RTL: the inherited Rune direction
/// resolves after build, too late for safe areas and physical slide offsets.
#[derive(Default)]
pub struct ModalWideNavigationRail {
    rail: WideNavigationRail,
    modal: Modal,
}

#[derive(Default)]
struct Modal {
    hide: bool,
    scrollable: bool,
    pane_label: Option<String>,
    dismiss_label: Option<String>,
    shape: Option<Shape>,
    header_top: f32,
    properties: ModalWideNavigationRailProperties,
    host: Option<OverlayTarget>,
    focus_return: Option<String>,
}

impl ModalWideNavigationRail {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn header(mut self, header: El) -> Self {
        self.rail.header = Some(header);
        self
    }

    pub fn content_padding(mut self, padding: NavigationPadding) -> Self {
        self.rail.padding = padding;
        self
    }

    pub fn window_insets(mut self, insets: NavigationPadding) -> Self {
        self.rail.insets = Some(insets);
        self
    }

    pub fn arrangement(mut self, arrangement: WideNavigationRailArrangement) -> Self {
        self.rail.arrangement = arrangement;
        self
    }

    pub fn colors(mut self, colors: WideNavigationRailColors) -> Self {
        self.rail.colors = Some(colors);
        self
    }

    /// Slide from the start edge and allow horizontal swipe dismissal.
    pub fn hide_on_collapse(mut self, hide: bool) -> Self {
        self.modal.hide = hide;
        self
    }

    /// Let the modal header and destinations scroll together from the top.
    /// Use this when enlarged labels or a short window can cause overflow.
    /// The collapsed rail still uses the configured arrangement.
    pub fn scrollable_content(mut self, scrollable: bool) -> Self {
        self.modal.scrollable = scrollable;
        self
    }

    /// Localized accessible names for the dialog and the scrim action.
    /// Defaults to “Navigation rail” and “Close rail”.
    pub fn accessibility_labels(
        mut self,
        pane: impl Into<String>,
        dismiss: impl Into<String>,
    ) -> Self {
        self.modal.pane_label = Some(pane.into());
        self.modal.dismiss_label = Some(dismiss.into());
        self
    }

    pub fn collapsed_shape(mut self, shape: Shape) -> Self {
        self.rail.shape = Some(shape);
        self
    }

    pub fn expanded_shape(mut self, shape: Shape) -> Self {
        self.modal.shape = Some(shape);
        self
    }

    pub fn expanded_header_top_padding(mut self, dp: f32) -> Self {
        self.modal.header_top = dp;
        self
    }

    pub fn expanded_properties(mut self, properties: ModalWideNavigationRailProperties) -> Self {
        self.modal.properties = properties;
        self
    }

    /// Portal the dialog to a full-window, out-of-flow `El::overlay_target`
    /// mounted after page content. Use the same target name on both elements.
    pub fn overlay_target(mut self, target: impl Into<OverlayTarget>) -> Self {
        self.modal.host = Some(target.into());
        self
    }

    /// Explicit keyed opener to focus on dismissal. Use for an external trigger
    /// or a header with several controls. By default the in-layout header's
    /// selected or first focusable control receives focus on return.
    pub fn focus_return(mut self, key: impl Into<String>) -> Self {
        self.modal.focus_return = Some(key.into());
        self
    }

    /// The app owns selection. Call `collapse` from `on_select` to close on activation.
    pub fn view<S: 'static>(
        self,
        cx: &mut Cx<S>,
        state: &WideNavigationRailState,
        items: &[WideNavigationRailItem],
        icon: impl FnMut(usize, Color, f32) -> El,
        on_select: impl Fn(&mut S, usize) + 'static,
    ) -> Result<El, RippleError> {
        self.rail
            .build(cx, state, Some(self.modal), items, icon, on_select)
    }
}

impl WideNavigationRail {
    fn build<S: 'static>(
        self,
        cx: &mut Cx<S>,
        state: &WideNavigationRailState,
        modal: Option<Modal>,
        items: &[WideNavigationRailItem],
        mut icon: impl FnMut(usize, Color, f32) -> El,
        on_select: impl Fn(&mut S, usize) + 'static,
    ) -> Result<El, RippleError> {
        let theme = ThemeValues::current(cx);
        let colors = self
            .colors
            .unwrap_or_else(|| D::colors(&theme.color_scheme));
        for c in [
            colors.container,
            colors.content,
            colors.modal_container,
            colors.modal_content,
            colors.modal_scrim,
        ] {
            if ![c.r, c.g, c.b, c.a].into_iter().all(f32::is_finite) {
                return Err(RippleError::InvalidColor);
            }
        }
        let insets = self.insets.unwrap_or_else(|| D::window_insets(cx));
        let padding = self.padding;
        let header_top = modal.as_ref().map_or(0.0, |m| m.header_top);
        let scale = cx.env().scale;
        if !scale.is_finite()
            || scale <= 0.0
            || !scale.recip().is_finite()
            || !(D::EXPANDED_MAX_WIDTH_DP * scale).is_finite()
        {
            return Err(RippleError::InvalidScale);
        }
        if !padding.valid()
            || !insets.valid()
            || header_top < 0.0
            || !((padding.horizontal()
                + insets.horizontal()
                + padding.vertical()
                + insets.vertical()
                + header_top)
                * scale)
                .is_finite()
        {
            return Err(RippleError::InvalidSize);
        }
        let mode = match &modal {
            None => Presentation::Inline,
            Some(m) if m.hide => Presentation::Standalone,
            Some(_) => Presentation::Modal,
        };
        let frame = state.sync(cx, &theme, mode)?;
        let (window_width, window_height) = cx.window_size();
        let mut owner = el()
            .h_full()
            .min_w(0.0)
            .max_w_full()
            .shrink_by(0.0)
            .motion(Spring::NONE);
        // Keep a stable owner for gesture and dialog lifetime without taking
        // a flex slot (or introducing a gap) in the standalone presentation.
        if mode == Presentation::Standalone {
            owner = owner.absolute(0.0, 0.0);
        }
        if let Some(direction) = direction(cx) {
            owner = owner.dir(direction);
        }
        if (mode == Presentation::Standalone && !frame.dialog)
            || window_width <= 0.0
            || window_height <= 0.0
        {
            state.resize(0);
            return Ok(state.attach(owner.w(0.0)));
        }
        let mut modal = modal.filter(|_| frame.dialog);
        let header_key = format!("{}-header", state.0.key);
        // The caller supplies one live header. Moving it into the dialog removes
        // the old focus path before Rune records the modal's return target.
        // A keyed wrapper also works when the button itself is unkeyed.
        if let Some(m) = &mut modal
            && !m.hide
            && self.header.is_some()
            && m.focus_return.is_none()
        {
            m.focus_return = Some(header_key.clone());
        }
        let dialog = modal.as_ref();
        let scrollable = dialog.is_some_and(|m| m.scrollable);
        let header_top = if frame.dialog { header_top } else { 0.0 };
        let snap = |dp: f32| (dp * scale).round() / scale;
        let inset_width = snap(insets.start) + snap(insets.end);
        let padding_width = snap(padding.start) + snap(padding.end);
        let max_width = snap(D::EXPANDED_MAX_WIDTH_DP);
        let limit = if frame.dialog {
            window_width.min(max_width)
        } else {
            window_width
        };
        let max_outer = (max_width + inset_width).min(limit);
        let max_inner = (max_outer - inset_width - padding_width).max(0.0);
        let min_width = snap(frame.width).clamp(0.0, max_inner);
        let header_size = self
            .header
            .as_ref()
            .and_then(|_| cx.layout_size(&header_key));
        let width_cap = if frame.expanded {
            let widest = items
                .iter()
                .map(|item| item.intrinsic_width(cx, true))
                .fold(header_size.map_or(0.0, |size| size[0]), f32::max)
                .min(max_inner);
            (widest > snap(D::EXPANDED_MIN_WIDTH_DP)).then_some(widest)
        } else {
            // The full-range spring can still be moving outward on reversal.
            // Only the animated minimum may grow past the last displayed width.
            state.0.full_range_cap.get()
        };
        let inner_width = width_cap.map_or(min_width, |cap| {
            snap(frame.full_range)
                .min(cap)
                .min(max_inner)
                .max(min_width)
        });
        let outer_width = (inner_width + inset_width + padding_width).min(max_outer);
        // The inline footprint is independent of the modal window's maximum.
        let collapsed = (snap(D::COLLAPSED_WIDTH_DP) + inset_width + padding_width)
            .min(max_width + inset_width)
            .min(window_width);
        let reserved = match mode {
            Presentation::Inline => outer_width,
            Presentation::Modal => collapsed,
            Presentation::Standalone => 0.0,
        };
        owner = owner.w(reserved);
        let measured = if frame.dialog {
            None
        } else {
            cx.layout_size(&state.0.key)
        };
        let actual_width = measured.map_or(outer_width, |size| size[0]);
        let mut max_item = if frame.expanded { max_inner } else { min_width };
        // The host can be narrower than the window. Use its settled constraint
        // for wrapping, while keeping the intrinsic endpoint during a resize.
        if actual_width < outer_width && !state.is_animating() {
            max_item = max_item.min(actual_width - inset_width - padding_width);
        }
        // The host constraint wins over the item's preferred minimum. Keep a
        // positive pixel for Rune when insets leave no drawable area.
        let max_item = max_item.max(1.0 / scale);
        let item_height = snap(frame.height);
        let spacing = snap(frame.spacing);
        if ![max_item, item_height, spacing]
            .into_iter()
            .all(|v| (v * scale).is_finite())
        {
            return Err(RippleError::UnrepresentableSample);
        }
        let height = if frame.dialog {
            (window_height - cx.keyboard_inset()).max(1.0 / scale)
        } else {
            measured
                .map(|size| size[1])
                .filter(|h| *h > 0.0)
                .unwrap_or(window_height)
        };
        let base_shape = self.shape.unwrap_or_else(|| D::shape(&theme.shapes));
        let (scope, container, content, shape) = if let Some(m) = dialog {
            (
                &state.0.modal_surface,
                colors.modal_container,
                colors.modal_content,
                m.shape
                    .clone()
                    .unwrap_or_else(|| D::modal_expanded_shape(&theme.shapes)),
            )
        } else {
            (
                &state.0.surface,
                colors.container,
                colors.content,
                base_shape.clone(),
            )
        };
        let corners = shape
            .rune_element_corners([actual_width.max(1.0 / scale), height])
            .map_err(RippleError::Shape)?;
        let rtl = direction(cx) == Some(Direction::Rtl);
        let [sx, sy] = predictive_scale(frame, outer_width, height);
        let start = if rtl { 1.0 } else { 0.0 };
        let mut column = col()
            .w_full()
            .h_full()
            .min_w(0.0)
            .items_start()
            .pl(snap(insets.start) + snap(padding.start))
            .pr(snap(insets.end) + snap(padding.end))
            .pt(snap(padding.top))
            .pb(snap(padding.bottom))
            .origin(1.0 - start, 0.5)
            .scale_xy(sy / sx, 1.0);
        column = if scrollable {
            column.h_fit().shrink_by(0.0)
        } else {
            column
                .pt(snap(insets.top) + snap(padding.top))
                .pb(snap(insets.bottom) + snap(padding.bottom))
        };
        if self.header.is_some() || header_top > 0.0 {
            let mut header = col()
                .w_fit()
                .h_fit()
                .max_w(max_inner)
                .key(header_key)
                .pt(snap(header_top))
                .shrink_by(0.0);
            if let Some(content) = self.header {
                header = header.child(content);
            }
            // Give the header the full loose constraint before measuring its
            // natural width. Otherwise a wide header can never grow the rail.
            column = column.child(
                col()
                    .w(max_inner)
                    .h_fit()
                    .items_start()
                    .shrink_by(0.0)
                    .child(header),
            );
            if header_size.is_none_or(|size| size[1] > 0.0) {
                column = column.child(
                    el().h(snap(D::HEADER_SPACE_DP))
                        .shrink_by(0.0)
                        .a11y_hidden(),
                );
            }
        }
        let group = col()
            .items_start()
            .gap(spacing)
            .min_h(0.0)
            .role("tablist")
            .orientation(Orientation::Vertical)
            .focus_group()
            .focus_group_axis(FocusGroupAxis::Vertical)
            .no_focus_follows();
        let mut group = match self.arrangement {
            _ if scrollable => group.w_full().h_fit().shrink_by(0.0).justify_start(),
            WideNavigationRailArrangement::Center => group
                .pin(
                    Some(snap(insets.start) + snap(padding.start)),
                    Some(snap(insets.top)),
                    Some(snap(insets.end) + snap(padding.end)),
                    Some(snap(insets.bottom)),
                )
                .justify_center(),
            WideNavigationRailArrangement::Top => group.w_full().grow(1.0).justify_start(),
            WideNavigationRailArrangement::Bottom => group.w_full().grow(1.0).justify_end(),
            WideNavigationRailArrangement::SpaceAround => group.w_full().grow(1.0).justify_around(),
            WideNavigationRailArrangement::SpaceBetween => {
                group.w_full().grow(1.0).justify_between()
            }
            WideNavigationRailArrangement::SpaceEvenly => group.w_full().grow(1.0).justify_evenly(),
        };
        state.resize(items.len());
        let select = Rc::new(on_select);
        let mut surface = scope.provide(cx, container, Some(content), 0.0, |cx, background| {
            let states = state.0.items.borrow();
            for (index, item) in items.iter().enumerate() {
                let select = select.clone();
                let tab = item.view(
                    cx,
                    &states[index],
                    state.is_expanded() || mode == Presentation::Standalone,
                    max_item,
                    item_height,
                    |tint, size| icon(index, tint, size),
                    move |s| select(s, index),
                )?;
                group = group.child(tab.shrink_by(0.0).position_in_set(index + 1, items.len()));
            }
            let mut body = column.child(group);
            if scrollable {
                let viewport = state.0.viewport.get_or_init(Default::default);
                body = col()
                    .w_full()
                    .h_full()
                    .pt(snap(insets.top))
                    .pb(snap(insets.bottom))
                    .child(
                        viewport
                            .view(cx, body)
                            .w_full()
                            .h_full()
                            .scroll_mouse_drag(true),
                    );
            }
            Ok::<_, RippleError>(
                el().key(&state.0.key)
                    .w_full()
                    .h_full()
                    .min_w(0.0)
                    .role("navigation")
                    .motion(Spring::NONE)
                    .transition(Transition::none())
                    .no_window_drag()
                    .fill(background)
                    .corners(corners)
                    .clip_corners(corners)
                    .child(body),
            )
        })?;
        state.0.full_range_cap.set(width_cap.map(|_| inner_width));
        let Some(modal) = modal else {
            return Ok(state.attach(owner.child(surface)));
        };
        if !modal.hide {
            let base = base_shape
                .rune_element_corners([reserved, window_height])
                .map_err(RippleError::Shape)?;
            owner = state.0.surface.provide(
                cx,
                colors.container,
                Some(colors.content),
                0.0,
                |_, color| {
                    owner.child(
                        el().w_full()
                            .h_full()
                            .corners(base)
                            .fill(color)
                            .inert()
                            .a11y_hidden(),
                    )
                },
            );
        }
        surface = surface
            .size(outer_width, height)
            .origin(start, 0.5)
            .scale_xy(sx, sy);
        if modal.hide {
            let drag_state = state.clone();
            let shift = (1.0 - frame.slide) * outer_width;
            surface = surface
                .offset(if rtl { shift } else { -shift }, 0.0)
                .on_drag_any(move |drag, tx| drag_state.drag(drag, tx))
                .claims_drag_axis(true)
                .touch_drag_axis(true);
        }
        let owner = modal.mount(
            cx,
            state,
            owner,
            surface,
            material_copy_alpha(colors.modal_scrim, colors.modal_scrim.a * frame.scrim),
        );
        Ok(state.attach(owner))
    }
}

impl Modal {
    fn mount<S: 'static>(
        self,
        cx: &Cx<S>,
        state: &WideNavigationRailState,
        owner: El,
        surface: El,
        scrim_color: Color,
    ) -> El {
        let rtl = direction(cx) == Some(Direction::Rtl);
        let dismiss = state.clone();
        let scrim = el()
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .role("button")
            .label(self.dismiss_label.unwrap_or_else(|| "Close rail".into()))
            .fill(scrim_color)
            .on_background_press(TxHandler::any(move |tx| {
                dismiss.dismiss();
                tx.request_poll();
            }));
        let escape = state.clone();
        let back = state.clone();
        let mut dialog = el()
            .key(format!("{}-dialog", state.0.key))
            .motion(Spring::NONE)
            .transition(Transition::none())
            .role("dialog")
            .label(self.pane_label.unwrap_or_else(|| "Navigation rail".into()))
            .items_start()
            .no_window_drag()
            .modal_tx(false, move |_: &mut S, tx| {
                escape.collapse();
                tx.request_poll();
            })
            .on_back_gesture(move |_: &mut S, event, tx| {
                if self.properties.should_dismiss_on_back_press {
                    back.back(event, rtl, tx);
                }
                true
            })
            .child(scrim)
            .child(surface);
        if let Some(trigger) = self.focus_return {
            dialog = dialog.focus_return(trigger);
        }
        if let Some(host) = self.host {
            owner.portal(host, dialog.absolute(0.0, 0.0).w_full().h_full())
        } else {
            let (window_width, window_height) = cx.window_size();
            let key = format!("{}-anchor", state.0.key);
            owner
                .child(
                    el().key(&key)
                        .absolute(0.0, 0.0)
                        .size(1.0, 1.0)
                        .a11y_hidden(),
                )
                .child(
                    dialog
                        .size(window_width, window_height)
                        .anchored_backdrop(key)
                        .raise(),
                )
        }
    }
}

fn predictive_scale(frame: Frame, width: f32, height: f32) -> [f32; 2] {
    if frame.back == 0.0 || width <= 0.0 || height <= 0.0 {
        return [1.0, 1.0];
    }
    // Match the swipe edge and preserve child aspect ratio with a counter-scale.
    let x = 1.0 + frame.back * width.min(24.0) / width;
    let y = 1.0 - frame.back.abs() * height.min(48.0) / height;
    [x.max(f32::EPSILON), y.max(f32::EPSILON)]
}
