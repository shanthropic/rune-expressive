//! Shared non-interactive Material surface wrapper.

use rune::{Color, Cx, El};

use crate::theme::{SurfaceApplyError, SurfaceScope, SurfaceStyle};

/// Builds a surface at its final logical-point size and scopes its content providers.
///
/// Retain `scope` per surface site and pass content in `build`; the scope applies semantic
/// content color and accumulated tonal elevation before the native fill, border and clip.
/// Click handling, semantics, minimum target sizing and shadow policy remain caller-owned.
pub fn surface<S: 'static>(
    cx: &mut Cx<S>,
    scope: &SurfaceScope,
    style: &SurfaceStyle,
    size: [f32; 2],
    build: impl FnOnce(&mut Cx<S>, Color) -> El,
) -> Result<El, SurfaceApplyError> {
    scope.provide_surface(cx, style, size, build)
}
