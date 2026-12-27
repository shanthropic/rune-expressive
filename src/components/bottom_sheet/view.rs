// Copyright 2023-2026 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Measurement, surface composition, and input for both sheet presentations.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use rune::{
    Anim, BackGestureEvent, Color, Cx, Easing, El, Key, Spring, Transition, Tx, TxHandler, col, el,
};

use super::{BottomSheetDefaults as Defaults, Modal, Sheet, SheetState, SheetValue, nonnegative};
use crate::color::{ContentColor, material_copy_alpha};
use crate::components::button::ButtonInteractions;
use crate::interaction::{Indication, RippleError, RippleLayout};
use crate::layout::MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP;
use crate::motion::{AnimatedValue, SpringSpec};
use crate::shape::{LayoutDirection, Shape, ShapeRole};
use crate::theme::{SurfaceScope, ThemeValues};

const PANEL: &str = "material-sheet-panel";
const HANDLE: &str = "material-sheet-handle";

/// Retain alongside one [`SheetState`]. This owns the measurement identity,
/// content providers, handle indication and predictive Back transform.
pub struct BottomSheetScope {
    key: String,
    surface: SurfaceScope,
    handle: ButtonInteractions,
    focus: Rc<SheetFocus>,
    dialog_open: Rc<Cell<bool>>,
    back: Rc<PredictiveBack>,
}

impl Default for BottomSheetScope {
    fn default() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self {
            key: format!("material-sheet-{}", NEXT.fetch_add(1, Ordering::Relaxed)),
            surface: SurfaceScope::new(),
            handle: ButtonInteractions::new(),
            focus: Rc::default(),
            dialog_open: Rc::default(),
            back: Rc::new(PredictiveBack {
                progress: Cell::new(0.0),
                dismissing: Cell::new(false),
                motion: AnimatedValue::new(0.0).expect("finite initial back progress"),
            }),
        }
    }
}

impl BottomSheetScope {
    pub fn new() -> Self {
        Self::default()
    }

    /// Poll alongside [`SheetState::poll`]. Focus changes and a returning Back
    /// transform can require a rebuild; the indication redraws directly.
    pub fn poll(&self, tx: &mut Tx) -> Result<bool, RippleError> {
        self.handle.poll(tx)?;
        if !tx.window_visible() {
            return Ok(false);
        }
        let changed = self.focus.poll(&self.key, self.dialog_open.get(), tx);
        if self.back.motion.duration().is_zero() {
            return Ok(changed);
        }
        let value = self.back.motion.poll(tx)?.value;
        Ok(self.back.progress.replace(value) != value || changed)
    }

    /// Clear transient input before reuse. Unmounting also performs this cleanup.
    pub fn clear(&self) {
        self.handle.clear_with_source();
        self.focus.clear();
        self.dialog_open.set(false);
        self.back.snap(0.0);
    }

    fn host(&self) -> El {
        let back = self.back.clone();
        let input = self.handle.clone();
        let focus = self.focus.clone();
        let dialog_open = self.dialog_open.clone();
        col()
            .key(&self.key)
            .w_full()
            .h_full()
            .items_center()
            .clip_rounded(0.0)
            .a11y_clip()
            .on_unmount_any(move |tx| {
                tx.live_only();
                back.snap(0.0);
                input.clear_with_source();
                focus.clear();
                dialog_open.set(false);
            })
    }

    fn measured_empty<S: 'static>(&self, cx: &Cx<S>, host: &mut El) -> bool {
        // A pending entrance must retry empty content on a subsequent build.
        // The panel may remain 0 × 0, so its size alone cannot distinguish a
        // fresh measurement from the previous commit's empty placeholder.
        let key = format!("material-sheet-measure-{}", rune::commit_generation());
        let measured = cx.layout_size_in(&self.key, &key).is_some();
        host.push_child(
            el().key(key)
                .absolute(0.0, 0.0)
                .size(0.0, 0.0)
                .transition(Transition::none())
                .inert()
                .a11y_hidden(),
        );
        measured
    }
}

#[derive(Default)]
struct SheetFocus {
    within_content: Cell<bool>,
    partial_target: Cell<Option<&'static str>>,
    expanding_backward: Cell<Option<bool>>,
    pending: RefCell<Option<FocusAction>>,
}

enum FocusAction {
    Enter {
        sheet: SheetState,
        backward: bool,
    },
    Check {
        from: Option<String>,
        backward: bool,
    },
    Collapse,
}

impl SheetFocus {
    fn clear(&self) {
        self.within_content.set(false);
        self.partial_target.set(None);
        self.expanding_backward.set(None);
        self.pending.take();
    }

    fn sync(&self, target: Option<&'static str>, state: &SheetState) -> bool {
        let previous = self.partial_target.replace(target);
        if state.current_value() == SheetValue::Expanded
            || state.target_value() == SheetValue::Hidden
        {
            self.expanding_backward.set(None);
        }
        if target.is_none() {
            self.pending.take();
        } else if let Some(backward) = self.expanding_backward.take()
            && !state.is_animation_running()
        {
            // A late veto can restore the partial anchor in the same build
            // under reduced motion. Check visibility without requesting again.
            self.pending.replace(Some(FocusAction::Check {
                from: None,
                backward,
            }));
        } else if previous.is_none() && self.within_content.get() {
            // An existing focus does not generate a new focus-within event as
            // its control slides off screen. Respect the requested collapse.
            self.pending.replace(Some(FocusAction::Collapse));
        }
        // A layout read can settle several builds before Rune runs mounts.
        self.pending.borrow().is_some()
    }

    fn content<S: 'static>(self: &Rc<Self>, content: El, state: &SheetState) -> El {
        let focus = self.clone();
        let sheet = state.clone();
        let content = content.chain_on_focus_within_change::<S>(move |_, within, tx| {
            tx.live_only();
            focus.within_content.set(within);
            if !within {
                focus.expanding_backward.set(None);
                focus.pending.take();
            } else if tx.focus_visible() && focus.partial_target.get().is_some() {
                focus.enter(&sheet, tx.mods().shift, tx);
            }
        });
        if self.partial_target.get().is_none() {
            return content;
        }
        // Pointer focus can already be inside the content. Moving between its
        // descendants never fires focus-within again. Let Rune route the key,
        // then check where focus landed, including backward traversal.
        let focus = self.clone();
        let sheet = state.clone();
        content.chain_on_key_preview::<S>(move |_, event, tx| {
            // A focus step takes effect at commit. Don't let a second key in
            // the same batch activate a control we are still passing over.
            if focus.pending.borrow().is_some()
                && (event.key == Key::Enter || matches!(&event.key, Key::Text(s) if s == " "))
            {
                return true;
            }
            if event.mods.ctrl || event.mods.alt || event.mods.cmd || event.mods.logo {
                return false;
            }
            let backward = match event.key {
                Key::Tab => event.mods.shift,
                Key::Left => tx.key_direction() == rune::Direction::Ltr,
                Key::Right => tx.key_direction() == rune::Direction::Rtl,
                Key::Up | Key::Home | Key::PageUp => true,
                Key::Down | Key::End | Key::PageDown => false,
                _ => return false,
            };
            focus.enter(&sheet, backward, tx);
            false
        })
    }

    fn enter(&self, sheet: &SheetState, backward: bool, tx: &mut Tx) {
        self.pending.replace(Some(FocusAction::Enter {
            sheet: sheet.clone(),
            backward,
        }));
        tx.request_poll();
    }

    fn poll(self: &Rc<Self>, scope: &str, modal: bool, tx: &mut Tx) -> bool {
        let (Some(action), Some(target)) = (self.pending.take(), self.partial_target.get()) else {
            return false;
        };
        if !self.within_content.get() || !tx.focus_within(scope) {
            return false;
        }
        let backward = match action {
            FocusAction::Collapse => {
                tx.focus_in(scope, target, tx.focus_visible());
                return true;
            }
            FocusAction::Enter { sheet, backward } => {
                if !tx.focus_visible() || sheet.target_value() != SheetValue::PartiallyExpanded {
                    return false;
                }
                sheet.expand();
                if sheet.target_value() != SheetValue::PartiallyExpanded {
                    self.expanding_backward.set(Some(backward));
                    tx.request_poll();
                    return true;
                }
                backward
            }
            FocusAction::Check { from, backward } => {
                if from.as_deref() == tx.focused_path() {
                    // A clamped step reached the window or modal boundary.
                    // Release inline focus so the next Tab can wrap. Modal
                    // rescue would land on the same clipped control.
                    if modal {
                        tx.focus_in(scope, target, true);
                    } else {
                        tx.blur();
                    }
                    return true;
                }
                backward
            }
        };
        // A veto leaves every visible stop usable. Only inspect the presented
        // tree on this path; normal entry uses the expansion above. Step in the
        // window root so an inline sheet can pass focus to the next app control.
        // Rune still applies modal boundaries, roving groups and Tab indices.
        let Some(path) = tx.focused_path().map(str::to_owned) else {
            return false;
        };
        let focus = self.clone();
        tx.read_elements_erased(move |_, elements, tx| {
            if !focus.within_content.get()
                || focus.partial_target.get().is_none()
                || elements.iter().any(|e| {
                    e.focused
                        && !e.exiting
                        && (e.path != path || (e.visible[2] > 0.0 && e.visible[3] > 0.0))
                })
            {
                tx.live_only();
                return;
            }
            let Some((root, _)) = path.split_once('/') else {
                return;
            };
            if backward {
                tx.focus_previous_in(root.to_owned(), true);
            } else {
                tx.focus_next_in(root.to_owned(), true);
            }
            focus.pending.replace(Some(FocusAction::Check {
                from: Some(path),
                backward,
            }));
        });
        false
    }
}

impl Sheet {
    pub(super) fn view<S: 'static>(
        mut self,
        cx: &mut Cx<S>,
        state: &SheetState,
        scope: &BottomSheetScope,
        handle: impl FnOnce(&mut Cx<S>) -> El,
        content: impl FnOnce(&mut Cx<S>) -> El,
    ) -> El {
        // Read untransformed sizes. Changing the top offset or compensating a
        // spring overshoot must never change the next measurement's anchors.
        let parent = cx.layout_with(&scope.key, |r| r[3]).unwrap_or_default();
        let measured = cx.layout_size_in(&scope.key, PANEL);
        let size = measured.unwrap_or_default();
        let modal = self.modal.is_some();
        state.sync(cx, parent, if size[0] > 0.0 { size[1] } else { 0.0 }, modal);
        // Visibility follows accepted anchor crossings. Isolation runs from
        // accepted entrance through dismissal, even when a close interrupts
        // an entrance before the sheet reaches its first stop.
        let presented = state.has_expanded_state()
            && (state.current_value() != SheetValue::Hidden
                || state.target_value() != SheetValue::Hidden
                || (state.is_animation_running()
                    && (scope.dialog_open.get() || state.offset() < parent)));
        scope.dialog_open.set(modal && presented);
        let mut host = scope.host();
        let dormant = !state.is_animation_running()
            && state.current_value() == SheetValue::Hidden
            && (!modal || state.has_expanded_state());
        let retain_height = if presented {
            false
        } else if dormant {
            measured.is_some()
        } else {
            scope.measured_empty(cx, &mut host)
        };
        if retain_height {
            // Rune settles layout reads before registering modals. After the
            // first measurement retain just the panel's height: even an inert
            // subtree can register a nested window modal. Rebuild the content
            // on show so layout can update the anchors before presentation.
            scope.clear();
            let placeholder = el()
                .key(PANEL)
                .w_full()
                .h(size[1])
                .max_h_full()
                .frame_motion(Anim::INSTANT)
                .inert()
                .a11y_hidden();
            return layer(host.child(placeholder), state.needs_poll_after_build());
        }
        let partial = presented && state.target_value() == SheetValue::PartiallyExpanded;
        let handle_enabled = self.handle
            && (state.current_value() != SheetValue::Expanded
                || self.gestures
                || state.enabled_values().contains(&SheetValue::Hidden));
        let focus_target = partial.then_some(if handle_enabled { HANDLE } else { PANEL });
        let poll_focus = scope.focus.sync(focus_target, state);
        scope.back.motion.sync(cx);
        if !presented
            || !self.back
            || cx.is_reduced_motion()
            || (scope.back.dismissing.get() && state.target_value() != SheetValue::Hidden)
        {
            // A new drag or show request can interrupt a committed dismissal.
            scope.back.snap(0.0);
        }
        let direction = direction(cx);
        let [top, right, bottom, left] = self.insets(cx, state.offset());
        let inner = [
            (size[0] - left - right).max(0.0),
            (size[1] - top - bottom).max(0.0),
        ];
        let transform = Transform::new(
            size,
            inner,
            parent,
            state.offset(),
            scope.back.progress.get(),
        );
        let (start, end) = match direction {
            LayoutDirection::Ltr => (left, right),
            LayoutDirection::Rtl => (right, left),
        };
        let color = self
            .container
            .unwrap_or_else(|| Defaults::container_color(cx));
        let shape = self
            .shape
            .take()
            .unwrap_or_else(|| Defaults::expanded_shape(cx));
        let surface =
            scope
                .surface
                .provide(cx, color, self.content, self.tonal, |cx, background| {
                    let inset = col()
                        .w_full()
                        .min_h(0.0)
                        .shrink()
                        .pl(start)
                        .pt(top)
                        .pr(end)
                        .pb(bottom);
                    let mut body = col()
                        .w_full()
                        .min_h(0.0)
                        .shrink()
                        .origin(0.5, 0.0)
                        .scale_xy(1.0, transform.content_y);
                    if self.handle {
                        let marker = handle(cx);
                        let mut target = self.handle(cx, state, scope, marker);
                        if modal && focus_target == Some(HANDLE) {
                            target = target.autofocus();
                        }
                        body = body.child(target);
                    } else {
                        scope.handle.clear_with_source();
                    }
                    let mut content = content(cx);
                    if presented && state.has_partially_expanded_state() {
                        content = scope.focus.content::<S>(content, state);
                    }
                    surface(
                        inset.child(body.child(content)),
                        size,
                        direction,
                        shape,
                        background,
                        self.shadow,
                        transform.bounce,
                    )
                });

        let mut panel = col()
            .key(PANEL)
            .w_full()
            .h_fit()
            .min_h(0.0)
            .max_h_full()
            .frame_motion(Anim::INSTANT)
            .offset_motion(Anim::INSTANT)
            .opacity_motion(Anim::INSTANT)
            .offset(0.0, state.offset())
            .origin(0.5, transform.pivot_y)
            .scale_xy(transform.x, transform.y)
            // A plain hit region alone does not consume primary presses on a
            // group. Shield empty sheet space without adding a fake button.
            .hit()
            .on_hover_handler(TxHandler::any(|tx| tx.live_only()))
            .child(surface);
        if let Some(width) = self.max_width {
            panel = panel.max_w(width);
        }
        if presented && self.gestures {
            panel = state.bind_drag(panel);
        }
        if !modal {
            panel = panel.role("region").label(&self.label);
        }
        if focus_target == Some(PANEL) {
            // A handleless modal needs a safe entry before caller autofocus.
            panel = panel.focusable(true).keyboard_focus_only();
            if modal {
                // Native focus rescue on this Rune version ignores autofocus
                // and picks the first Tab stop. Make the panel that stop too.
                panel = panel
                    .label(&self.label)
                    .autofocus()
                    .tab_always(true)
                    .preserve_focus_on_press(true);
            } else {
                panel = panel.tab_index(-1);
            }
        }
        if !presented {
            // Provisional layout, including an empty modal awaiting content.
            scope.focus.clear();
            panel = panel.opacity(0.0).inert().a11y_hidden();
        }
        let back_enabled = presented && self.back && state.can_go_back();
        if let Some(properties) = self.modal.filter(|_| presented) {
            // Rune restores saved focus only when the dialog path disappears.
            // Mount this wrapper exclusively for the accepted presentation.
            let mut dialog = col()
                .key("material-sheet-dialog")
                .w_full()
                .h_full()
                .items_center()
                .transition(Transition::none())
                .role("dialog")
                .label(self.label)
                .modal_trap()
                // Keep the dismiss action after the panel in accessibility order.
                .child(panel.paint_order(1))
                .child(properties.scrim(cx, state));
            if let Some(trigger) = &properties.focus_return {
                dialog = dialog.focus_return(trigger);
            }
            dialog = if back_enabled {
                scope.back.bind::<S>(dialog, state)
            } else {
                // Focused children get their own Escape first. Nothing
                // behind the modal may receive Back during either motion.
                dialog
                    .on_back_gesture::<S>(|_, _, _| true)
                    .on_escape::<S>(|_, _| {})
            };
            host = host.child(dialog);
        } else {
            if back_enabled {
                host = scope.back.bind::<S>(host, state);
            }
            host = host.child(panel);
        }
        let layer = layer(host, poll_focus || state.needs_poll_after_build());
        if modal && presented {
            layer.raise()
        } else {
            layer
        }
    }

    fn insets<S: 'static>(&self, cx: &Cx<S>, offset: f32) -> [f32; 4] {
        let mut insets = self
            .insets
            .unwrap_or_else(|| {
                if self.modal.is_some() {
                    Defaults::modal_window_insets(cx)
                } else {
                    Defaults::standard_window_insets(cx)
                }
            })
            .map(nonnegative);
        let scale = cx.env().scale;
        if self.modal.is_some() && scale.is_finite() && scale > 0.0 {
            let consumed = (offset.max(0.0) * scale).trunc() / scale;
            insets[0] = (insets[0] - consumed).max(0.0);
        }
        insets
    }
}

fn layer(mut host: El, poll: bool) -> El {
    if poll {
        host = host.child(crate::motion::poll_after_build());
    }
    // Keep the measurement key private so callers can key the returned El.
    let edge = Some(0.0);
    col()
        .pin(edge, edge, edge, edge)
        .frame_motion(Anim::INSTANT)
        .child(host)
}

impl Modal {
    fn scrim<S: 'static>(&self, cx: &Cx<S>, state: &SheetState) -> El {
        let color = self.scrim.unwrap_or_else(|| Defaults::scrim_color(cx));
        let alpha = state.scrim_alpha();
        let layer = el()
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .motion(Spring::NONE)
            .fill(Color {
                a: color.a * alpha,
                ..color
            })
            .hit();
        if self.outside && state.enabled_values().contains(&SheetValue::Hidden) {
            let state = state.clone();
            layer
                .role("button")
                .label("Close sheet")
                .focusable(false)
                .on_press(TxHandler::any(move |tx| {
                    state.dismiss();
                    tx.request_poll();
                }))
        } else {
            layer.a11y_hidden()
        }
    }
}

fn direction<S: 'static>(cx: &Cx<S>) -> LayoutDirection {
    cx.provided::<LayoutDirection>()
        .map_or(LayoutDirection::Ltr, |d| *d)
}

fn surface(
    body: El,
    size: [f32; 2],
    direction: LayoutDirection,
    shape: Shape,
    background: Color,
    shadow: f32,
    bounce: f32,
) -> El {
    let mut outer = col()
        .w_full()
        .min_h(0.0)
        .shrink()
        .origin(0.5, 0.0)
        .scale_xy(1.0, bounce);
    if let Ok(corners) = shape.rune_element_corners(size) {
        outer = outer.corners(corners).fill(background);
        if shadow > 0.0 && (shadow * 2.0).is_finite() {
            outer = outer.shadow(
                shadow,
                shadow * 2.0,
                material_copy_alpha(Color::BLACK, 0.24),
            );
        }
        outer.child(
            col()
                .w_full()
                .min_h(0.0)
                .shrink()
                .clip_corners(corners)
                .child(body),
        )
    } else {
        outer
            .shape_with(move |[w, h], _| {
                shape
                    .try_to_rune([0.0, 0.0, w, h], direction, background)
                    .unwrap_or_default()
            })
            // Preserve the content path across initial layout and shape changes.
            .child(
                col()
                    .w_full()
                    .min_h(0.0)
                    .shrink()
                    .clip_rounded(0.0)
                    .child(body),
            )
    }
}

impl Defaults {
    /// The padded visual marker, without a second activation target.
    pub fn drag_handle<S: 'static>(cx: &Cx<S>) -> El {
        let theme = ThemeValues::current(cx);
        let shape = theme.shape(ShapeRole::ExtraLarge);
        let direction = direction(cx);
        let color = theme.color_scheme.on_surface_variant;
        el().py(Self::DRAG_HANDLE_VERTICAL_PADDING_DP)
            .w_fit()
            .h_fit()
            .child(
                el().size(Self::DRAG_HANDLE_WIDTH_DP, Self::DRAG_HANDLE_HEIGHT_DP)
                    .shape_with(move |[w, h], _| {
                        shape
                            .try_to_rune([0.0, 0.0, w, h], direction, color)
                            .unwrap_or_default()
                    }),
            )
    }
}

impl Sheet {
    fn handle<S: 'static>(
        &self,
        cx: &Cx<S>,
        state: &SheetState,
        scope: &BottomSheetScope,
        marker: El,
    ) -> El {
        let expanded = state.current_value() == SheetValue::Expanded;
        let dismissible = state.enabled_values().contains(&SheetValue::Hidden);
        let partial = state.has_partially_expanded_state();
        let mut target = el()
            .key(HANDLE)
            .w_fit()
            .h_fit()
            .self_center()
            .center()
            .min_w(MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP)
            .min_h(MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP)
            .role("button")
            .label(&self.handle_label)
            .help(&self.handle_label)
            .help_above()
            .keyboard_focus_only()
            .press_on_return()
            .press_on_space_release()
            .child(marker.inert().a11y_hidden());
        if partial {
            // Rune maps native Expand/Collapse on an expanded button to its
            // ordinary press. Here an expanded handle's press dismisses, so
            // announce the position and expose named actions separately.
            target = target.description_static(match state.current_value() {
                SheetValue::Expanded => "Expanded",
                SheetValue::PartiallyExpanded => "Partially expanded",
                SheetValue::Hidden => "Hidden",
            });
        }
        if !expanded || dismissible {
            let action = state.clone();
            target = target.on_press(TxHandler::any(move |tx| {
                action.activate_handle();
                tx.request_poll();
            }));
        } else if !self.gestures || !partial {
            scope.handle.clear_with_source();
            return target.focusable(false).disabled(true);
        }
        if self.gestures {
            if dismissible {
                let action = state.clone();
                target = target.a11y_action::<S>("dismiss", "Dismiss sheet", move |_, tx| {
                    action.dismiss();
                    tx.request_poll();
                });
            }
            if partial {
                let action = state.clone();
                let keyboard = state.clone();
                let (id, label) = if expanded {
                    ("collapse", "Collapse sheet")
                } else {
                    ("expand", "Expand sheet")
                };
                target = target
                    .a11y_action::<S>(id, label, move |_, tx| {
                        if expanded {
                            action.partial_expand()
                        } else {
                            action.expand()
                        }
                        tx.request_poll();
                    })
                    .on_key_any(move |event, tx| {
                        if event.mods != rune::Mods::default() {
                            return false;
                        }
                        match event.key {
                            Key::Up if !expanded => keyboard.expand(),
                            Key::Down if expanded => keyboard.partial_expand(),
                            _ => return false,
                        }
                        tx.request_poll();
                        true
                    });
            }
        }
        let size = cx
            .layout_size_in(&scope.key, HANDLE)
            .unwrap_or([MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP; 2]);
        let scheme = ThemeValues::current(cx).color_scheme;
        let ripple = match Indication::current(cx).unwrap_or_default() {
            Indication::None => None,
            Indication::Ripple(params) => params.resolve_in(cx, ContentColor::current(cx), &scheme),
        };
        target = target.focusable(true);
        // A malformed application indication should not disable the handle.
        if scope
            .handle
            .sync(cx, ripple, RippleLayout::new(size))
            .is_ok()
            && let Ok(overlay) = scope.handle.overlay()
        {
            return scope.handle.attach::<S>(target.child(overlay), true);
        }
        scope.handle.clear_with_source();
        target
    }
}

struct PredictiveBack {
    progress: Cell<f32>,
    dismissing: Cell<bool>,
    motion: AnimatedValue<f32, 1>,
}

impl PredictiveBack {
    fn snap(&self, progress: f32) {
        if self.motion.snap_to(progress).is_ok() {
            self.dismissing.set(false);
            self.progress.set(progress);
        }
    }

    fn restore(&self, tx: &mut Tx) {
        // Default Animatable<Float>.animateTo spring from animation-core.
        let spring = SpringSpec {
            stiffness: 1500.0,
            damping_ratio: 1.0,
        };
        if self.motion.animate_to_tx(0.0, spring, tx).is_ok() && self.motion.duration().is_zero() {
            self.progress.set(0.0);
        }
    }

    fn bind<S: 'static>(self: &Rc<Self>, host: El, state: &SheetState) -> El {
        let escape = state.clone();
        let back = self.clone();
        let state = state.clone();
        host.on_escape::<S>(move |_, tx| {
            escape.back();
            tx.request_poll();
        })
        .on_back_gesture::<S>(move |_, event, tx| {
            match event {
                BackGestureEvent::Started { .. } => back.snap(0.0),
                BackGestureEvent::Progressed { progress, .. } => {
                    back.snap(Easing::cubic(0.1, 0.1, 0.0, 1.0).eval(progress));
                }
                BackGestureEvent::Cancelled => back.restore(tx),
                BackGestureEvent::Committed => {
                    state.back();
                    // Keep the transform through a dismissal. A collapse or
                    // veto instead returns the currently visible sheet to size.
                    if state.target_value() == SheetValue::Hidden {
                        back.dismissing.set(true);
                    } else {
                        back.restore(tx);
                    }
                    tx.request_poll();
                }
            }
            true
        })
    }
}

struct Transform {
    x: f32,
    y: f32,
    pivot_y: f32,
    bounce: f32,
    content_y: f32,
}

impl Transform {
    fn new(
        [width, height]: [f32; 2],
        inner: [f32; 2],
        parent: f32,
        offset: f32,
        progress: f32,
    ) -> Self {
        let scale = |extent: f32, distance: f32| {
            if extent > 0.0 {
                1.0 - distance.min(extent) * progress / extent
            } else {
                1.0
            }
        };
        let x = scale(width, 48.0);
        let y = scale(height, 24.0);
        let overflow = ((parent - height).max(0.0) - offset).max(0.0);
        let (pivot_y, bounce) = if height > 0.0 {
            ((offset + height) / height, (height + overflow) / height)
        } else {
            (1.0, 1.0)
        };
        // Material applies both inverse transforms inside window inset padding.
        let inner_y = scale(inner[1], 24.0);
        let aspect = if inner_y > 0.0 {
            scale(inner[0], 48.0) / inner_y
        } else {
            1.0
        };
        let content_y = if overflow > 0.0 {
            aspect * inner[1] / (inner[1] + overflow)
        } else {
            aspect
        };
        Self {
            x,
            y,
            pivot_y,
            bounce,
            content_y,
        }
    }
}
