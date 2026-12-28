// Copyright 2024, 2025, 2026 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Material 3 Expressive `ButtonGroup` and `animateWidth` from AndroidX
//! 1.6.0-alpha03, token version 41.1.19.
//!
//! Retain one [`ButtonGroup`] per row and call [`ButtonGroup::poll`] in the app
//! poll hook. Rune exposes final layout through `Cx::layout_size` but has no
//! Compose intrinsic measurement pass for arbitrary children. Supply resting
//! widths in logical dp, independent of the animated sizes. Rune mirrors the
//! row and its logical corners together in RTL. Provide [`LayoutDirection`]
//! for the row and the button indications' physical clips to agree.
//! [`VerticalButtonGroup`] stacks single-choice toggles at their natural widths.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use rune::{Color, Cx, Direction, El, Spring, Tx, col, row};

use super::button::{Button, ButtonInteractions, ButtonShapes};
use super::icon_button::IconButton;
use super::toggle_button::{ToggleButton, ToggleButtonDefaults, ToggleButtonShapes, ToggleLayout};
use crate::interaction::{
    PressInteraction, PressInteractionReceiver, RippleError, RippleInteraction,
};
use crate::layout::{
    MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP, MeasurementToken, MinimumInteractiveComponentSize,
};
use crate::motion::{MotionRole, MotionScheme, MotionSpec, ScalarMotion};
use crate::shape::{
    AnimatedShape, CornerBasedShape, CornerSize, CornerTreatment, LayoutDirection, Shape, Shapes,
};
use crate::theme::ThemeValues;

/// Defaults for standard and connected groups.
pub struct ButtonGroupDefaults;

impl ButtonGroupDefaults {
    pub const EXPANDED_RATIO: f32 = 0.15;
    pub const SPACE_BETWEEN_DP: f32 = MeasurementToken::Space150.dp();
    pub const CONNECTED_SPACE_BETWEEN_DP: f32 = MeasurementToken::Space25.dp();
    /// The sample stacks 48 dp targets at a 42 dp pitch for 40 dp faces.
    pub const VERTICAL_SPACE_BETWEEN_DP: f32 = -6.0;
    /// End padding of `ButtonDefaults.ContentPadding` used by `animateWidth`.
    pub const COMPRESSION_LIMIT_DP: f32 = MeasurementToken::Space300.dp();

    /// Full outer ends, small inner corners and extra-small pressed inner corners.
    /// A single visible item has two outer ends. Checked items rest fully rounded.
    pub fn connected_shapes(index: usize, count: usize, checked: bool) -> ButtonShapes {
        Self::connected_toggle_shapes(index, count).resolve(checked)
    }

    /// All three horizontal endpoints, in logical start/end order.
    pub fn connected_toggle_shapes(index: usize, count: usize) -> ToggleButtonShapes {
        let shape = |inner: CornerSize| {
            let start = if index == 0 {
                CornerSize::FULL
            } else {
                inner.clone()
            };
            let end = if index == count.saturating_sub(1) {
                CornerSize::FULL
            } else {
                inner
            };
            Shape::CornerBased(CornerBasedShape {
                corners: [start.clone(), end.clone(), end, start],
                treatment: CornerTreatment::Rounded,
            })
        };
        ToggleButtonShapes {
            shape: shape(CornerSize::SMALL),
            pressed_shape: shape(CornerSize::EXTRA_SMALL),
            checked_shape: Shape::CornerBased(CornerBasedShape::FULL),
        }
    }

    /// VerticalButtonGroupSample uses 100% outer corners and the small toggle's
    /// pressed shape. A sole member has both outer ends. These are the logical
    /// shapes before [`VerticalButtonGroup`] fits them to Rune's live clips.
    pub fn vertical_connected_shapes(
        index: usize,
        count: usize,
        shapes: &Shapes,
    ) -> ToggleButtonShapes {
        let top = if index == 0 {
            CornerSize::FULL
        } else {
            CornerSize::SMALL
        };
        let bottom = if index == count.saturating_sub(1) {
            CornerSize::FULL
        } else {
            CornerSize::SMALL
        };
        ToggleButtonShapes {
            shape: Shape::CornerBased(CornerBasedShape {
                corners: [top.clone(), top, bottom.clone(), bottom],
                treatment: CornerTreatment::Rounded,
            }),
            pressed_shape: ToggleButtonDefaults::shapes_for(ToggleButtonDefaults::SIZE, shapes)
                .pressed_shape,
            checked_shape: Shape::CornerBased(CornerBasedShape::FULL),
        }
    }
}

/// A member's resting measurement and the amount it can give to its neighbors.
/// Rune uses the outer box for hit testing. Reserve the scoped interactive
/// minimum (at least 48 dp) even when two neighbors compress the same button.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonGroupItem {
    pub width_dp: f32,
    pub compression_limit_dp: f32,
    /// Caller-owned selection. Leave unset for an ordinary action.
    pub checked: Option<bool>,
}

impl ButtonGroupItem {
    pub const fn new(width_dp: f32) -> Self {
        Self {
            width_dp,
            compression_limit_dp: ButtonGroupDefaults::COMPRESSION_LIMIT_DP,
            checked: None,
        }
    }

    pub const fn compression_limit(mut self, dp: f32) -> Self {
        self.compression_limit_dp = dp;
        self
    }

    /// Makes the slot's button or icon button a checkbox with caller-owned selection.
    /// Both group styles use fast spatial motion for text toggles and default
    /// effects motion for icon toggles.
    pub const fn checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }
}

/// Placement and shared press source for one visible action.
pub struct ButtonGroupSlot<'a> {
    /// Logical item index, or the first hidden index for the overflow indicator.
    pub index: usize,
    /// Current pixel-rounded width, including content padding, in logical dp.
    pub width_dp: f32,
    /// Connected shape overrides. Standard items and overflow use their own defaults.
    pub shapes: Option<ButtonShapes>,
    /// Caller-owned selection, or `None` for ordinary actions and overflow.
    pub checked: Option<bool>,
    pub interactions: &'a ButtonInteractions,
}

impl ButtonGroupSlot<'_> {
    /// A controlled toggle with the group's width, press source and connected
    /// corners. An explicit item selection overrides the button's checked value.
    pub fn toggle_button<S: 'static>(
        self,
        cx: &Cx<S>,
        mut button: ToggleButton<'_>,
        on_change: impl Fn(&mut S, bool) + 'static,
    ) -> Result<El, RippleError> {
        button.checked = self.checked.unwrap_or(button.checked);
        let mut shapes = self.shapes;
        if let Some(shapes) = &mut shapes
            && self.checked.is_none()
            && button.checked
        {
            shapes.shape = Shape::CornerBased(CornerBasedShape::FULL);
        }
        button.width(self.width_dp).view_inner(
            cx,
            Some(self.interactions),
            ToggleLayout::Row(shapes),
            on_change,
        )
    }

    /// Applies the group's width and shapes to both the button and its indication.
    /// Built-in labels show their first line without an ellipsis and can draw into
    /// the padding up to the button's clip. The accessible label stays intact.
    pub fn button<S: 'static>(
        self,
        cx: &Cx<S>,
        button: Button,
        on_press: impl Fn(&mut S) + 'static,
    ) -> Result<El, RippleError> {
        button
            .in_group(self.shapes, self.checked)
            .width(self.width_dp)
            .view_with_interactions(cx, self.interactions, on_press)
    }

    /// Applies the current slot width to the icon button's visual, hit target
    /// and indication. The size token still determines height and icon size.
    pub fn icon_button<S: 'static>(
        self,
        cx: &Cx<S>,
        button: IconButton,
        icon: impl FnOnce(Color, f32) -> El,
        on_press: impl Fn(&mut S) + 'static,
    ) -> Result<El, RippleError> {
        button
            .in_group(self.width_dp, self.shapes, self.checked)
            .view_with_interactions(cx, self.interactions, icon, on_press)
    }
}

/// Retained horizontal button group. Members keep their identity by logical index.
/// Call [`Self::clear`] when replacing or reordering the actions or removing the row.
///
/// ```text
/// // Keep `group = ButtonGroup::connected()` in app state.
/// let items = [ButtonGroupItem::new(96.0); 3];
/// group.view(cx, &items, |cx, slot| {
///     let i = slot.index;
///     slot.button(cx, Button::filled(labels[i]), move |state| state.choose(i))
/// })
/// ```
pub struct ButtonGroup {
    connected: bool,
    pub expanded_ratio: f32,
    pub spacing_dp: f32,
    state: RefCell<State>,
}

impl Default for ButtonGroup {
    fn default() -> Self {
        Self::new()
    }
}

impl ButtonGroup {
    /// Standard group with 12 dp gaps and 15% expansion.
    pub fn new() -> Self {
        Self {
            connected: false,
            expanded_ratio: ButtonGroupDefaults::EXPANDED_RATIO,
            spacing_dp: ButtonGroupDefaults::SPACE_BETWEEN_DP,
            state: RefCell::new(State {
                members: Vec::new(),
                overflow: None,
                spec: MotionScheme::default().fast_spatial,
                reduced: false,
            }),
        }
    }

    /// Connected group with 2 dp gaps and positional shape overrides.
    pub fn connected() -> Self {
        Self {
            connected: true,
            spacing_dp: ButtonGroupDefaults::CONNECTED_SPACE_BETWEEN_DP,
            ..Self::new()
        }
    }

    /// Nonnegative expansion fraction. Zero disables width motion.
    pub fn expanded_ratio(mut self, ratio: f32) -> Self {
        self.expanded_ratio = ratio;
        self
    }

    /// Builds every member. For custom actions bind `slot.interactions` and
    /// size the inner visual to `slot.width_dp`. The group sizes the outer box.
    pub fn view<S: 'static>(
        &self,
        cx: &mut Cx<S>,
        items: &[ButtonGroupItem],
        content: impl FnMut(&mut Cx<S>, ButtonGroupSlot<'_>) -> Result<El, RippleError>,
    ) -> Result<El, RippleError> {
        self.build(cx, items, None, None, content)
    }

    /// A named radio group with one Tab stop. The supplied index controls
    /// selection for the entire row, including activation of the current choice.
    /// Item widths and compression limits still apply.
    pub fn view_single_select<'a, S: 'static>(
        &self,
        cx: &mut Cx<S>,
        label: impl Into<String>,
        selected: usize,
        items: &[ButtonGroupItem],
        mut button: impl FnMut(usize, bool) -> ToggleButton<'a>,
        on_select: impl Fn(&mut S, usize) + 'static,
    ) -> Result<El, RippleError> {
        let on_select = Rc::new(on_select);
        let group = self.build(cx, items, None, Some(selected), |cx, slot| {
            let index = slot.index;
            let checked = index == selected;
            let select = Rc::clone(&on_select);
            let action =
                slot.toggle_button(cx, button(index, checked), move |s, _| select(s, index))?;
            Ok(action.role("radio").focus_selected(checked))
        })?;
        Ok(group.role("radiogroup").label(label.into()).focus_group())
    }

    /// Fits a prefix at rest. The overflow indicator can narrow by the final
    /// gap, down to its interactive minimum. `items[slot.index..]` is the hidden
    /// range for the caller's overflow presentation. The indicator never donates
    /// width. If it cannot fit alone, it gets the available width or no slot at zero.
    pub fn view_with_overflow<S: 'static>(
        &self,
        cx: &mut Cx<S>,
        items: &[ButtonGroupItem],
        max_width_dp: f32,
        indicator_width_dp: f32,
        content: impl FnMut(&mut Cx<S>, ButtonGroupSlot<'_>) -> Result<El, RippleError>,
        indicator: impl FnOnce(&mut Cx<S>, ButtonGroupSlot<'_>) -> Result<El, RippleError>,
    ) -> Result<El, RippleError> {
        let group = self.build(
            cx,
            items,
            Some((max_width_dp, indicator_width_dp)),
            None,
            content,
        )?;
        let state = self.state.borrow();
        let Some((indicator_action, width_dp)) = &state.overflow else {
            return Ok(group);
        };
        let slot = ButtonGroupSlot {
            index: state.members.len(),
            width_dp: *width_dp,
            shapes: None,
            checked: None,
            interactions: &indicator_action.interactions,
        };
        Ok(group.child(indicator_action.sized(indicator(cx, slot)?, *width_dp)))
    }

    /// Number of actions shown by the latest build, excluding overflow.
    pub fn visible_item_count(&self) -> usize {
        self.state.borrow().members.len()
    }

    /// Access a visible action's shared source for host-owned press cancellation.
    pub fn interactions(&self, index: usize) -> Option<ButtonInteractions> {
        self.state
            .borrow()
            .members
            .get(index)
            .map(|m| m.action.interactions.clone())
    }

    fn build<S: 'static>(
        &self,
        cx: &mut Cx<S>,
        items: &[ButtonGroupItem],
        bounds: Option<(f32, f32)>,
        selected: Option<usize>,
        mut content: impl FnMut(&mut Cx<S>, ButtonGroupSlot<'_>) -> Result<El, RippleError>,
    ) -> Result<El, RippleError> {
        if !self.expanded_ratio.is_finite() || self.expanded_ratio < 0.0 {
            return Err(RippleError::InvalidSize);
        }
        let scale = cx.env().scale;
        let minimum = MinimumInteractiveComponentSize::current(cx)
            .dp()
            .max(MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP);
        let (sizes, gap, overflow) = self.measure(items, bounds, minimum, scale)?;
        let count = sizes.len();
        let mut state = self.state.borrow_mut();
        state.spec = ThemeValues::current(cx).motion(MotionRole::FastSpatial);
        let reduced = cx.is_reduced_motion();
        state.reduced = reduced;
        state.members.resize_with(count, Member::new);
        for (member, size) in state.members.iter_mut().zip(sizes) {
            member.size = size;
            if reduced || count < 2 || self.expanded_ratio == 0.0 {
                member.receiver.poll();
                member.motion =
                    WidthMotion::rest(member.action.interactions.press_source().is_pressed());
            }
        }
        state.layout(self.expanded_ratio);
        match overflow {
            Some(width) => state.overflow.get_or_insert_default().1 = width,
            None => state.overflow = None,
        }
        drop(state);
        let state = self.state.borrow();
        let mut group = row().gap(gap).items_start().motion(Spring::NONE);
        if let Some(direction) = cx.provided::<LayoutDirection>() {
            group = group.dir(match *direction {
                LayoutDirection::Ltr => Direction::Ltr,
                LayoutDirection::Rtl => Direction::Rtl,
            });
        }
        for (index, member) in state.members.iter().enumerate() {
            let width_dp = member.width as f32 / scale;
            let checked = selected.map(|i| i == index).or(items[index].checked);
            let slot = ButtonGroupSlot {
                index,
                width_dp,
                shapes: self.connected.then(|| {
                    ButtonGroupDefaults::connected_shapes(index, count, checked.unwrap_or(false))
                }),
                checked,
                interactions: &member.action.interactions,
            };
            let mut action = content(cx, slot)?;
            if let Some(checked) = checked {
                action = action.checked(checked);
            }
            group = group.child(member.action.sized(action, width_dp));
        }
        // Building a disabled action can cancel its press after layout. Even
        // with reduced motion or identical corner shapes the row needs a poll
        // to return the borrowed width to its neighbors.
        if state.members.iter().any(|member| {
            member.motion.track.target() == 1.0
                && member.motion.release.is_none()
                && !member.action.interactions.press_source().is_pressed()
        }) {
            group = group.child(crate::motion::poll_after_build());
        }
        Ok(group)
    }

    fn measure(
        &self,
        items: &[ButtonGroupItem],
        bounds: Option<(f32, f32)>,
        minimum: f32,
        scale: f32,
    ) -> Result<(Vec<Measurement>, f32, Option<f32>), RippleError> {
        if !scale.is_finite() || scale <= 0.0 {
            return Err(RippleError::InvalidScale);
        }
        let px = |dp: f32| {
            let value = dp * scale;
            if dp >= 0.0 && value < i32::MAX as f32 {
                Ok(value.round() as i32)
            } else {
                Err(RippleError::InvalidSize)
            }
        };
        let gap = px(self.spacing_dp)?;
        let minimum = px(minimum)?.max(1);
        let mut sizes = Vec::with_capacity(items.len());
        for item in items {
            let width = px(item.width_dp)?.max(minimum);
            let limit = item.compression_limit_dp * scale;
            if !limit.is_finite() || item.compression_limit_dp < 0.0 {
                return Err(RippleError::InvalidSize);
            }
            sizes.push(Measurement {
                width,
                limit,
                floor: (width - limit.round() as i32).max(minimum),
            });
        }
        let desired = sizes.iter().map(|s| i64::from(s.width)).sum::<i64>()
            + i64::from(gap) * sizes.len().saturating_sub(1) as i64;
        let mut overflow = None;
        let mut total = desired;
        if let Some((max, indicator)) = bounds {
            let max = px(max)?;
            let indicator = px(indicator)?.max(minimum).min(max);
            if desired > i64::from(max) {
                total = i64::from(max);
                // ButtonGroupMeasurePolicy checks the member before charging
                // its following gap, then constrains the indicator to the rest.
                let mut remaining = i64::from(max);
                let reserve = i64::from(indicator).max(i64::from(minimum) + i64::from(gap));
                let mut count = 0;
                for size in &sizes {
                    if i64::from(size.width) + reserve > remaining {
                        break;
                    }
                    remaining -= i64::from(size.width) + i64::from(gap);
                    count += 1;
                }
                sizes.truncate(count);
                let indicator = indicator.min(remaining as i32);
                overflow = (indicator > 0).then_some(indicator as f32 / scale);
            }
        }
        if total > i64::from(i32::MAX) || !(total as f32 / scale).is_finite() {
            return Err(RippleError::InvalidSize);
        }
        Ok((sizes, gap as f32 / scale, overflow))
    }

    /// Poll once for the entire row, including all button indications. True
    /// requests a rebuild for changed button geometry or a new pixel width.
    pub fn poll(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        let mut state = self.state.borrow_mut();
        // A delayed touch can publish its first press in this poll, even when
        // no indication, corner or elevation change will request another frame.
        // Hidden buttons still need to cancel pending contacts and held keys.
        let mut rebuild = state.poll_buttons(tx)?;
        if !tx.window_visible() {
            return Ok(false);
        }
        let now = Duration::try_from_secs_f64(tx.t()).map_err(|_| RippleError::InvalidTime)?;
        let animate = state.members.len() > 1 && self.expanded_ratio > 0.0 && !state.reduced;
        // Stage all tracks before advancing any cursor. A failed sample can
        // retry the same batch without one neighbor moving ahead of another.
        let mut next = Vec::with_capacity(state.members.len());
        for member in &state.members {
            let (batch, cursor) = member.receiver.peek();
            let is_start = |event: &RippleInteraction| {
                matches!(
                    event,
                    RippleInteraction::Press(PressInteraction::Pressed { .. })
                )
            };
            // The snapshot includes all contacts, even after queue overflow.
            let pressed = batch.active.iter().any(is_start);
            let motion = if animate {
                member.motion.advance(
                    pressed,
                    batch.events.iter().any(is_start),
                    state.spec,
                    now,
                )?
            } else {
                WidthMotion::rest(pressed)
            };
            next.push((motion, cursor));
        }
        let mut changed = false;
        for (member, (motion, cursor)) in state.members.iter_mut().zip(next) {
            changed |= motion.progress != member.motion.progress;
            member.motion = motion;
            member.receiver.commit(cursor);
            if motion.track.running(now) {
                tx.wake_after(Duration::ZERO);
            }
        }
        if changed {
            rebuild |= state.layout(self.expanded_ratio);
        }
        Ok(rebuild)
    }

    /// Cancel presses, detach indications and discard all width trajectories.
    /// The next build assigns fresh Rune paths to every action, including overflow.
    pub fn clear(&self) {
        let mut state = self.state.borrow_mut();
        state.members.clear();
        state.overflow = None;
    }
}

/// Connected toggle buttons in a single-selection column. Retain one group
/// per column. Positions identify members until [`Self::clear`] is called.
///
/// Adjacent 48 dp targets overlap by 6 dp. The later target starts in the
/// gap between faces, including when the label wraps. Oversized rounded
/// corners are capped after sampling to fit Rune's live clips. Unsupported
/// cut or custom clips return [`RippleError::Shape`] before motion advances.
#[derive(Default)]
pub struct VerticalButtonGroup {
    members: RefCell<Vec<VerticalMember>>,
}

impl VerticalButtonGroup {
    pub fn new() -> Self {
        Self::default()
    }

    /// Supply the selected index and one builder for all choices. The group
    /// owns the positional shapes and radio semantics. The caller owns selection,
    /// labels, styles, enabled states and any optional icons.
    pub fn view<'a, S: 'static>(
        &self,
        cx: &Cx<S>,
        label: impl Into<String>,
        selected: usize,
        count: usize,
        mut button: impl FnMut(usize, bool) -> ToggleButton<'a>,
        on_select: impl Fn(&mut S, usize) + 'static,
    ) -> Result<El, RippleError> {
        let theme = ThemeValues::current(cx);
        let on_select = Rc::new(on_select);
        let mut group = col()
            .items_start()
            .h_fit()
            .motion(Spring::NONE)
            .role("radiogroup")
            .label(label.into())
            .focus_group();
        if let Some(direction) = cx.provided::<LayoutDirection>() {
            group = group.dir(match *direction {
                LayoutDirection::Ltr => Direction::Ltr,
                LayoutDirection::Rtl => Direction::Rtl,
            });
        }
        let mut members = self.members.borrow_mut();
        members.truncate(count);
        let mut needs_poll = false;
        for index in 0..count {
            let checked = selected == index;
            let mut button = button(index, checked);
            button.checked = checked;
            let shapes =
                ButtonGroupDefaults::vertical_connected_shapes(index, count, &theme.shapes);
            let mut new_member =
                (index == members.len()).then(|| VerticalMember::new(shapes.clone(), checked));
            let member = new_member.as_mut().unwrap_or_else(|| &mut members[index]);
            let enabled = button.enabled;
            let pressed = enabled && member.action.interactions.press_source().is_pressed();
            let target = vertical_target(&shapes, checked, pressed);
            let motion = if member.shapes != shapes || cx.is_reduced_motion() {
                AnimatedShape::new(target.clone())
            } else {
                member.motion.clone()
            };
            motion.sync(cx);
            needs_poll |= motion.target() != *target;
            // Retain the source geometry through interruptions. Feed a single
            // fitted frame to the shared face so fill, ripple, border and shadow
            // agree and the face does not start a second shape animation.
            let select = Rc::clone(&on_select);
            let activated = Rc::clone(&member.activated);
            let mut item = button
                .view_inner(
                    cx,
                    Some(&member.action.interactions),
                    ToggleLayout::Column {
                        frame: motion.shape(),
                        stacked: count > 1,
                    },
                    move |s, _| {
                        activated.set(Some(rune::commit_generation()));
                        select(s, index);
                    },
                )?
                .key(&member.action.key)
                .role("radio")
                .focus_selected(checked);
            // Commit reduced motion and theme changes only after the fitted
            // face and its matching indication have both been accepted.
            member.activated.set(None);
            member.checked = checked;
            member.enabled = enabled;
            member.spec = theme.motion(MotionRole::FastSpatial);
            member.shapes = shapes;
            member.motion = motion;
            if let Some(new_member) = new_member {
                members.push(new_member);
            }
            if index > 0 {
                item = item.mt(ButtonGroupDefaults::VERTICAL_SPACE_BETWEEN_DP);
            }
            group = group.child(item);
        }
        if needs_poll {
            group = group.child(crate::motion::poll_after_build());
        }
        Ok(group)
    }

    /// Poll all indications and motion. Rebuild when this returns `Ok(true)`.
    pub fn poll(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        let mut rebuild = false;
        let mut members = self.members.borrow_mut();
        let mut next = Vec::new();
        for (index, member) in members.iter().enumerate() {
            if !member.action.interactions.poll_button_input(tx) {
                continue;
            }
            let pressed = member.enabled && member.action.interactions.press_source().is_pressed();
            let target = vertical_target(&member.shapes, member.checked, pressed);
            let motion = member.motion.clone();
            let validate = |shape| {
                let (size, scale) = member.action.interactions.visual_metrics()?;
                fit_vertical_corners(shape, size, scale)
            };
            if motion.target() != *target {
                // Rune can poll after activation and before the next build. Wait
                // for the caller's new selection before leaving the press shape.
                if member.activated.get() == Some(rune::commit_generation()) {
                    tx.wake_after(Duration::ZERO);
                    continue;
                }
                // A cut treatment could otherwise fail halfway through a blend.
                validate(target)?;
                motion.animate_to_tx(target.clone(), member.spec, tx)?;
            }
            if motion.poll(tx)? {
                validate(&motion.shape())?;
                rebuild = true;
            }
            next.push((index, motion));
        }
        if tx.window_visible() {
            for member in members.iter() {
                rebuild |= member.action.interactions.poll_button_feedback(tx)?;
            }
        }
        for (index, motion) in next {
            members[index].motion = motion;
        }
        Ok(rebuild)
    }

    /// Cancel feedback before removing, reordering or replacing choices. The
    /// next build gives each choice a fresh Rune key to isolate held presses.
    pub fn clear(&self) {
        self.members.borrow_mut().clear();
    }
}

struct VerticalMember {
    action: RetainedAction,
    activated: Rc<Cell<Option<u64>>>,
    shapes: ToggleButtonShapes,
    checked: bool,
    enabled: bool,
    spec: MotionSpec,
    motion: AnimatedShape,
}

impl VerticalMember {
    fn new(shapes: ToggleButtonShapes, checked: bool) -> Self {
        let initial = vertical_target(&shapes, checked, false);
        Self {
            action: RetainedAction::default(),
            activated: Rc::default(),
            motion: AnimatedShape::new(initial.clone()),
            shapes,
            checked,
            enabled: true,
            spec: MotionScheme::default().fast_spatial,
        }
    }
}

fn vertical_target(shapes: &ToggleButtonShapes, checked: bool, pressed: bool) -> &Shape {
    if pressed {
        &shapes.pressed_shape
    } else if checked {
        &shapes.checked_shape
    } else {
        &shapes.shape
    }
}

// A 100% end paired with an 8 dp inner corner exceeds Rune's native limit.
// Keep Material's pair fitting (including its effect on the opposite corner),
// then cap only the oversized radii. Re-evaluate against the measured size.
pub(super) fn fit_vertical_corners(
    shape: &Shape,
    size: [f32; 2],
    scale: f32,
) -> Result<Shape, RippleError> {
    if !scale.is_finite() || scale <= 0.0 || !scale.recip().is_finite() {
        return Err(RippleError::InvalidScale);
    }
    let fitted = if let Shape::CornerBased(corners) = shape
        && corners.treatment == CornerTreatment::Rounded
    {
        let half = size[0].min(size[1]) * 0.5;
        let mut radii = corners
            .resolved_corners(size, LayoutDirection::Ltr)
            .map_err(RippleError::Shape)?
            .map(|r| r.min(half));
        // Rune packs mixed clip radii in device pixels. Uniform clips retain
        // float precision. Keep fill, border and shadow within the same limit.
        if radii != [radii[0]; 4] {
            radii = radii.map(|r| r.min(254.0 / scale));
        }
        Shape::CornerBased(CornerBasedShape {
            corners: radii.map(CornerSize::Dp),
            treatment: CornerTreatment::Rounded,
        })
    } else {
        shape.clone()
    };
    fitted
        .rune_element_corners(size)
        .map_err(RippleError::Shape)?;
    Ok(fitted)
}

// Rune dispatches release to the current handler at the down path. Keep the
// same path for the lifetime of a slot, even as its width or selection changes,
// but never give that path to a replacement in this or another group.
struct RetainedAction {
    key: String,
    interactions: ButtonInteractions,
}

impl Default for RetainedAction {
    fn default() -> Self {
        static NEXT_SLOT: AtomicU64 = AtomicU64::new(0);
        let id = NEXT_SLOT
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .expect("button group slot keys exhausted");
        Self {
            key: format!("button-group-slot-{id}"),
            interactions: ButtonInteractions::new(),
        }
    }
}

impl RetainedAction {
    fn sized(&self, action: El, width: f32) -> El {
        let action = action.w(width).min_w(width).max_w(width);
        if action.key_ref().is_some() {
            row().key(&self.key).items_start().child(action)
        } else {
            action.key(&self.key)
        }
    }
}

impl Drop for RetainedAction {
    fn drop(&mut self) {
        self.interactions.clear();
    }
}

struct State {
    members: Vec<Member>,
    overflow: Option<(RetainedAction, f32)>,
    spec: MotionSpec,
    reduced: bool,
}

impl State {
    fn poll_buttons(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        let mut rebuild = false;
        for member in &self.members {
            rebuild |= member.action.interactions.poll_button(tx)?;
        }
        if let Some((indicator, _)) = &self.overflow {
            rebuild |= indicator.interactions.poll_button(tx)?;
        }
        Ok(rebuild)
    }

    // Use integer transfers in logical order, as in ButtonGroupMeasurePolicy.
    // Two simultaneous requests share the same donor's compression budget.
    fn layout(&mut self, ratio: f32) -> bool {
        let members = &mut self.members;
        let mut widths: Vec<_> = members.iter().map(|m| m.size.width).collect();
        if members.len() > 1 && ratio > 0.0 {
            for (i, member) in members.iter().enumerate() {
                let progress = member.motion.progress;
                if progress == 0.0 {
                    continue;
                }
                let first = i.saturating_sub(1);
                let last = (i + 1).min(members.len() - 1);
                let neighbors = (last - first) as i32;
                let mut share = ratio * widths[i] as f32 / neighbors as f32;
                for j in [first, last] {
                    if j != i {
                        share = share.min(members[j].size.limit);
                    }
                }
                // Kotlin roundToInt rounds negative half pixels toward +infinity.
                let request = (f64::from(progress * share) + 0.5).floor() as i32;
                // On a negative rebound this member donates to its neighbors.
                // Split its remaining budget equally before transferring pixels.
                let rebound = member.size.available(widths[i]) / neighbors;
                for j in [first, last] {
                    if j == i {
                        continue;
                    }
                    let growth = request.clamp(-rebound, members[j].size.available(widths[j]));
                    widths[j] -= growth;
                    widths[i] += growth;
                }
            }
        }
        let mut changed = false;
        for (member, width) in members.iter_mut().zip(widths) {
            changed |= member.width != width;
            member.width = width;
        }
        changed
    }
}

#[derive(Clone, Copy, Default)]
struct Measurement {
    width: i32,
    limit: f32,
    floor: i32,
}

impl Measurement {
    fn available(self, width: i32) -> i32 {
        (width - self.floor).min(self.limit.round() as i32)
    }
}

struct Member {
    action: RetainedAction,
    receiver: PressInteractionReceiver,
    motion: WidthMotion,
    size: Measurement,
    width: i32,
}

impl Member {
    fn new() -> Self {
        let action = RetainedAction::default();
        Self {
            receiver: action.interactions.press_source().subscribe(),
            action,
            motion: WidthMotion::rest(false),
            size: Measurement::default(),
            width: 0,
        }
    }
}

#[derive(Clone, Copy)]
struct WidthMotion {
    track: ScalarMotion,
    progress: f32,
    release: Option<Duration>,
}

impl WidthMotion {
    fn rest(pressed: bool) -> Self {
        let progress = if pressed { 1.0 } else { 0.0 };
        Self {
            track: ScalarMotion::Rest(progress),
            progress,
            release: None,
        }
    }

    fn advance(
        mut self,
        pressed: bool,
        started: bool,
        spec: MotionSpec,
        now: Duration,
    ) -> Result<Self, RippleError> {
        if pressed || started {
            self.release = None;
            if self.track.target() != 1.0 {
                self.track = self.track.retarget(1.0, spec, now, false)?;
            }
        }
        // A press and its terminal can arrive in the same poll. Finish the
        // first 75% of expansion before reversing, with AndroidX's 1 s bound.
        if !pressed && self.track.target() == 1.0 {
            let released = *self.release.get_or_insert(now);
            if self.track.sample(now)?.0 > 0.75
                || now.saturating_sub(released) >= Duration::from_secs(1)
            {
                self.track = self.track.retarget(0.0, spec, now, false)?;
                self.release = None;
            }
        }
        self.progress = self.track.sample(now)?.0;
        if !self.track.running(now) {
            self.track = ScalarMotion::Rest(self.track.target());
        }
        Ok(self)
    }
}
