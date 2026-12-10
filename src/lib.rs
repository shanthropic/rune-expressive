//! Material 3 Expressive design foundations for Rune.
//!
//! Theme defaults and tokens follow AndroidX Material3 `1.6.0-alpha03`
//! at `eb1a68925b0b9759246783c594a7533e600dbc8c`. The shape catalog uses
//! that release's `androidx.graphics:graphics-shapes:1.1.0` geometry.
//!
//! Consumers that also use `rune` must use the Git source and revision in
//! this crate's `Cargo.toml` so that public Rune types have the same identity.
//! Copy its `[patch.crates-io]` entries to the consuming workspace root;
//! Cargo does not inherit patches from a dependency.

pub mod color;
pub mod elevation;
pub mod interaction;
pub mod layout;
pub mod material_shapes;
pub mod motion;
pub mod shape;
pub mod theme;
pub mod typography;

pub use color::ColorScheme;
pub use interaction::TextSelectionColors;
pub use motion::MotionScheme;
pub use shape::Shapes;
pub use theme::MaterialExpressiveTheme;
pub use typography::Typography;
