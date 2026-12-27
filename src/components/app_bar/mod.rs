//! Expressive app bars from AndroidX Material3 1.6.0-alpha03, `AppBar.kt`.
//!
//! Build the bar at the corresponding edge of a bounded column. Keep the
//! navigation and action buttons' interaction state in the caller. Scrolling
//! is opt-in: retain one controller per bar and poll it alongside the actions.

mod bottom;
mod scroll;
mod top;

pub use bottom::BottomAppBarArrangement;
pub use bottom::BottomAppBarDefaults;
pub use bottom::FlexibleBottomAppBar;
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

/// Round nonnegative layout dimensions to whole device pixels.
fn rounded(dp: f32, scale: f32) -> f32 {
    let pixels = dp * scale;
    if pixels.is_finite() && pixels > 0.0 && scale > 0.0 {
        pixels.round() / scale
    } else {
        0.0
    }
}
