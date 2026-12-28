//! Original Rune Expressive components (Cargo feature `extended`).
//!
//! Extensions can compose [`crate::components`]
//! and use the same [`crate::MaterialExpressiveTheme`], interaction and motion
//! foundations. Enabling this feature preserves Material defaults.

pub mod stacked_bars;
mod visualization;

pub use stacked_bars::StackedBar;
pub use stacked_bars::StackedBars;
pub use stacked_bars::StackedBarsError;
pub use stacked_bars::StackedBarsState;
pub use stacked_bars::StackedSeries;
pub use visualization::ChartLabel;
pub use visualization::ChartPoint;
