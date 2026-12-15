//! Android-style overscroll for Rune scroll viewports. Based on Compose
//! Foundation's `Overscroll.kt` and `AndroidOverscroll.android.kt` at AndroidX
//! `eb1a68925b0b9759246783c594a7533e600dbc8c` and Android 15's `EdgeEffect`
//! and HWUI `StretchEffect` (`android-15.0.0_r1`).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::LazyLock;

use rune::{Anim, Cx, El, ElementShader, Live, ScrollSpec, ShaderSpec, col, row};

mod geometry;

static STRETCH_SHADER: LazyLock<ShaderSpec> =
    LazyLock::new(|| ShaderSpec::new(include_str!("stretch.wgsl")));

/// The edge feedback inherited by Expressive scroll viewports.
///
/// Like Compose's `LocalOverscrollFactory`, this is independent of the motion
/// scheme. Retain a `Provided<OverscrollPolicy>` and install it with [`Cx::provide`]
/// to override a subtree, including across nested Expressive themes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OverscrollPolicy {
    /// Stretch the content on GPU when motion is enabled. Providing this value
    /// explicitly also enables the layer for hosts that opt into elastic
    /// trackpad input on platforms where Rune clamps wheels by default.
    #[default]
    Stretch,
    /// Keep Rune's native feedback, including its rubber-band translation.
    Native,
}

impl OverscrollPolicy {
    /// The nearest preference, before renderer and reduced-motion checks.
    pub fn current<S>(cx: &Cx<S>) -> Self {
        cx.provided::<Self>().map(|p| *p).unwrap_or_default()
    }
}

// Picked::data sees ancestors even when the content was built separately.
// Touch arbitration is independent of which renderer draws the edge effect.
struct ScrollContainer;

pub(crate) fn in_scroll_container(hit: &rune::Picked) -> bool {
    hit.data::<ScrollContainer>().is_some()
}

/// Retained feedback for one Expressive scroll viewport. Rune owns the scroll
/// position and gestures. Keep one instance per logical viewport across builds.
///
/// The default is [`OverscrollPolicy::Stretch`]. CPU rendering and reduced motion
/// always use native scrolling. See [`StretchOverscroll`] for shader costs and
/// limitations. Raw Rune scroll builders have no global decoration hook.
#[derive(Debug, Default)]
pub struct ScrollViewport {
    stretch: StretchOverscroll,
    #[cfg(target_arch = "wasm32")]
    touched: Rc<RefCell<rune::Tracked<bool>>>,
}

impl ScrollViewport {
    pub fn new() -> Self {
        Self::default()
    }

    /// A vertical scroll column. Give the returned element a bounded height.
    /// The content root's offset and viewport shader are reserved for stretch.
    /// On the web, the built-in viewports use [`El::on_any_press`] to detect
    /// the first touch on a device whose primary pointer is a mouse.
    #[must_use]
    pub fn view<S>(&self, cx: &Cx<S>, content: El) -> El {
        self.build(
            cx,
            col().scroll(ScrollSpec::default()),
            content,
            [false, true],
        )
    }

    /// A horizontal scroll row. As with [`Self::view`], the content can grow
    /// past the viewport. Rune resolves the start edge from its direction.
    #[must_use]
    pub fn view_x<S>(&self, cx: &Cx<S>, content: El) -> El {
        self.build(cx, row().scroll_x(), content, [true, false])
    }

    /// A two-axis viewport. Give it a bounded width and height.
    #[must_use]
    pub fn view_xy<S>(&self, cx: &Cx<S>, content: El) -> El {
        self.build(cx, col().scroll_xy(), content, [true, true])
    }

    fn build<S>(&self, cx: &Cx<S>, viewport: El, content: El, axes: [bool; 2]) -> El {
        // Rune reports the target range throughout a frame resize. Keep the
        // presented viewport in sync without changing motion on descendants.
        let viewport = viewport.frame_motion(Anim::INSTANT);
        let policy = cx.provided::<OverscrollPolicy>();
        // On these hosts Rune clamps wheels by default and automatically
        // rebuilds a view reading touch_controls when a finger takes over.
        if cfg!(any(target_os = "windows", target_os = "macos"))
            && policy.is_none()
            && !cx.touch_controls()
        {
            return viewport.data(ScrollContainer).child(content);
        }
        // Browser media queries keep reporting the primary mouse on hybrid
        // devices. Install the layer at the first touch down, before the pan.
        #[cfg(target_arch = "wasm32")]
        if policy.is_none()
            && !cx.touch_controls()
            && !**self.touched.borrow()
            && !cx.is_reduced_motion()
            && cx.renderer_kind().is_gpu()
        {
            let touched = self.touched.clone();
            let watch = rune::AnyPressHandler::any(move |_, point, tx| {
                if point.touch()
                    && (0.0..=point.w).contains(&point.x)
                    && (0.0..=point.h).contains(&point.y)
                {
                    **touched.borrow_mut() = true;
                    tx.local_only();
                } else {
                    tx.live_only();
                }
            });
            return viewport
                .data(ScrollContainer)
                .on_any_press_handler(watch)
                .child(content);
        }
        self.stretch.attach_with(
            cx,
            viewport,
            content,
            policy.map(|p| *p).unwrap_or_default(),
            Some(axes),
        )
    }

    /// Use an empty Rune viewport configured with [`El::scroll`], [`El::scroll_x`]
    /// or [`El::scroll_xy`]. Preserves its axes, bottom pinning, observers and
    /// direct child relationship with virtual content. This path also supports
    /// bottom-pinned growth stacks. See [`StretchOverscroll::attach`] for the
    /// restrictions on changing a custom viewport's axes or animating its size.
    #[must_use]
    pub fn view_in<S>(&self, cx: &Cx<S>, viewport: El, content: El) -> El {
        self.stretch
            .attach_with(cx, viewport, content, OverscrollPolicy::current(cx), None)
    }
}

/// Stretch the visible content toward the edge of a scroll viewport.
///
/// Use [`ScrollViewport`] for inherited feedback. This explicit effect always
/// requests stretch, subject to renderer and reduced-motion support.
///
/// Keep one instance per viewport and call [`Self::attach`] on each build
/// after any [`Cx::reduced_motion`] override. Rune owns gestures, nested
/// scrolling, flings and spring-back. Stretch follows the reported displacement
/// without an app poll hook or animation clock. When a finger catches a returning
/// edge, Rune `40da3c0` can apply resistance again on the first pan and briefly
/// weaken the stretch. [`rune::ScrollPos`] cannot distinguish this from reversal.
///
/// In a bottom-pinned growth stack, Rune includes temporary layout space in
/// the reported vertical offset. Stretch discounts previously observed space
/// through a pull and its return. [`rune::ScrollPos`] combines both axes'
/// motion sources and omits the gap and gesture boundaries. A wheel consuming
/// the gap can look like a pan that retains it, weakening the next pull.
/// Concurrent layout changes can also affect the estimate.
///
/// On the CPU renderer or with reduced motion enabled, the viewport uses
/// Rune's native scroll behavior. On GPU the viewport keeps an offscreen
/// shader layer so the first pull and its compensating offset draw together.
/// In Rune `40da3c0` this prevents partial GPU redraws while the layer is
/// visible, even when scrolling in bounds. If shader compilation or layer
/// isolation fails, the content stays pinned at the edge without distortion.
/// A rounded viewport can lose its corner mask during WebGPU layer validation
/// or on isolation failure. Use an independent ancestor clip if required.
/// If an ancestor clips the pulled edge, the nearest captured edge anchors
/// the stretch. Hit tests follow the compensated content geometry, so they
/// can differ slightly from stretched pixels.
#[derive(Debug)]
pub struct StretchOverscroll {
    history: Rc<RefCell<geometry::History>>,
    offset: Live<[f32; 2]>,
    intensity: Live<[f32; 2]>,
}

impl Default for StretchOverscroll {
    fn default() -> Self {
        Self {
            history: Rc::default(),
            offset: Live::new([0.0; 2]),
            intensity: Live::new([0.0; 2]),
        }
    }
}

impl StretchOverscroll {
    pub fn new() -> Self {
        Self::default()
    }

    /// Pass a bounded, empty [`El::scroll`], [`El::scroll_x`] or
    /// [`El::scroll_xy`] viewport and its single content root. This keeps
    /// virtual rows directly under their viewport and preserves existing
    /// scroll observers. Use [`El::chain_scroll_offset`] for later observers.
    ///
    /// Reserve the viewport's [`El::shader`] and the content root's offset
    /// ([`El::offset`] or [`El::live_offset`]) for this effect. Put other
    /// offsets on descendants and fixed decorations outside the viewport.
    ///
    /// Rune exposes neither enabled axes nor bottom pinning on a prebuilt
    /// element. Use distinct Rune keys when changing axes to prevent a stale
    /// horizontal pull. For animated size changes use `frame_motion(Anim::INSTANT)`
    /// to keep the presented bounds and reported scroll range synchronized.
    #[must_use]
    pub fn attach<S>(&self, cx: &Cx<S>, viewport: El, content: El) -> El {
        self.attach_with(cx, viewport, content, OverscrollPolicy::Stretch, None)
    }

    fn attach_with<S>(
        &self,
        cx: &Cx<S>,
        viewport: El,
        content: El,
        policy: OverscrollPolicy,
        // The built-in viewports have known axes and no growth-stack slack.
        axes: Option<[bool; 2]>,
    ) -> El {
        let viewport = viewport.data(ScrollContainer);
        let history = self.history.clone();
        if policy == OverscrollPolicy::Native
            || cx.is_reduced_motion()
            || !cx.renderer_kind().is_gpu()
        {
            self.offset.set([0.0; 2]);
            self.intensity.set([0.0; 2]);
            if axes.is_none() {
                // Reattaching a watcher during a held pull replays the offset
                // with source None. Keep its real origin across renderer and
                // reduced-motion changes, even while drawing native feedback.
                return viewport.child(content).chain_scroll_offset(move |pos| {
                    history.borrow_mut().stretch(pos, None);
                });
            }
            return viewport.child(content);
        }

        let offset = self.offset.clone();
        let intensity = self.intensity.clone();
        let shader = ElementShader::new(&*STRETCH_SHADER).live_vec2(&intensity);
        // Undo only the out-of-bounds translation on the child before Rune
        // clips it. The viewport shader stretches the captured pixels.
        viewport
            .child(content.live_offset(&offset))
            .shader(shader)
            .chain_scroll_offset(move |pos| {
                let frame = history.borrow_mut().stretch(pos, axes);
                if frame.offset == [0.0; 2] && offset.get() == [0.0; 2] {
                    return;
                }
                offset.set(frame.offset);
                intensity.set(frame.intensity);
            })
    }
}
