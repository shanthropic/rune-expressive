// SPDX-License-Identifier: Apache-2.0

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use rune::{Color, Cx, Direction, El, IntersectionSpec, Live, LiveRev, Spring, Tx, col, row, text};

use super::motion::{Clock, Transition, mix};
use crate::layout::MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP;
use crate::{
    LayoutDirection, MeasurementToken as Space, MinimumInteractiveComponentSize, MotionError,
    MotionRole, MotionScheme, ShapeRole, SurfaceScope, TextStyleScope, ThemeValues,
    TypographyRole as Role,
};

const INSET: f32 = Space::Space200.dp();

#[derive(Clone)]
pub struct Host(Rc<Inner>);

pub struct Inner {
    pub card: SurfaceScope,
    pub key: String,
    pub revision: LiveRev,
    pub rise: Live<[f32; 2]>,
    pub fade: Live<f32>,
    readout: RefCell<Readout>,
    generation: Cell<u64>,
    mount: Cell<u64>,
    visible: Cell<bool>,
}

struct Readout {
    value: Option<String>,
    rise: Transition<f32>,
    fade: Transition<f32>,
}

impl Default for Readout {
    fn default() -> Self {
        Self {
            value: None,
            rise: Transition::new(0.),
            fade: Transition::new(1.),
        }
    }
}

impl std::ops::Deref for Host {
    type Target = Inner;
    fn deref(&self) -> &Inner {
        &self.0
    }
}

impl Default for Host {
    fn default() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self(Rc::new(Inner {
            card: SurfaceScope::new(),
            key: format!("visualization-{}", NEXT.fetch_add(1, Ordering::Relaxed)),
            revision: LiveRev::new(),
            rise: Live::new([0.; 2]),
            fade: Live::new(1.),
            readout: RefCell::default(),
            generation: Cell::new(0),
            mount: Cell::new(0),
            visible: Cell::new(false),
        }))
    }
}

impl Host {
    pub fn visible(&self, tx: &Tx) -> bool {
        self.visible.get() && tx.window_visible()
    }

    pub fn clear(&self) {
        self.mount.set(self.mount.get().wrapping_add(1));
        self.generation.set(self.generation.get().wrapping_add(1));
        self.visible.set(false);
        self.readout.take();
        self.rise.set([0.; 2]);
        self.fade.set(1.);
    }

    pub fn attach(&self, mut card: El, pending: bool, clear: impl Fn() + 'static) -> El {
        let generation = self.generation.get().wrapping_add(1);
        self.generation.set(generation);
        if self.visible.get() && pending {
            card = card.child(crate::motion::poll_after_build());
        }
        let mounted = self.clone();
        let observer = self.clone();
        // A reset at the same layout path still needs a fresh intersection.
        let mount = self.mount.get();
        card.key(format!("{}-card-{mount}", self.key))
            .on_intersection_any(IntersectionSpec::new(), move |entry, tx| {
                tx.live_only();
                if observer.mount.get() == mount {
                    observer.visible.set(entry.is_intersecting);
                    if entry.is_intersecting {
                        tx.request_poll();
                    }
                }
            })
            .on_unmount_any(move |tx| {
                tx.live_only();
                if mounted.generation.get() == generation {
                    clear();
                }
            })
    }

    /// Animate discrete changes as a shaped run. During a scrub repeated updates
    /// must stay legible instead of starting a new fade on every interval.
    pub fn readout(&self, value: &str, reduced: bool) {
        let mut r = self.readout.borrow_mut();
        if r.value.as_deref() != Some(value) {
            if r.value.is_some() && !reduced && r.fade.current == 1. {
                r.rise = Transition::new(Space::Space100.dp());
                r.rise.retarget(0., MotionRole::FastSpatial);
                r.fade = Transition::new(0.);
                r.fade.retarget(1., MotionRole::FastEffects);
            } else {
                r.rise.finish();
                r.fade.finish();
            }
            r.value = Some(value.to_owned());
        }
        if reduced {
            r.rise.finish();
            r.fade.finish();
        }
        self.rise.set([0., r.rise.current]);
        self.fade.set(r.fade.current);
    }

    pub fn pending(&self) -> bool {
        let r = self.readout.borrow();
        r.rise.pending() || r.fade.pending()
    }

    pub fn poll(&self, tx: &mut Tx, scheme: &MotionScheme) -> Result<(), MotionError> {
        let mut r = self.readout.borrow_mut();
        let clock = Clock::new(tx, scheme)?;
        let rise = clock.tween(&r.rise, tx, mix)?;
        let fade = clock.tween(&r.fade, tx, mix)?;
        if rise.is_some() || fade.is_some() {
            r.rise.publish(rise, clock.now);
            r.fade.publish(fade, clock.now);
            self.rise.set([0., r.rise.current]);
            self.fade.set(r.fade.current);
        }
        Ok(())
    }
}

pub struct View<'a> {
    pub theme: &'a ThemeValues,
    pub direction: LayoutDirection,
    pub minimum: f32,
    pub host: &'a Host,
}

impl<'a> View<'a> {
    pub fn new<S: 'static>(cx: &Cx<S>, theme: &'a ThemeValues, host: &'a Host) -> Self {
        let direction = cx
            .provided::<LayoutDirection>()
            .map_or(LayoutDirection::Ltr, |d| *d);
        Self {
            theme,
            host,
            direction,
            // The plot is a single input owner. Keep its hit target even if
            // the caller disables the optional layout reservation.
            minimum: MinimumInteractiveComponentSize::current(cx)
                .dp()
                .max(MINIMUM_INTERACTIVE_COMPONENT_SIZE_DP),
        }
    }

    pub fn width<S: 'static>(&self, cx: &Cx<S>) -> f32 {
        cx.layout_with(&self.host.key, |r| r[2])
            .unwrap_or_else(|| cx.window_width() - 2. * INSET)
            .max(self.minimum)
    }

    pub fn card<S: 'static>(
        &self,
        cx: &Cx<S>,
        background: Color,
        title: &str,
        action: Option<El>,
    ) -> El {
        let mut header = row()
            .w_full()
            .items_center()
            .justify_between()
            .flex_wrap()
            .gap(Space::Space100.dp())
            .child(self.label(
                cx,
                Role::TitleMedium,
                title,
                self.theme.color_scheme.on_surface,
            ));
        if let Some(action) = action {
            header = header.child(action);
        }
        let card = col()
            .w_full()
            .min_w(0.)
            .motion(Spring::NONE)
            .padding(INSET)
            .gap(Space::Space100.dp())
            .dir(match self.direction {
                LayoutDirection::Rtl => Direction::Rtl,
                LayoutDirection::Ltr => Direction::Ltr,
            })
            .child(header);
        self.surface(card, ShapeRole::LargeIncreased, background)
    }

    pub fn empty<S: 'static>(&self, cx: &Cx<S>) -> El {
        self.label(
            cx,
            Role::BodySmall,
            "No data",
            self.theme.color_scheme.on_surface_variant,
        )
    }

    pub fn headline<S: 'static>(&self, cx: &Cx<S>, value: &str, unit: &str) -> El {
        let colors = &self.theme.color_scheme;
        let mut headline = row()
            .items_center()
            .gap(Space::Space75.dp())
            .flex_wrap()
            .live_offset(&self.host.rise)
            .live_opacity(&self.host.fade)
            .label(format!("{value} {unit}").trim_end().to_owned())
            .child(
                self.label(cx, Role::HeadlineMediumEmphasized, value, colors.on_surface)
                    .a11y_hidden(),
            );
        if !unit.is_empty() {
            headline = headline.child(
                self.label(cx, Role::BodySmall, unit, colors.on_surface_variant)
                    .a11y_hidden(),
            );
        }
        headline
    }

    pub fn label<S: 'static>(&self, cx: &Cx<S>, role: Role, value: &str, color: Color) -> El {
        let style = self.theme.text_style(role);
        let mut resolved = TextStyleScope::current(cx).merge(style.as_override());
        resolved.color = Some(color);
        resolved.apply_to(
            cx,
            text(value.to_owned()).wrap_anywhere().shrink(),
            style.font,
            color,
        )
    }

    // Resolve cut and caller-defined corners after layout. This is a fill only.
    pub fn surface(&self, element: El, role: ShapeRole, color: Color) -> El {
        let shape = self.theme.shape(role);
        let direction = self.direction;
        element.shape_with(move |[w, h], _| {
            shape
                .try_to_rune([0., 0., w, h], direction, color)
                .unwrap_or_default()
        })
    }
}
