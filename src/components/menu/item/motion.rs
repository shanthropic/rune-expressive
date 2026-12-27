// Copyright 2022 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Selection transitions in the shared `DropdownMenuItemContent` overload.

use std::time::Duration;

use rune::{Color, Cx, Tx};

use super::{MenuDefaults, MenuItemPalette, MenuItemShapes, Slots};
use crate::interaction::RippleError;
use crate::motion::{ColorLane, MotionRole, MotionSpec, ScalarMotion};
use crate::shape::{AnimatedShape, Shape};
use crate::theme::ThemeValues;

pub(super) struct ItemMotion {
    pub shape: AnimatedShape,
    pub container: Color,
    pub leading: Leading,
    selected: bool,
    shapes: MenuItemShapes,
    target_color: Color,
    color: ColorLane,
    spatial: MotionSpec,
    effects: MotionSpec,
    size: [f32; 2],
    scale: f32,
    last_frame: Duration,
    pending_frame: bool,
}

#[derive(Clone, Copy)]
pub(super) struct Leading {
    pub width: f32,
    pub alpha: f32,
    reveal: Option<Reveal>,
}

#[derive(Clone, Copy)]
struct Reveal {
    width: ScalarMotion,
    alpha: ScalarMotion,
}

impl Leading {
    // Measurement and layout must use the same presented sample, including
    // the frame before poll retargets a reveal or reverses its direction.
    pub(super) fn sync<S: 'static>(
        cx: &Cx<S>,
        previous: Option<&ItemMotion>,
        slots: &Slots,
        selected: bool,
    ) -> Self {
        let size = MenuDefaults::LEADING_ICON_SIZE_DP;
        if slots.leading.is_some() || slots.selected_leading.is_none() {
            return Self {
                width: if slots.leading.is_some() { size } else { 0.0 },
                alpha: 1.0,
                reveal: None,
            };
        }
        if let Some(old) = previous
            && old.leading.reveal.is_some()
            && !cx.is_reduced_motion()
        {
            return old.leading;
        }
        let alpha = f32::from(selected);
        let width = alpha * size;
        Self {
            width,
            alpha,
            reveal: Some(Reveal {
                width: ScalarMotion::Rest(width),
                alpha: ScalarMotion::Rest(alpha),
            }),
        }
    }
}

fn target_shape(shapes: &MenuItemShapes, selected: bool) -> &Shape {
    if selected {
        &shapes.selected_shape
    } else {
        &shapes.shape
    }
}

impl ItemMotion {
    pub(super) fn sync<S: 'static>(
        cx: &Cx<S>,
        previous: Option<&Self>,
        shapes: MenuItemShapes,
        selected: bool,
        slots: &Slots,
        palette: MenuItemPalette,
        size: [f32; 2],
    ) -> Result<Self, RippleError> {
        let scale = cx.env().scale;
        if !(scale * MenuDefaults::LEADING_ICON_SIZE_DP).is_finite()
            || scale <= 0.0
            || !scale.recip().is_finite()
        {
            return Err(RippleError::InvalidScale);
        }
        let has_leading = slots.leading.is_some() || slots.selected_leading.is_some();
        for color in [
            Some(palette.container),
            Some(palette.text),
            has_leading.then_some(palette.leading_icon),
            slots.trailing.is_some().then_some(palette.trailing_content),
        ]
        .into_iter()
        .flatten()
        {
            if ![color.r, color.g, color.b, color.a]
                .into_iter()
                .all(f32::is_finite)
            {
                return Err(RippleError::InvalidColor);
            }
        }
        let theme = ThemeValues::current(cx);
        let spatial = theme.motion(MotionRole::FastSpatial);
        let effects = theme.motion(MotionRole::FastEffects);
        spatial.validate()?;
        effects.validate()?;
        let retained = previous.filter(|_| !cx.is_reduced_motion());
        // The shape animation is keyed by both endpoints. The color and
        // AnimatedVisibility transitions have independent lifetimes.
        let target = target_shape(&shapes, selected);
        target
            .rune_element_corners(size)
            .map_err(RippleError::Shape)?;
        let shape = retained
            .filter(|old| {
                old.shapes == shapes
                    && matches!(
                        (&shapes.shape, &shapes.selected_shape),
                        (Shape::CornerBased(_), Shape::CornerBased(_))
                    )
            })
            .map_or_else(
                || AnimatedShape::new(target.clone()),
                |old| old.shape.clone(),
            );
        shape.sync(cx);
        // Only the container uses animateColorAsState. Individual slot tints
        // switch with selection and enabled state in the composition locals.
        Ok(Self {
            shape,
            container: retained.map_or(palette.container, |old| old.container),
            leading: Leading::sync(cx, previous, slots, selected),
            selected,
            shapes,
            target_color: palette.container,
            color: retained.map_or_else(
                || ColorLane::rest(palette.container),
                |old| old.color.clone(),
            ),
            spatial,
            effects,
            size,
            scale,
            last_frame: retained.map_or(Duration::ZERO, |old| old.last_frame),
            pending_frame: retained.is_some_and(|old| old.pending_frame),
        })
    }

    pub(super) fn needs_retarget(&self) -> bool {
        self.shape.target() != *target_shape(&self.shapes, self.selected)
            || self.color.target() != self.target_color
            || self
                .leading
                .reveal
                .is_some_and(|r| (r.alpha.target() == 1.0) != self.selected)
    }

    pub(super) fn poll(&mut self, tx: &mut Tx) -> Result<bool, RippleError> {
        if !self.pending_frame && !self.needs_retarget() {
            return Ok(false);
        }
        let now = Duration::try_from_secs_f64(tx.t()).map_err(|_| RippleError::InvalidTime)?;
        // Stage every lane on the same clock and validate the new clip before
        // publishing anything or scheduling another frame.
        let shape = self.shape.clone();
        let target = target_shape(&self.shapes, self.selected);
        if shape.target() != *target {
            shape.animate_to(target.clone(), self.spatial, now)?;
        }
        shape
            .sample(now)?
            .rune_element_corners(self.size)
            .map_err(RippleError::Shape)?;
        let mut color = self.color.clone();
        let container =
            color.advance_as_state(self.target_color, self.effects, now, self.last_frame)?;
        let mut running = color.needs_frame();
        let mut leading = self.leading;
        if let Some(reveal) = &mut leading.reveal {
            let visible = f32::from(self.selected);
            // Compose animates an IntSize. Keep subpixel velocity across a
            // reversal, round the presented width and settle within one pixel.
            reveal.width = reveal.width.retarget_with_threshold(
                visible * MenuDefaults::LEADING_ICON_SIZE_DP,
                self.spatial,
                now,
                false,
                self.scale.recip(),
            )?;
            reveal.alpha = reveal.alpha.retarget(visible, self.effects, now, false)?;
            leading.width = if reveal.width.running(now) {
                let pixels = (reveal.width.sample(now)?.0 * self.scale).round();
                let dp = pixels.max(0.0) / self.scale;
                if !pixels.is_finite() || !dp.is_finite() {
                    return Err(RippleError::UnrepresentableSample);
                }
                dp
            } else {
                // At rest use the same logical width as intrinsic measurement;
                // Rune snaps it once, along with the adjacent text.
                reveal.width.target()
            };
            leading.alpha = reveal.alpha.sample(now)?.0.clamp(0.0, 1.0);
            running |= reveal.width.running(now) || reveal.alpha.running(now);
        }
        let changed = shape.poll(tx)?
            || self.container != container
            || self.leading.width != leading.width
            || self.leading.alpha != leading.alpha;
        self.pending_frame = running || shape.is_running(now);
        self.shape = shape;
        self.color = color;
        self.container = container;
        self.leading = leading;
        self.last_frame = now;
        if running {
            tx.wake_after(Duration::ZERO);
        }
        Ok(changed)
    }
}
