// Copyright 2024 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Width, scale and opacity from Material3 1.6.0-alpha03 `FloatingActionButton.kt`.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use rune::text::{RichLayoutOptions, measure_with};
use rune::{Cx, Direction, El, LineHeightMode, Spring, Tx, el};

use super::{FabStyle, button_direction};
use crate::interaction::RippleError;
use crate::motion::{MotionRole, MotionSpec, ScalarMotion, wake_frame};
use crate::shape::LayoutDirection;
use crate::theme::{TextStyleScope, ThemeValues};

// Both transitions animate normalized progress. Keep separate trajectories so an
// early alpha completion never discards width/scale velocity on reversal.
#[derive(Clone, Copy)]
struct Motion {
    target: f32,
    specs: [MotionSpec; 2],
    active_specs: [MotionSpec; 2],
    lanes: [ScalarMotion; 2],
    values: [f32; 2],
}

impl Motion {
    fn needs_retarget(&self, i: usize) -> bool {
        self.lanes[i].target() != self.target
            || (!matches!(self.lanes[i], ScalarMotion::Rest(_))
                && self.active_specs[i] != self.specs[i])
    }

    fn pending(self) -> bool {
        self.needs_retarget(0) || self.needs_retarget(1)
    }

    fn collapsed(self) -> bool {
        self.target == 0.0
            && matches!(
                self.lanes,
                [ScalarMotion::Rest(0.0), ScalarMotion::Rest(0.0)]
            )
    }
}

impl FabStyle {
    pub(super) fn motion_pending(&self) -> bool {
        self.expansion
            .as_ref()
            .is_some_and(|expansion| expansion.0.pending())
    }
}

struct State {
    key: Rc<str>,
    motion: Cell<Option<Motion>>,
    // Validate the projected size as well as normalized progress. A finite
    // curve sample can overflow when scaled to a large measured width.
    range: Cell<[f32; 2]>,
}

impl State {
    fn new() -> Rc<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        Rc::new(Self {
            key: format!("material-fab-motion-{id}").into(),
            motion: Cell::new(None),
            range: Cell::new([0.0, 1.0]),
        })
    }

    fn pending(&self) -> bool {
        self.motion.get().is_some_and(Motion::pending)
    }

    fn sync<S: 'static>(
        &self,
        cx: &Cx<S>,
        show: bool,
        overrides: [Option<MotionSpec>; 2],
    ) -> Motion {
        let theme = ThemeValues::current(cx);
        let target = if show { 1.0 } else { 0.0 };
        let specs = [
            overrides[0].unwrap_or_else(|| theme.motion(MotionRole::FastSpatial)),
            overrides[1].unwrap_or_else(|| theme.motion(MotionRole::FastEffects)),
        ];
        let motion = match self.motion.get() {
            Some(previous) if !cx.is_reduced_motion() => Motion {
                target,
                specs,
                ..previous
            },
            _ => Motion {
                target,
                specs,
                active_specs: specs,
                lanes: [ScalarMotion::Rest(target); 2],
                values: [target; 2],
            },
        };
        self.motion.set(Some(motion));
        motion
    }

    fn poll(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        let Some(mut motion) = self.motion.get().filter(|_| tx.window_visible()) else {
            return Ok(false);
        };
        if !motion.pending()
            && motion
                .lanes
                .iter()
                .all(|v| matches!(v, ScalarMotion::Rest(_)))
        {
            return Ok(false);
        }
        let now = Duration::try_from_secs_f64(tx.t()).map_err(|_| RippleError::InvalidTime)?;
        let previous = motion;
        let mut running = false;
        for (i, lane) in motion.lanes.iter_mut().enumerate() {
            if previous.needs_retarget(i) {
                // ScalarMotion::retarget keeps a trajectory with the same goal.
                // A changed spec must also restart from its current sample.
                let (from, velocity) = lane.sample(now)?;
                *lane = ScalarMotion::start(
                    from,
                    motion.target,
                    velocity,
                    motion.specs[i],
                    now,
                    false,
                )?;
                motion.active_specs[i] = motion.specs[i];
            }
            motion.values[i] = lane.sample(now)?.0;
            if lane.running(now) {
                running = true;
            } else {
                *lane = ScalarMotion::Rest(motion.target);
            }
        }
        if !lerp(self.range.get(), motion.values[0]).is_finite() {
            return Err(RippleError::UnrepresentableSample);
        }
        // Publish only after both samples and velocities have been validated.
        self.motion.set(Some(motion));
        if running {
            wake_frame(tx);
        }
        // A final all-zero sample may still need to remove the label row.
        Ok(previous.values != motion.values || previous.collapsed() != motion.collapsed())
    }
}

fn lerp([from, to]: [f32; 2], progress: f32) -> f32 {
    from * (1.0 - progress) + to * progress
}

/// Retained expansion of one text-and-icon extended FAB. Clones share state.
/// The first build and every reduced-motion build use the requested endpoint.
#[derive(Clone)]
pub struct ExtendedFloatingActionButtonExpansion(Rc<State>);

impl Default for ExtendedFloatingActionButtonExpansion {
    fn default() -> Self {
        Self::new()
    }
}

impl ExtendedFloatingActionButtonExpansion {
    pub fn new() -> Self {
        Self(State::new())
    }

    /// Advance measured width and label opacity. Rebuild when this returns true.
    pub fn poll(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        self.0.poll(tx)
    }

    /// Stop motion on removal. The next build initializes from its own `expanded` value.
    pub fn clear(&self) {
        self.0.motion.set(None);
    }

    pub(super) fn icon(&self, icon: El) -> El {
        // Measure the caller's slot without replacing its own key.
        el().key(self.0.key.as_ref()).w_fit().child(icon)
    }

    pub(super) fn row<S: 'static>(
        &self,
        cx: &Cx<S>,
        style: &FabStyle,
        expanded: bool,
        row: El,
        text: &str,
        label: El,
    ) -> El {
        let motion = self.0.sync(cx, expanded, [None; 2]);
        let size = style.size;
        let minimum = size.minimum_width_dp();
        let available = style.available_width_dp.unwrap_or(f32::INFINITY);
        // Even a path-filled face needs a rectangular reveal clip. AndroidX
        // places the measured row at physical (0, 0); its children still use
        // the inherited layout direction.
        let viewport = el()
            .shrink()
            .justify_start()
            .clip_rounded(0.0)
            .motion(Spring::NONE);
        let row = row.unmirrored();
        if motion.collapsed() {
            let width = minimum.min(available);
            return viewport.w(width).child(row.w(width));
        }

        // Rune has no public max-intrinsic-width pass over an arbitrary El.
        // Measure unwrapped text with the exact style used by button_label and
        // read only the icon slot, never a width affected by the animation.
        let scale = cx.env().scale;
        let role = style.text_style(&ThemeValues::current(cx));
        let font = TextStyleScope::current(cx)
            .merge(role.as_override())
            .resolve_scaled_font(role.font, cx.system_text_scale(), scale);
        let icon = cx
            .layout_with(&self.0.key, |rect| rect[2])
            .filter(|w| w.is_finite() && *w >= 0.0)
            .unwrap_or(size.icon_size_dp());
        let direction = match button_direction(cx) {
            LayoutDirection::Ltr => Direction::Ltr,
            LayoutDirection::Rtl => Direction::Rtl,
        };
        let options = RichLayoutOptions::new()
            .line_height_mode(LineHeightMode::Absolute)
            .direction(Direction::of(text).unwrap_or(direction))
            .wrap_anywhere();
        let text_width = font.map_or(0.0, |font| measure_with(text, &[], font, None, options).0);
        let [progress, alpha] = motion.values;
        let start = (minimum * scale).round();
        // Rune lays out fractional padding in points. Round the whole row up
        // so fractional scaling cannot push the last glyph onto a new line.
        let natural =
            2.0 * size.horizontal_padding_dp() + icon + size.icon_label_space_dp() + text_width;
        let end = (natural * scale).ceil().max(start);
        let full = end / scale;
        // Compose's integer lerp multiplies in double precision before
        // rounding the displacement. Preserve the spatial spring's overshoot.
        let delta = f64::from(end - start) * f64::from(progress);
        let width = (start + (delta + 0.5).floor() as f32) / scale;
        let line = row.child(label.layer_opacity(alpha.clamp(0.0, 1.0)));
        if !width.is_finite() || !full.is_finite() {
            return viewport.child(line.shrink());
        }
        self.0.range.set([start, end]);
        // Only the viewport follows progress. Rune doesn't expose the parent's
        // incoming max width here, so use the caller's allocation for wrapping.
        // The outer target reserves 48 dp even when the spring dips below it.
        viewport
            .w(width.clamp(0.0, available))
            .child(line.w(full.min(available)))
    }
}
