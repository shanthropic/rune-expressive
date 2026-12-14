//! Android-style overscroll for Rune scroll viewports. Based on Compose
//! Foundation's `AndroidOverscroll.android.kt` at AndroidX
//! `eb1a68925b0b9759246783c594a7533e600dbc8c` and Android 15's `EdgeEffect`
//! and HWUI `StretchEffect` (`android-15.0.0_r1`).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::LazyLock;

use rune::{Cx, El, ElementShader, Live, ShaderSpec};

mod geometry;

static STRETCH_SHADER: LazyLock<ShaderSpec> =
    LazyLock::new(|| ShaderSpec::new(include_str!("stretch.wgsl")));

/// Stretch the visible content toward the edge of a scroll viewport.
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
    #[must_use]
    pub fn attach<S>(&self, cx: &Cx<S>, viewport: El, content: El) -> El {
        if cx.is_reduced_motion() || !cx.renderer_kind().is_gpu() {
            self.history.take();
            self.offset.set([0.0; 2]);
            self.intensity.set([0.0; 2]);
            return viewport.child(content);
        }

        let history = self.history.clone();
        let offset = self.offset.clone();
        let intensity = self.intensity.clone();
        let shader = ElementShader::new(&*STRETCH_SHADER).live_vec2(&intensity);
        // Undo only the out-of-bounds translation on the child before Rune
        // clips it. The viewport shader stretches the captured pixels.
        viewport
            .child(content.live_offset(&offset))
            .shader(shader)
            .chain_scroll_offset(move |pos| {
                let frame = history.borrow_mut().stretch(pos);
                if frame.offset == [0.0; 2] && offset.get() == [0.0; 2] {
                    return;
                }
                offset.set(frame.offset);
                intensity.set(frame.intensity);
            })
    }
}
