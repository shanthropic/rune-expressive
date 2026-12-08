//! Material 3 Expressive design foundations for Rune.

extern crate rune as rune_core;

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

