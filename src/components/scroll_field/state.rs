// Copyright 2026 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Center-snapped pager, per-page selection motion and input arbitration.

mod input;

use std::cell::{Cell, RefCell};
use std::ops::RangeInclusive;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use rune::{Cx, El, Tx, WakeKey};

use super::fling::Motion;
use super::{
    LAST_PAGE, PAGE_COUNT, ScrollField, ScrollFieldDefaults as D, ScrollFieldFlingBehavior,
};
use crate::interaction::{
    Indication, IndicationBinding, PressInteractionSource, RippleError, RippleLayout,
    RippleParameters,
};
use crate::motion::{MotionSpec, ScalarMotion, poll_after_build, wake_frame};
use crate::shape::LayoutDirection;
use crate::theme::ThemeValues;

/// Create once and retain in app state. See [`ScrollFieldState::new`].
pub fn remember_scroll_field_state(item_count: usize, index: usize) -> ScrollFieldState {
    ScrollFieldState::new(item_count, index)
}

/// Selection and motion shared by clones of a single wheel. Read the selected
/// option after polling to propagate changes to another input or app model.
#[derive(Clone)]
pub struct ScrollFieldState(Rc<Inner>);

struct Inner {
    count: i32,
    pager: Cell<Pager>,
    config: Cell<Option<Config>>,
    selection: RefCell<Selections>,
    source: PressInteractionSource,
    indication: IndicationBinding,
    generation: Cell<u64>,
    wheel_wake: WakeKey,
}

#[derive(Clone, Copy)]
pub(super) struct Config {
    pub(super) scale: f32,
    pub(super) pitch_px: f32,
    pub(super) reduced: bool,
    pub(super) fling: ScrollFieldFlingBehavior,
    enabled: bool,
    height: f32,
    selection: MotionSpec,
}

impl Config {
    pub(super) fn new<S: 'static>(
        cx: &Cx<S>,
        field: &ScrollField<'_>,
        theme: &ThemeValues,
    ) -> Result<Self, RippleError> {
        let scale = cx.env().scale;
        if !scale.is_finite() || scale <= 0.0 || !scale.recip().is_finite() {
            return Err(RippleError::InvalidScale);
        }
        let [w, height] = field.size;
        let pitch_px = (field.item_height * scale).round();
        if ![w, height, field.item_height]
            .into_iter()
            .all(|v| (v * scale).is_finite() && v > 0.0)
            || pitch_px < 1.0
            || !(pitch_px * PAGE_COUNT as f32).is_finite()
            || !(pitch_px / scale + height).is_finite()
        {
            return Err(RippleError::InvalidSize);
        }
        let selection = field
            .selection
            .unwrap_or_else(|| D::selection_animation_spec(theme));
        selection.validate()?;
        field.fling.validate()?;
        Ok(Self {
            scale,
            pitch_px,
            reduced: cx.is_reduced_motion(),
            fling: field.fling,
            enabled: field.enabled,
            height,
            selection,
        })
    }

    pub(super) fn pitch(self) -> f32 {
        self.pitch_px / self.scale
    }
}

#[derive(Clone, Copy)]
pub(super) struct Pager {
    // Retain fractional pages in f64. At the initial page a single f32 ULP
    // would already be a substantial fraction of a device pixel.
    pub(super) position: f64,
    pub(super) target: i32,
    pub(super) motion: Motion,
    gesture: Gesture,
    dirty: bool,
}

#[derive(Clone, Copy)]
enum Gesture {
    Idle,
    Pending,
    Dragging { id: u64, last: f32 },
}

impl Pager {
    pub(super) fn current(self) -> i32 {
        self.position.round() as i32
    }

    fn scrolling(self) -> bool {
        !matches!(self.motion, Motion::Idle) || matches!(self.gesture, Gesture::Dragging { .. })
    }

    pub(super) fn settle(&mut self, page: i32) {
        self.position = page as f64;
        self.target = page;
        self.motion = Motion::Idle;
    }

    fn cancel_drag(&mut self, source: &PressInteractionSource) {
        if let Gesture::Dragging { id, .. } = self.gesture {
            source.drag_cancel(id);
        }
        self.gesture = Gesture::Idle;
    }

    fn move_by(&mut self, pages: f64) {
        self.position = (self.position + pages).clamp(0.0, LAST_PAGE as f64);
        self.target = self.current();
    }

    pub(super) fn visible(self, config: Config) -> RangeInclusive<i32> {
        let half = f64::from(config.height) / (2.0 * f64::from(config.pitch()));
        let first = (self.position - half + 0.5).floor() as i32;
        let last = (self.position + half - 0.5).ceil() as i32;
        first.max(0)..=last.min(LAST_PAGE)
    }

    pub(super) fn slot_top(self, page: i32, config: Config) -> f32 {
        let delta = (page as f64 - self.position - 0.5) as f32;
        (config.height * config.scale * 0.5 + delta * config.pitch_px).round() / config.scale
    }
}

#[derive(Clone, Copy)]
struct Selection {
    page: i32,
    fraction: f32,
    motion: ScalarMotion,
}

// Retain the scratch storage too: a poll can fail midway through sampling.
#[derive(Default)]
struct Selections {
    items: Vec<Selection>,
    scratch: Vec<Selection>,
}

impl Selection {
    fn new(page: i32, fraction: f32) -> Self {
        Self {
            page,
            fraction,
            motion: ScalarMotion::Rest(fraction),
        }
    }
}

impl ScrollFieldState {
    /// Clamps the initial index to the available options. The pager starts on
    /// an aligned cycle near its midpoint and wraps via page modulo item count.
    /// Scrolling stops at either end of the 100,000 virtual pages. With 100,000
    /// items there is only one cycle, so the field cannot wrap.
    /// Panics unless `item_count` fits in the 1..=100,000 virtual page range.
    pub fn new(item_count: usize, index: usize) -> Self {
        assert!(
            (1..=PAGE_COUNT as usize).contains(&item_count),
            "a scroll field needs 1..=100000 items"
        );
        static NEXT: AtomicU64 = AtomicU64::new(0x5346_4C44_0000_0001);
        let count = item_count as i32;
        let middle = PAGE_COUNT / 2;
        let page = middle - middle % count + index.min(item_count - 1) as i32;
        Self(Rc::new(Inner {
            count,
            pager: Cell::new(Pager {
                position: page as f64,
                target: page,
                motion: Motion::Idle,
                gesture: Gesture::Idle,
                dirty: false,
            }),
            config: Cell::new(None),
            selection: RefCell::default(),
            source: PressInteractionSource::new(),
            indication: IndicationBinding::new(),
            generation: Cell::new(0),
            wheel_wake: WakeKey::new(NEXT.fetch_add(1, Ordering::Relaxed)),
        }))
    }

    pub fn item_count(&self) -> usize {
        self.0.count as usize
    }

    pub(super) fn option(&self, page: i32) -> usize {
        (page % self.0.count) as usize
    }

    /// The option nearest the center, including during a drag or animation.
    pub fn selected_option(&self) -> usize {
        self.option(self.0.pager.get().current())
    }

    /// Destination of the current scroll. Repeated arrow keys step from here.
    pub fn target_option(&self) -> usize {
        self.option(self.0.pager.get().target)
    }

    pub fn is_scroll_in_progress(&self) -> bool {
        self.0.pager.get().scrolling()
    }

    /// Observe or drive the field's retained indication. Item clicks have no
    /// press ripple. Focus and drag interactions belong to the field.
    pub fn interaction_source(&self) -> &PressInteractionSource {
        &self.0.source
    }

    fn page_for(&self, option: usize) -> i32 {
        let page = self.0.pager.get().current();
        let cycle = page - page % self.0.count;
        let requested = cycle + option.min(self.item_count() - 1) as i32;
        // The last virtual cycle can be incomplete.
        if requested > LAST_PAGE {
            requested - self.0.count
        } else {
            requested
        }
    }

    /// Immediately center an option and interrupt any ongoing gesture or scroll.
    pub fn scroll_to_option(&self, option: usize) {
        let mut pager = self.0.pager.get();
        let page = self.page_for(option);
        if !pager.scrolling()
            && pager.position == page as f64
            && matches!(pager.gesture, Gesture::Idle)
        {
            return;
        }
        pager.cancel_drag(&self.0.source);
        pager.settle(page);
        pager.dirty = true;
        self.0.pager.set(pager);
    }

    pub fn set_selected_option(&self, option: usize) {
        self.scroll_to_option(option);
    }

    /// Mirror an external value without interrupting a scroll on a matching
    /// update. Copy `selected_option()` back to the model after each poll.
    pub fn sync_selection(&self, option: usize) -> bool {
        if option.min(self.item_count() - 1) == self.selected_option() {
            return false;
        }
        self.scroll_to_option(option);
        true
    }

    /// Animate within the current cycle. Requests outside the list are clamped.
    pub fn animate_scroll_to_option(&self, option: usize, tx: &mut Tx) {
        self.animate_page(self.page_for(option), tx);
    }

    fn animate_page(&self, page: i32, tx: &mut Tx) {
        let mut pager = self.0.pager.get();
        pager.cancel_drag(&self.0.source);
        pager.target = page.clamp(0, LAST_PAGE);
        pager.motion = Motion::Programmatic;
        self.publish(pager, tx);
    }

    fn publish(&self, mut pager: Pager, tx: &mut Tx) {
        if !matches!(pager.motion, Motion::Wheel(_)) {
            tx.cancel_wake(self.0.wheel_wake);
        }
        pager.dirty = true;
        self.0.pager.set(pager);
        tx.request_poll();
    }

    /// Detach on removal. The last centered option survives remounting.
    pub fn clear(&self) {
        let mut pager = self.0.pager.get();
        pager.cancel_drag(&self.0.source);
        pager.settle(pager.current());
        pager.dirty = false;
        self.0.pager.set(pager);
        self.0.selection.take();
        self.0.config.set(None);
        self.0.indication.detach();
    }

    pub(super) fn prepare(&self, config: Config) -> Pager {
        let mut pager = self.0.pager.get();
        if self.0.config.get().is_some_and(|old| {
            old.enabled && !config.enabled
                || old.scale != config.scale
                || old.pitch_px != config.pitch_px
        }) {
            pager.gesture = Gesture::Idle;
            pager.settle(pager.current());
            pager.dirty = true;
        } else if config.reduced
            && matches!(
                pager.motion,
                Motion::Programmatic
                    | Motion::SnapPending(_)
                    | Motion::Snap(_)
                    | Motion::Approach(_)
            )
        {
            pager.settle(pager.target);
            pager.dirty = true;
        }
        pager
    }

    pub(super) fn selection_fraction(&self, page: i32, selected: bool, reduced: bool) -> f32 {
        if reduced || self.0.config.get().is_none() {
            return if selected { 1.0 } else { 0.0 };
        }
        self.0
            .selection
            .borrow()
            .items
            .iter()
            .find(|s| s.page == page)
            .map_or(0.0, |s| s.fraction)
    }

    pub(super) fn attach<S: 'static>(
        &self,
        cx: &Cx<S>,
        mut root: El,
        mut visual: El,
        pager: Pager,
        config: Config,
        size: [f32; 2],
    ) -> Result<El, RippleError> {
        if config.enabled {
            let [w, h] = size;
            let shape = D::SHAPE
                .resolve_outline([0.0, 0.0, w, h], LayoutDirection::Ltr)
                .map_err(RippleError::Shape)?;
            let mut layout = RippleLayout::new(size);
            layout.bounded_clip = Some(shape.clone());
            layout.focus_ring_shape = Some(shape);
            let overlay = self.0.indication.sync(
                cx,
                &self.0.source,
                Indication::Ripple(RippleParameters::default()),
                Some(layout),
            )?;
            let indicated = overlay.is_some();
            if let Some(overlay) = overlay {
                visual = visual.child(overlay);
            }
            root = self
                .0
                .indication
                .bind_input(self.bind_input::<S>(root, config), indicated);
        } else {
            self.0.indication.detach();
        }
        if matches!(pager.gesture, Gesture::Idle) {
            self.0.pager.get().cancel_drag(&self.0.source);
        }
        if config.reduced || self.0.config.get().is_none() {
            let items = &mut self.0.selection.borrow_mut().items;
            items.clear();
            items.push(Selection::new(pager.current(), 1.0));
        }
        self.0.config.set(Some(config));
        self.0.pager.set(pager);
        root = root.child(visual);
        if pager.dirty {
            root = root.child(poll_after_build());
        }
        let generation = self.0.generation.get().wrapping_add(1);
        self.0.generation.set(generation);
        let state = self.clone();
        Ok(root.on_unmount_any(move |tx| {
            tx.live_only();
            if state.0.generation.get() == generation {
                tx.cancel_wake(state.0.wheel_wake);
                state.clear();
            }
        }))
    }

    /// Advance scrolling and selection on Rune's scaled clock. Return the flag
    /// to rebuild for changed geometry, selection or accessibility state.
    pub fn poll(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        let Some(config) = self.0.config.get() else {
            return Ok(false);
        };
        self.0.indication.poll(tx)?;
        let mut pager = self.0.pager.get();
        if !tx.window_visible() {
            if !matches!(pager.gesture, Gesture::Idle) || matches!(pager.motion, Motion::Wheel(_)) {
                pager.cancel_drag(&self.0.source);
                pager.settle(pager.current());
                pager.dirty = true;
                self.0.pager.set(pager);
            }
            tx.cancel_wake(self.0.wheel_wake);
            return Ok(false);
        }
        let Selections {
            items,
            scratch: next,
        } = &mut *self.0.selection.borrow_mut();
        if !pager.dirty
            && matches!(pager.motion, Motion::Idle)
            && items.len() == 1
            && matches!(items[0].motion, ScalarMotion::Rest(_))
        {
            return Ok(false);
        }
        let now = Duration::try_from_secs_f64(tx.t()).map_err(|_| RippleError::InvalidTime)?;
        let before = (pager.position, pager.target, pager.scrolling());
        pager.advance(config, now, tx.clock())?;
        let mut changed =
            pager.dirty || before != (pager.position, pager.target, pager.scrolling());
        let mut running = !matches!(pager.motion, Motion::Idle | Motion::Wheel(_));
        // Track virtual pages, since repeated options can be visible together.
        // Validate all samples before committing any lane or the pager.
        next.clone_from(items);
        let visible = pager.visible(config);
        next.retain(|s| visible.contains(&s.page));
        if !next.iter().any(|s| s.page == pager.current()) {
            next.push(Selection::new(pager.current(), 0.0));
        }
        for item in next.iter_mut() {
            let target = if item.page == pager.current() {
                1.0
            } else {
                0.0
            };
            item.motion = item
                .motion
                .retarget(target, config.selection, now, config.reduced)?;
            let (fraction, _) = item.motion.sample(now)?;
            changed |= item.fraction != fraction;
            item.fraction = fraction;
            if item.motion.running(now) {
                running = true;
            } else {
                item.motion = ScalarMotion::Rest(target);
            }
        }
        next.retain(|s| !matches!(s.motion, ScalarMotion::Rest(0.0)));
        std::mem::swap(items, next);
        pager.dirty = false;
        self.0.pager.set(pager);
        if running {
            wake_frame(tx);
        }
        Ok(changed)
    }
}
