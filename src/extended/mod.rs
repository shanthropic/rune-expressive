//! Original Rune Expressive components (Cargo feature `extended`).
//!
//! Extensions can compose [`crate::components`]
//! and use the same [`crate::MaterialExpressiveTheme`], interaction and motion
//! foundations. Enabling this feature preserves Material defaults.

pub mod column_chart;
pub mod trend_chart;
mod visualization;

pub use column_chart::ColumnChart;
pub use column_chart::ColumnChartDefaults;
pub use column_chart::ColumnChartError;
pub use column_chart::ColumnChartState;
pub use column_chart::ColumnSeries;
pub use column_chart::SegmentedColumn;
pub use trend_chart::TrendChart;
pub use trend_chart::TrendChartDefaults;
pub use trend_chart::TrendChartError;
pub use trend_chart::TrendChartState;
pub use visualization::ChartLabel;
pub use visualization::ChartPoint;
