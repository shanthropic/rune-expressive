// Copyright 2022, 2025 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Vertical groups and labels from AndroidX Material3 1.6.0-alpha03
//! `Menu.kt` and `MenuDefaults.kt` at `eb1a68925b0b9759246783c594a7533e600dbc8c`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use rune::{Color, Cx, Direction, El, Spring, Tx, col, el, text};

use super::item::MenuItemState;
use super::{MenuDefaults, MenuGroupShapes, MenuItem, text_width};
use crate::HorizontalDivider;
use crate::color::{ContentColor, material_copy_alpha};
use crate::components::button::button_label;
use crate::interaction::RippleError;
use crate::motion::{MotionRole, MotionSpec};
use crate::shape::{AnimatedShape, LayoutDirection, Shape};
use crate::theme::{SurfaceScope, ThemeValues, surface_border};

/// A vertical group of related popup items, optionally headed by a text label.
/// The popup supplies its position and the width shared by all groups. Items
/// use their position within this group, excluding the label.
///
/// The initial shape stays active until the pointer first leaves the group.
/// Subsequent exits and entries morph the corners with `FastSpatial`. Rune's
/// native rounded clip covers the rows and their indications. Unsupported
/// outlines return [`RippleError::Shape`]; see [`crate::shape`]. The shadow
/// uses Rune blur to approximate platform elevation.
pub struct DropdownMenuGroup<S: 'static> {
    items: Vec<MenuItem<S>>,
    dividers: Vec<usize>,
    label: Option<String>,
    vibrant: bool,
    shapes: Option<MenuGroupShapes>,
    container_color: Option<Color>,
    tonal_elevation_dp: f32,
    shadow_elevation_dp: f32,
    border: Option<(f32, Color)>,
    padding: [f32; 4],
}

impl<S: 'static> Default for DropdownMenuGroup<S> {
    fn default() -> Self {
        Self::new()
    }
}

impl<S: 'static> DropdownMenuGroup<S> {
    /// An empty group with the standard palette and position-dependent shapes.
    pub fn new() -> Self {
        let vertical = MenuDefaults::GROUP_VERTICAL_PADDING_DP;
        Self {
            items: Vec::new(),
            dividers: Vec::new(),
            label: None,
            vibrant: false,
            shapes: None,
            container_color: None,
            tonal_elevation_dp: MenuDefaults::TONAL_ELEVATION_DP,
            shadow_elevation_dp: MenuDefaults::SHADOW_ELEVATION_DP,
            border: None,
            padding: [0.0, vertical, 0.0, vertical],
        }
    }

    /// Append an action, checkable item or selectable item in navigation order.
    pub fn item(mut self, item: impl Into<MenuItem<S>>) -> Self {
        self.items.push(item.into());
        self
    }

    /// Insert a padded [`HorizontalDivider`] after the heading or the last
    /// appended item. Separators do not affect item shapes or keyboard order.
    pub fn divider(mut self) -> Self {
        self.dividers.push(self.items.len());
        self
    }

    /// Place a non-interactive `LabelLarge` heading above the items.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Use the vibrant defaults for both the container and its items.
    pub fn vibrant(mut self, vibrant: bool) -> Self {
        self.vibrant = vibrant;
        self
    }

    /// Override both the initial/hovered and inactive group shapes.
    pub fn shapes(mut self, shapes: MenuGroupShapes) -> Self {
        self.shapes = Some(shapes);
        self
    }

    /// Override the group background independently of the item palette.
    pub fn container_color(mut self, color: Color) -> Self {
        self.container_color = Some(color);
        self
    }

    /// Add to the inherited tonal elevation for this surface and its contents.
    pub fn tonal_elevation_dp(mut self, dp: f32) -> Self {
        self.tonal_elevation_dp = dp;
        self
    }

    /// Set the group shadow elevation in dp. Zero disables the shadow.
    pub fn shadow_elevation_dp(mut self, dp: f32) -> Self {
        self.shadow_elevation_dp = dp;
        self
    }

    /// Inset `(width_dp, color)` border. A zero width draws a one-pixel hairline.
    pub fn border(mut self, border: Option<(f32, Color)>) -> Self {
        self.border = border;
        self
    }

    /// Logical `[start, top, end, bottom]` padding around the label and rows in dp.
    pub fn content_padding(mut self, padding: [f32; 4]) -> Self {
        self.padding = padding;
        self
    }

    pub(super) fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub(super) fn has_enabled_item(&self) -> bool {
        self.items.iter().any(MenuItem::is_enabled)
    }

    pub(super) fn natural_width(&self, cx: &Cx<S>, state: Option<&MenuGroupState>) -> f32 {
        let label = self.label.as_deref().map_or(0.0, |label| {
            let style = ThemeValues::current(cx).typography.label_large;
            (text_width(cx, label, style)
                + MenuDefaults::GROUP_LABEL_START_PADDING_DP
                + MenuDefaults::GROUP_LABEL_END_PADDING_DP)
                .clamp(
                    MenuDefaults::ITEM_MIN_WIDTH_DP,
                    MenuDefaults::ITEM_MAX_WIDTH_DP,
                )
        });
        let states = state.map(|group| group.items.borrow());
        let widest = self
            .items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                item.natural_width(cx, states.as_ref().and_then(|rows| rows.get(index)))
            })
            .fold(label, f32::max);
        self.padding[0] + widest + self.padding[2]
    }

    pub(super) fn view(
        self,
        cx: &mut Cx<S>,
        state: &MenuGroupState,
        (index, count): (usize, usize),
        width_dp: f32,
        prefix: &str,
        preserve_editor_focus: bool,
    ) -> Result<El, RippleError> {
        let [start, top, end, bottom] = self.padding;
        let row_width = width_dp - start - end;
        let elevation = self.shadow_elevation_dp;
        let scale = cx.env().scale;
        if !scale.is_finite() || scale <= 0.0 || !scale.recip().is_finite() {
            return Err(RippleError::InvalidScale);
        }
        if !self.padding.iter().all(|p| p.is_finite() && *p >= 0.0)
            || !row_width.is_finite()
            || row_width <= 0.0
            || !(2.0 * elevation * scale).is_finite()
        {
            return Err(RippleError::InvalidSize);
        }
        // The column owns its intrinsic height. Keyed layout reads refine the
        // clip and border without fixing the height or tracking scroll offsets.
        let size = cx
            .layout_size(prefix)
            .filter(|size| size.iter().all(|v| v.is_finite() && *v > 0.0))
            .unwrap_or([width_dp; 2]);
        let border =
            surface_border(self.border, size, scale).map_err(|_| RippleError::InvalidSize)?;
        let shapes = self
            .shapes
            .unwrap_or_else(|| MenuDefaults::group_shape(cx, index, count));
        let motion = GroupMotion::sync(cx, state.motion.borrow().as_ref(), shapes, size)?;
        let corners = motion
            .shape
            .shape()
            .rune_element_corners(size)
            .map_err(RippleError::Shape)?;
        let color = self.container_color.unwrap_or_else(|| {
            if self.vibrant {
                MenuDefaults::group_vibrant_container_color(cx)
            } else {
                MenuDefaults::group_standard_container_color(cx)
            }
        });
        let mut outer = col()
            .key(prefix)
            .role("group")
            .motion(Spring::NONE)
            .w(width_dp)
            .items_stretch()
            .corners(corners);
        if let Some(direction) = cx.provided::<LayoutDirection>() {
            outer = outer.dir(match *direction {
                LayoutDirection::Ltr => Direction::Ltr,
                LayoutDirection::Rtl => Direction::Rtl,
            });
        }
        let mut content = col()
            .motion(Spring::NONE)
            .items_stretch()
            .pl(start)
            .pt(top)
            .pr(end)
            .pb(bottom)
            .corners(corners)
            .clip_corners(corners);
        let mut outer = state.surface.provide(
            cx,
            color,
            None,
            self.tonal_elevation_dp,
            |cx, background| {
                if let Some(label) = self.label {
                    outer = outer.label(&label);
                    let heading = button_label(
                        cx,
                        text(label).motion(Spring::NONE).wrap_anywhere().shrink(),
                        ThemeValues::current(cx).typography.label_large,
                        ContentColor::current(cx),
                    );
                    content = content.child(
                        el().motion(Spring::NONE)
                            .items_center()
                            .min_h(MenuDefaults::GROUP_LABEL_MIN_HEIGHT_DP)
                            .max_w(MenuDefaults::ITEM_MAX_WIDTH_DP)
                            .pl(MenuDefaults::GROUP_LABEL_START_PADDING_DP)
                            .pr(MenuDefaults::GROUP_LABEL_END_PADDING_DP)
                            .child(heading)
                            .inert()
                            .a11y_hidden(),
                    );
                }
                let count = self.items.len();
                let mut states = state.items.borrow_mut();
                for removed in states.iter().skip(count) {
                    removed.clear();
                }
                states.resize_with(count, MenuItemState::default);
                let mut dividers = self.dividers.into_iter().peekable();
                let mut first_enabled = true;
                let mut rows = self.items.into_iter().zip(states.iter());
                for index in 0..=count {
                    while dividers.next_if_eq(&index).is_some() {
                        content = content.child(
                            col()
                                .px(MenuDefaults::DIVIDER_HORIZONTAL_PADDING_DP)
                                .py(MenuDefaults::DIVIDER_VERTICAL_PADDING_DP)
                                .child(HorizontalDivider::new().view(cx)),
                        );
                    }
                    let Some((item, state)) = rows.next() else {
                        break;
                    };
                    let enabled = item.is_enabled();
                    let mut row = item.view(cx, state, index, count, row_width, self.vibrant)?;
                    if enabled && preserve_editor_focus {
                        // Rune's focusable descendants handle pointer focus independently.
                        row = row.preserve_focus_on_press(true);
                    } else if enabled && first_enabled {
                        // Rune uses the first eligible autofocus descendant of
                        // the whole popup, including under Cx::web_focus.
                        row = row.autofocus();
                        first_enabled = false;
                    }
                    if row.key_ref().is_none() {
                        row = row.key(format!("{prefix}-row-{index}"));
                    }
                    content = content.child(row);
                }
                Ok::<_, RippleError>(outer.fill(background).child(content))
            },
        )?;
        // Keep the caster outside the clip and the border above all row paint.
        if elevation > 0.0 {
            outer = outer.shadow(
                elevation,
                2.0 * elevation,
                material_copy_alpha(Color::BLACK, 0.24),
            );
        }
        if let Some((width, color)) = border {
            let edge = Some(0.0);
            outer = outer.child(
                el().pin(edge, edge, edge, edge)
                    .motion(Spring::NONE)
                    .corners(corners)
                    .border(width, color)
                    .inert()
                    .a11y_hidden(),
            );
        }
        let hover = motion.hover.clone();
        state.motion.replace(Some(motion));
        Ok(outer.on_hover_change_any(move |inside, tx| {
            // Only transitions after the first entry can change the outline.
            if let Some(previous) = hover.get() {
                hover.set(Some(inside));
                if inside != previous && tx.window_visible() {
                    tx.wake_after(Duration::ZERO);
                }
            } else if inside {
                hover.set(Some(true));
            }
            tx.live_only();
        }))
    }
}

#[derive(Default)]
pub(super) struct MenuGroupState {
    surface: SurfaceScope,
    items: RefCell<Vec<MenuItemState>>,
    motion: RefCell<Option<GroupMotion>>,
}

impl MenuGroupState {
    pub(super) fn poll(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        let mut changed = false;
        if tx.window_visible()
            && let Some(motion) = self.motion.borrow_mut().as_mut()
        {
            changed |= motion.poll(tx)?;
        }
        for item in self.items.borrow().iter() {
            changed |= item.poll(tx)?;
        }
        Ok(changed)
    }

    pub(super) fn clear(&self) {
        self.motion.take();
        for item in self.items.take() {
            item.clear();
        }
    }
}

struct GroupMotion {
    // None until the first entry. A removed group's handlers retain only its old cell.
    hover: Rc<Cell<Option<bool>>>,
    shapes: MenuGroupShapes,
    shape: AnimatedShape,
    spec: MotionSpec,
    size: [f32; 2],
    running: bool,
}

impl GroupMotion {
    fn sync<S: 'static>(
        cx: &Cx<S>,
        previous: Option<&Self>,
        shapes: MenuGroupShapes,
        size: [f32; 2],
    ) -> Result<Self, RippleError> {
        let spec = ThemeValues::current(cx).motion(MotionRole::FastSpatial);
        spec.validate()?;
        let hover = previous.map(|old| old.hover.clone()).unwrap_or_default();
        // AndroidX keys the animation by both shapes but retains hover history.
        let retained = previous.filter(|old| old.shapes == shapes && !cx.is_reduced_motion());
        let shape = retained.map_or_else(
            || {
                AnimatedShape::new(if hover.get() == Some(false) {
                    shapes.inactive_shape.clone()
                } else {
                    shapes.shape.clone()
                })
            },
            |old| old.shape.clone(),
        );
        shape.sync(cx);
        Ok(Self {
            hover,
            shapes,
            shape,
            spec,
            size,
            running: retained.is_some_and(|old| old.running),
        })
    }

    fn poll(&mut self, tx: &mut Tx) -> Result<bool, RippleError> {
        let target = if self.hover.get() == Some(false) {
            &self.shapes.inactive_shape
        } else {
            &self.shapes.shape
        };
        let retarget = self.shape.target() != *target;
        if !retarget && !self.running {
            return Ok(false);
        }
        let now = Duration::try_from_secs_f64(tx.t()).map_err(|_| RippleError::InvalidTime)?;
        let next = self.shape.clone();
        if retarget {
            target
                .rune_element_corners(self.size)
                .map_err(RippleError::Shape)?;
            if !matches!(
                (&self.shapes.shape, &self.shapes.inactive_shape),
                (Shape::CornerBased(_), Shape::CornerBased(_))
            ) {
                self.shape = AnimatedShape::new(target.clone());
                return Ok(true);
            }
            next.animate_to_tx(target.clone(), self.spec, tx)?;
        }
        // Validate at the measured bounds before publishing this sample.
        next.sample(now)?
            .rune_element_corners(self.size)
            .map_err(RippleError::Shape)?;
        let changed = next.poll(tx)?;
        self.running = next.is_running(now);
        self.shape = next;
        Ok(changed)
    }
}
