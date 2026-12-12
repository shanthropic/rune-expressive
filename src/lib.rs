//! Material 3 Expressive design foundations and components for Rune.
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
//! [`components`] provides themed text, surfaces, and the five button emphasis variants.
//!
//! The reference spring evaluator preserves Material sampling and completion rules.
//! Methods named `to_rune_approx` opt into Rune's native motion policy.
//!
//! Consumers that also use `rune` must use the Git source and revision in
//! this crate's `Cargo.toml` so that public Rune types have the same identity.
//! Copy its `[patch.crates-io]` entries to the consuming workspace root;
//! Cargo does not inherit patches from a dependency.

pub mod color;
pub mod components;
pub mod elevation;
pub mod interaction;
pub mod layout;
pub mod material_shapes;
pub mod motion;
pub mod shape;
pub mod theme;
pub mod typography;

pub use color::ColorRole;
pub use color::ColorScheme;
pub use color::ContentColor;
pub use color::PaletteToken;
pub use components::button::Button;
pub use components::button::ButtonColors;
pub use components::button::ButtonDefaults;
pub use components::button::ButtonElevation;
pub use components::button::ButtonInteractions;
pub use components::button::ButtonSize;
pub use components::button::ButtonStyle;
pub use components::surface::surface;
pub use components::text::text;
pub use components::text::with_override as text_with_override;
pub use components::text::with_style as text_with_style;
pub use elevation::AbsoluteTonalElevation;
pub use elevation::AnimatedElevation;
pub use elevation::Elevation;
pub use elevation::TonalElevationEnabled;
pub use interaction::FocusIndicator;
pub use interaction::Indication;
pub use interaction::InsetFocusRing;
pub use interaction::LocalRippleConfiguration;
pub use interaction::PressEventBatch;
pub use interaction::PressId;
pub use interaction::PressInput;
pub use interaction::PressInteraction;
pub use interaction::PressInteractionReceiver;
pub use interaction::PressInteractionSource;
pub use interaction::ResolvedRipple;
pub use interaction::ResolvedRippleFocus;
pub use interaction::RippleAlpha;
pub use interaction::RippleCircle;
pub use interaction::RippleConfiguration;
pub use interaction::RippleDrawLayer;
pub use interaction::RippleError;
pub use interaction::RippleFocusConfiguration;
pub use interaction::RippleFrame;
pub use interaction::RippleInteraction;
pub use interaction::RippleLayout;
pub use interaction::RippleParameters;
pub use interaction::RippleState;
pub use interaction::RippleThemeConfiguration;
pub use interaction::RippleTokens;
pub use interaction::ScrimTokens;
pub use interaction::StateLayer;
pub use interaction::TextSelectionColors;
pub use interaction::TouchPressAdapter;
pub use interaction::TouchPressCandidate;
pub use interaction::TouchTarget;
pub use interaction::arbitrate_touch_target;
pub use layout::InteractiveComponentLayout;
pub use layout::MeasurementToken;
pub use layout::MinimumInteractiveComponentSize;
pub use motion::AnimatedValue;
pub use motion::MaterialEasing;
pub use motion::MaterialValue;
pub use motion::MotionError;
pub use motion::MotionScheme;
pub use motion::TweenAnimation;
pub use motion::ValueSample;
pub use shape::CompositorClip;
pub use shape::CornerBasedShape;
pub use shape::CornerSize;
pub use shape::CornerTreatment;
pub use shape::LayoutDirection;
pub use shape::Shape;
pub use shape::ShapeConversionError;
pub use shape::ShapeMaskError;
pub use shape::ShapeOutline;
pub use shape::Shapes;
pub use theme::MaterialExpressiveTheme;
pub use theme::SurfaceApplyError;
pub use theme::SurfaceScope;
pub use theme::SurfaceStyle;
pub use theme::TextStyleScope;
pub use theme::ThemeScope;
pub use theme::apply_surface;
pub use typography::LayoutDefaults;
pub use typography::TextLayoutError;
pub use typography::TextLayoutOptions;
pub use typography::TextOverflow;
pub use typography::TextStyleOverride;
pub use typography::TypefaceTokens;
pub use typography::Typography;
pub use typography::TypographyStyle;
