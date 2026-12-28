// Copyright 2022 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Inside-label and container transitions from Material3 `internal/TextFieldImpl.kt`.

use std::cell::RefCell;
use std::time::Duration;

use rune::{Color, Cx, Tx};

use crate::motion::{ColorLane, MotionError, MotionRole, MotionSpec, ScalarMotion, wake_frame};
use crate::theme::ThemeValues;

use super::{OutlinedTextFieldDefaults, TextFieldPalette};

/// Retain one per mounted field for interruptible label, affix, hint and border motion.
/// The editor model separately owns focus, selection and the value.
#[derive(Default)]
pub struct TextFieldMotion(RefCell<Option<Transition>>);

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Frame {
    pub label: f32,
    pub affix: f32,
    pub placeholder: f32,
    pub thickness: f32,
    pub container: Color,
    pub border: Color,
    pub label_color: Color,
}

impl Frame {
    pub fn target(
        palette: TextFieldPalette,
        outlined: bool,
        focused: bool,
        empty: bool,
        expandable: bool,
    ) -> Self {
        let minimized = focused || !empty || !expandable;
        Self {
            label: f32::from(minimized),
            affix: f32::from(minimized),
            placeholder: f32::from(focused || (empty && !expandable)),
            thickness: if !outlined {
                0.0
            } else if focused {
                OutlinedTextFieldDefaults::FOCUSED_BORDER_DP
            } else {
                OutlinedTextFieldDefaults::UNFOCUSED_BORDER_DP
            },
            container: palette.container,
            border: palette.border,
            label_color: palette.label,
        }
    }

    fn colors(self) -> [Color; 3] {
        [self.container, self.border, self.label_color]
    }

    fn scalars(self) -> [f32; 4] {
        [self.label, self.affix, self.placeholder, self.thickness]
    }
}

struct Transition {
    frame: Frame,
    target: Frame,
    colors: [ColorLane; 3],
    scalars: [ScalarMotion; 4],
    spatial: MotionSpec,
    fast: MotionSpec,
    slow: MotionSpec,
    running: bool,
}

impl TextFieldMotion {
    /// Forget the previous field's targets when removing or replacing it.
    pub fn clear(&self) {
        self.0.replace(None);
    }

    pub(super) fn sync<S: 'static>(
        &self,
        cx: &Cx<S>,
        theme: &ThemeValues,
        target: Frame,
        enabled: bool,
    ) -> Result<(Frame, bool), MotionError> {
        let spatial = theme.motion(MotionRole::FastSpatial);
        let fast = theme.motion(MotionRole::FastEffects);
        let slow = theme.motion(MotionRole::SlowEffects);
        for spec in [spatial, fast, slow] {
            spec.validate()?;
        }
        let mut state = self.0.borrow_mut();
        if cx.is_reduced_motion() {
            *state = None;
        }
        let motion = state.get_or_insert_with(|| Transition {
            frame: target,
            target,
            colors: target.colors().map(ColorLane::rest),
            scalars: target.scalars().map(ScalarMotion::Rest),
            spatial,
            fast,
            slow,
            running: false,
        });
        motion.spatial = spatial;
        motion.fast = fast;
        motion.slow = slow;
        if !enabled {
            // Disabled borders snap even when the container is still changing color.
            motion.scalars[3] = ScalarMotion::Rest(target.thickness);
            motion.colors[1] = ColorLane::rest(target.border);
            motion.frame.thickness = target.thickness;
            motion.frame.border = target.border;
        }
        let changed = motion.target != target;
        motion.target = target;
        motion.running |= changed;
        Ok((motion.frame, changed))
    }

    /// Return the rebuild flag from the app poll hook. No wakes after settling.
    pub fn poll(&self, tx: &mut Tx) -> Result<bool, MotionError> {
        let mut state = self.0.borrow_mut();
        let Some(motion) = state.as_mut().filter(|m| m.running) else {
            return Ok(false);
        };
        let now = Duration::try_from_secs_f64(tx.t()).map_err(|_| MotionError::InvalidTime)?;
        // Stage every lane on the same scaled tick, including interrupted springs.
        let mut scalars = motion.scalars;
        let mut colors = motion.colors.clone();
        let mut values = motion.target.scalars();
        let mut inks = motion.target.colors();
        let mut running = false;
        for (index, (lane, value)) in scalars.iter_mut().zip(&mut values).enumerate() {
            let spec = match index {
                0 | 3 => motion.spatial,
                2 if *value > lane.target() => motion.slow,
                _ => motion.fast,
            };
            *lane = lane.retarget(*value, spec, now, false)?;
            if lane.running(now) {
                *value = lane.sample(now)?.0;
                running = true;
            } else {
                *lane = ScalarMotion::Rest(*value);
            }
        }
        for (lane, ink) in colors.iter_mut().zip(&mut inks) {
            *ink = lane.advance(*ink, motion.fast, now, false)?;
            running |= lane.needs_frame();
        }
        let frame = Frame {
            label: values[0].clamp(0.0, 1.0),
            affix: values[1].clamp(0.0, 1.0),
            placeholder: values[2].clamp(0.0, 1.0),
            thickness: values[3].max(0.0),
            container: inks[0],
            border: inks[1],
            label_color: inks[2],
        };
        let changed = frame != motion.frame;
        motion.frame = frame;
        motion.scalars = scalars;
        motion.colors = colors;
        motion.running = running;
        if running {
            wake_frame(tx);
        }
        Ok(changed)
    }
}
