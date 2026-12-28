//! Expressive app bars from AndroidX Material3 1.6.0-alpha03, `AppBar.kt`
//! and adaptive action overflow from `AppBarRow.kt` and `AppBarDsl.kt`.
//!
//! Build the bar at the corresponding edge of a bounded column. Keep the
//! navigation and action buttons' interaction state in the caller. Scrolling
//! is opt-in: retain one controller per bar and poll it alongside the actions.

mod bottom;
mod row;
mod scroll;
mod top;

use rune::{Cx, El};

pub use bottom::BottomAppBarArrangement;
pub use bottom::BottomAppBarDefaults;
pub use bottom::FlexibleBottomAppBar;
pub(crate) use row::ActionSpace;
pub use row::AppBarMenuState;
pub use row::AppBarRow;
pub use scroll::BottomAppBarState;
pub use scroll::TopAppBarState;
pub use top::LargeFlexibleTopAppBar;
pub use top::MediumFlexibleTopAppBar;
pub use top::TopAppBar;
pub use top::TopAppBarAlignment;
pub use top::TopAppBarColors;
pub use top::TopAppBarDefaults;
pub use top::TopAppBarScope;
pub use top::TwoRowsTopAppBar;

pub(super) fn layout_scale<S: 'static>(cx: &Cx<S>) -> f32 {
    let scale = cx.env().scale;
    if scale.is_finite() && scale > 0.0 && scale.recip().is_finite() {
        scale
    } else {
        1.0
    }
}

/// Sum dimensions and apply the scroll offset in device pixels. Summing
/// separately converted points can leave a sliver at full collapse.
fn pixels(dp: f32, scale: f32) -> f32 {
    let pixels = dp * scale;
    if pixels.is_finite() && pixels > 0.0 {
        pixels.round()
    } else {
        0.0
    }
}

pub(super) fn rounded(dp: f32, scale: f32) -> f32 {
    pixels(dp, scale) / scale
}

/// Rune's Tab traversal checks the target's size independently of ancestor
/// clips. Compare each slot's layout bounds with the bar's clip, keeping the
/// actual control in the flex row so its sizing, key and handlers survive.
struct BarClip<'a> {
    scope: &'a str,
    origin_width: Option<[f32; 3]>,
    height_px: f32,
}

impl BarClip<'_> {
    fn slot<S: 'static>(&self, cx: &Cx<S>, parent: &str, mut slot: El, index: usize) -> El {
        let key = if let Some(key) = slot.key_ref() {
            format!("{parent}/{key}")
        } else {
            let key = format!("material-slot-{index}");
            slot.set_key(&key);
            format!("{parent}/{key}")
        };
        let scale = layout_scale(cx);
        let height = self.height_px;
        let bounds = self.origin_width;
        // Project to visibility so movement within the clip needn't rerun
        // the view. A plain layout read also ignores sub-point changes.
        let clipped = cx.layout_in_with(self.scope, &key, move |[x, y, w, h]| {
            let Some([left, top, width]) = bounds else {
                return false;
            };
            let px = |dp: f32| (dp * scale).round();
            px(x).max(px(left)) >= px(x + w).min(px(left + width))
                || px(y).max(px(top)) >= px(y + h).min(px(top) + height)
        });
        if clipped == Some(true) {
            slot = slot.inert().a11y_hidden();
        }
        slot
    }
}
