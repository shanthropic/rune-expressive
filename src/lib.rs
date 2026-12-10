//! Material 3 Expressive design foundations for Rune.
//!
//! Theme defaults and tokens follow AndroidX Material3 `1.6.0-alpha03`
//! at `eb1a68925b0b9759246783c594a7533e600dbc8c`. The shape catalog uses
//! that release's `androidx.graphics:graphics-shapes:1.1.0` geometry; spring
//! evaluation follows its `animation-core:1.13.0-alpha03` dependency.
//!
//! Material scopes supply inherited values for explicit styling of Rune primitives.
//! Retain scope state at each subtree boundary so unchanged providers preserve Rune
//! memo reuse. Shape paint, child clipping, and shadows have separate renderer
//! contracts; see [`shape`] before applying a custom outline to a container.
//!
//! The reference spring evaluator preserves Material sampling and completion rules.
//! Methods named `to_rune_approx` opt into Rune's native motion policy.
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
pub use color::ContentColor;
pub use interaction::TextSelectionColors;
pub use motion::AnimatedValue;
pub use motion::MaterialValue;
pub use motion::MotionError;
pub use motion::MotionScheme;
pub use motion::ValueSample;
pub use shape::Shapes;
pub use theme::MaterialExpressiveTheme;
pub use theme::SurfaceScope;
pub use theme::TextStyleScope;
pub use theme::ThemeScope;
pub use typography::TextStyleOverride;
pub use typography::TypefaceTokens;
pub use typography::Typography;
