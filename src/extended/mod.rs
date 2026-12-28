//! Original Rune Expressive components (Cargo feature `extended`).
//!
//! Extensions can compose [`crate::components`]
//! and use the same [`crate::MaterialExpressiveTheme`], interaction and motion
//! foundations. Enabling this feature preserves Material defaults.
//!
//! # Data visualization
//!
//! - Compare [`ChartPoint`] values with [`ColumnChart::new`] or follow them over
//!   ordered intervals with [`TrendChart`]. Both preserve missing measurements.
//! - Use [`ColumnChart::segmented`] to inspect how series contribute to each total.
//! - Inspect a matrix of observations by row and column with [`IntensityGrid`].
//! - Divide a fixed budget between categories with [`CapacityIndicator`].
//!
//! Keep one matching state per mounted view and window. Pass the state to
//! `view_with_state`, call `poll` from the application poll hook, and `clear`
//! on removal. The app owns the data, localization and header controls.

pub mod capacity_indicator;
pub mod column_chart;
pub mod intensity_grid;
pub mod trend_chart;
mod visualization;

pub use capacity_indicator::CapacityIndicator;
pub use capacity_indicator::CapacityIndicatorDefaults;
pub use capacity_indicator::CapacityIndicatorError;
pub use capacity_indicator::CapacityIndicatorLayout;
pub use capacity_indicator::CapacityIndicatorState;
pub use capacity_indicator::CapacitySegment;
pub use column_chart::ColumnChart;
pub use column_chart::ColumnChartDefaults;
pub use column_chart::ColumnChartError;
pub use column_chart::ColumnChartState;
pub use column_chart::ColumnSeries;
pub use column_chart::SegmentedColumn;
pub use intensity_grid::GridColumnGroup;
pub use intensity_grid::IntensityGrid;
pub use intensity_grid::IntensityGridCellLayout;
pub use intensity_grid::IntensityGridDefaults;
pub use intensity_grid::IntensityGridError;
pub use intensity_grid::IntensityGridState;
pub use trend_chart::TrendChart;
pub use trend_chart::TrendChartDefaults;
pub use trend_chart::TrendChartError;
pub use trend_chart::TrendChartState;
pub use visualization::ChartLabel;
pub use visualization::ChartPoint;
