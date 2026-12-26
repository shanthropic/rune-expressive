// Copyright 2021 The Android Open Source Project
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! Material 3 color foundations from AndroidX Material3 1.6.0-alpha03,
//! commit `eb1a68925b0b9759246783c594a7533e600dbc8c`.
//!
//! Role maps follow `ColorScheme.kt` and `ColorLightTokens.kt` / `ColorDarkTokens.kt`
//! (v0_210); palette values follow `PaletteTokens.kt` (41.1.19).
//! Source ARGB values are decoded into Rune's linear sRGB colors.

use rune::color::{srgb_decode, srgb_encode};
use rune::{Color, Cx};

use crate::theme::ThemeValues;

/// Preferred foreground for this subtree, provided with `Provided<ContentColor>`.
/// Theme boundaries preserve this value; surfaces and containers supply it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContentColor(pub Color);

impl Default for ContentColor {
    fn default() -> Self {
        Self(Color::BLACK)
    }
}

impl ContentColor {
    /// The innermost content color, or Material's black default.
    pub fn current<S: 'static>(cx: &Cx<S>) -> Color {
        cx.provided::<Self>()
            .map_or(Self::default().0, |value| value.0)
    }
}

/// Matches the current scheme's semantic foreground, falling back to inherited content color.
/// Outside a theme, an explicit scheme wins over Material's baseline light scheme.
pub fn content_color_for<S: 'static>(cx: &Cx<S>, background_color: Color) -> Color {
    ThemeValues::current(cx)
        .color_scheme
        .content_color_for(background_color)
        .unwrap_or_else(|| ContentColor::current(cx))
}

// Compose's sRGB Color constructor rounds each encoded channel, including straight alpha.
fn packed_byte(channel: f32) -> u8 {
    (channel.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

pub(crate) fn packed_channel(channel: f32) -> f32 {
    f32::from(packed_byte(channel)) / 255.0
}

/// Rune loses the original color-space identity. Only quantize in-gamut sRGB values.
pub(crate) fn same_material_color(color: Color, role: Color) -> bool {
    let in_gamut = |color: Color| {
        [color.r, color.g, color.b, color.a]
            .into_iter()
            .all(|channel| (0.0..=1.0).contains(&channel))
    };
    let rgb_matches = |x, y| packed_byte(srgb_encode(x)) == packed_byte(srgb_encode(y));
    color == role
        || (in_gamut(color)
            && in_gamut(role)
            && packed_byte(color.a) == packed_byte(role.a)
            && rgb_matches(color.r, role.r)
            && rgb_matches(color.g, role.g)
            && rgb_matches(color.b, role.b))
}

/// Reproduces AndroidX `Color.copy(alpha)` for Rune's linear-sRGB color storage.
pub(crate) fn material_copy_alpha(color: Color, alpha: f32) -> Color {
    let unpacked = |channel: f32| srgb_decode(packed_channel(srgb_encode(channel)));
    Color {
        r: unpacked(color.r),
        g: unpacked(color.g),
        b: unpacked(color.b),
        a: packed_channel(alpha),
    }
}

/// Compose's `color.copy(alpha).compositeOver(surface)` in packed sRGB.
pub(crate) fn material_composite_over(color: Color, opacity: f32, surface: Color) -> Color {
    let foreground_alpha = packed_channel(opacity);
    let background_alpha = packed_channel(surface.a);
    let remaining = 1.0 - foreground_alpha;
    let result_alpha = foreground_alpha + background_alpha * remaining;

    let composite = |foreground: f32, background: f32| {
        let foreground = packed_channel(srgb_encode(foreground));
        let background = packed_channel(srgb_encode(background));
        let channel = if result_alpha == 0.0 {
            0.0
        } else {
            (foreground * foreground_alpha + (background * background_alpha) * remaining)
                / result_alpha
        };
        srgb_decode(packed_channel(channel))
    };

    Color {
        r: composite(color.r, surface.r),
        g: composite(color.g, surface.g),
        b: composite(color.b, surface.b),
        a: packed_channel(result_alpha),
    }
}

macro_rules! color_roles {
    ($($field:ident: $role:ident = ($light:ident, $dark:ident)),+ $(,)?) => {
        /// A semantic color role, including surface and fixed color roles.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum ColorRole {
            $($role),+
        }

        impl ColorRole {
            /// All 48 roles, in the AndroidX `ColorScheme` constructor order.
            pub const ALL: [Self; 48] = [$(Self::$role),+];
        }

        /// All 48 semantic roles as Rune colors, customizable through named fields.
        ///
        /// `surface_tint` starts equal to `primary`. Subsequent field changes are
        /// independent, matching AndroidX's color scheme copy behavior.
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct ColorScheme {
            $(pub $field: Color),+
        }

        impl ColorScheme {
            /// The baseline light scheme, with `surface_tint` equal to `primary`.
            pub fn light() -> Self {
                Self { $($field: PaletteToken::$light.color()),+ }
            }

            /// The baseline dark scheme, also used for Expressive dark themes.
            pub fn dark() -> Self {
                Self { $($field: PaletteToken::$dark.color()),+ }
            }

            /// Resolves a typed semantic role from this scheme's current fields.
            pub const fn color(&self, role: ColorRole) -> Color {
                match role {
                    $(ColorRole::$role => self.$field),+
                }
            }
        }
    };
}

color_roles! {
    primary: Primary = (Primary40, Primary80),
    on_primary: OnPrimary = (Primary100, Primary20),
    primary_container: PrimaryContainer = (Primary90, Primary30),
    on_primary_container: OnPrimaryContainer = (Primary10, Primary90),
    inverse_primary: InversePrimary = (Primary80, Primary40),
    secondary: Secondary = (Secondary40, Secondary80),
    on_secondary: OnSecondary = (Secondary100, Secondary20),
    secondary_container: SecondaryContainer = (Secondary90, Secondary30),
    on_secondary_container: OnSecondaryContainer = (Secondary10, Secondary90),
    tertiary: Tertiary = (Tertiary40, Tertiary80),
    on_tertiary: OnTertiary = (Tertiary100, Tertiary20),
    tertiary_container: TertiaryContainer = (Tertiary90, Tertiary30),
    on_tertiary_container: OnTertiaryContainer = (Tertiary10, Tertiary90),
    background: Background = (Neutral98, Neutral6),
    on_background: OnBackground = (Neutral10, Neutral90),
    surface: Surface = (Neutral98, Neutral6),
    on_surface: OnSurface = (Neutral10, Neutral90),
    surface_variant: SurfaceVariant = (NeutralVariant90, NeutralVariant30),
    on_surface_variant: OnSurfaceVariant = (NeutralVariant30, NeutralVariant80),
    surface_tint: SurfaceTint = (Primary40, Primary80),
    inverse_surface: InverseSurface = (Neutral20, Neutral90),
    inverse_on_surface: InverseOnSurface = (Neutral95, Neutral20),
    error: Error = (Error40, Error80),
    on_error: OnError = (Error100, Error20),
    error_container: ErrorContainer = (Error90, Error30),
    on_error_container: OnErrorContainer = (Error10, Error90),
    outline: Outline = (NeutralVariant50, NeutralVariant60),
    outline_variant: OutlineVariant = (NeutralVariant80, NeutralVariant30),
    scrim: Scrim = (Neutral0, Neutral0),
    surface_bright: SurfaceBright = (Neutral98, Neutral24),
    surface_dim: SurfaceDim = (Neutral87, Neutral6),
    surface_container: SurfaceContainer = (Neutral94, Neutral12),
    surface_container_high: SurfaceContainerHigh = (Neutral92, Neutral17),
    surface_container_highest: SurfaceContainerHighest = (Neutral90, Neutral22),
    surface_container_low: SurfaceContainerLow = (Neutral96, Neutral10),
    surface_container_lowest: SurfaceContainerLowest = (Neutral100, Neutral4),
    primary_fixed: PrimaryFixed = (Primary90, Primary90),
    primary_fixed_dim: PrimaryFixedDim = (Primary80, Primary80),
    on_primary_fixed: OnPrimaryFixed = (Primary10, Primary10),
    on_primary_fixed_variant: OnPrimaryFixedVariant = (Primary30, Primary30),
    secondary_fixed: SecondaryFixed = (Secondary90, Secondary90),
    secondary_fixed_dim: SecondaryFixedDim = (Secondary80, Secondary80),
    on_secondary_fixed: OnSecondaryFixed = (Secondary10, Secondary10),
    on_secondary_fixed_variant: OnSecondaryFixedVariant = (Secondary30, Secondary30),
    tertiary_fixed: TertiaryFixed = (Tertiary90, Tertiary90),
    tertiary_fixed_dim: TertiaryFixedDim = (Tertiary80, Tertiary80),
    on_tertiary_fixed: OnTertiaryFixed = (Tertiary10, Tertiary10),
    on_tertiary_fixed_variant: OnTertiaryFixedVariant = (Tertiary30, Tertiary30),
}

impl ColorScheme {
    /// The Expressive light scheme: baseline light with four container foregrounds
    /// changed from tone 10 to tone 30. The primary and surface tint stay unchanged.
    pub fn expressive_light() -> Self {
        Self {
            on_primary_container: PaletteToken::Primary30.color(),
            on_secondary_container: PaletteToken::Secondary30.color(),
            on_tertiary_container: PaletteToken::Tertiary30.color(),
            on_error_container: PaletteToken::Error30.color(),
            ..Self::light()
        }
    }

    /// Light scheme with a supplied primary, which also supplies the default surface tint.
    pub fn light_with_primary(primary: Color) -> Self {
        Self {
            primary,
            surface_tint: primary,
            ..Self::light()
        }
    }

    /// Dark scheme with a supplied primary, which also supplies the default surface tint.
    pub fn dark_with_primary(primary: Color) -> Self {
        Self {
            primary,
            surface_tint: primary,
            ..Self::dark()
        }
    }

    /// Returns a copy with primary changed, retaining the current surface tint.
    pub const fn with_primary(self, primary: Color) -> Self {
        Self { primary, ..self }
    }

    /// Returns a copy with surface tint changed explicitly.
    pub const fn with_surface_tint(self, surface_tint: Color) -> Self {
        Self {
            surface_tint,
            ..self
        }
    }

    /// Returns the first matching foreground role for a background color.
    ///
    /// Matches in AndroidX `ColorScheme.contentColorFor` order, using packed sRGB8
    /// including alpha. Extended-range colors require exact Rune channel equality.
    pub fn content_color_for(&self, background_color: Color) -> Option<Color> {
        use ColorRole::*;
        [
            (Primary, OnPrimary),
            (Secondary, OnSecondary),
            (Tertiary, OnTertiary),
            (Background, OnBackground),
            (Error, OnError),
            (PrimaryContainer, OnPrimaryContainer),
            (SecondaryContainer, OnSecondaryContainer),
            (TertiaryContainer, OnTertiaryContainer),
            (ErrorContainer, OnErrorContainer),
            (InverseSurface, InverseOnSurface),
            (Surface, OnSurface),
            (SurfaceVariant, OnSurfaceVariant),
            (SurfaceBright, OnSurface),
            (SurfaceContainer, OnSurface),
            (SurfaceContainerHigh, OnSurface),
            (SurfaceContainerHighest, OnSurface),
            (SurfaceContainerLow, OnSurface),
            (SurfaceContainerLowest, OnSurface),
            (SurfaceDim, OnSurface),
            (PrimaryFixed, OnPrimaryFixed),
            (PrimaryFixedDim, OnPrimaryFixed),
            (SecondaryFixed, OnSecondaryFixed),
            (SecondaryFixedDim, OnSecondaryFixed),
            (TertiaryFixed, OnTertiaryFixed),
            (TertiaryFixedDim, OnTertiaryFixed),
        ]
        .into_iter()
        .find(|&(role, _)| same_material_color(background_color, self.color(role)))
        .map(|(_, foreground)| self.color(foreground))
    }

    /// Computes the surface tone at an accumulated tonal elevation.
    ///
    /// This is the Rust foundation equivalent of AndroidX
    /// `ColorScheme.surfaceColorAtElevation`: it overlays `surface_tint` on `surface` using
    /// Compose's packed sRGB compositing rules. Invalid or zero elevation returns `surface`.
    pub fn surface_color_at_elevation(&self, elevation_dp: f32) -> Color {
        crate::elevation::surface_color_at_elevation(self.surface, self.surface_tint, elevation_dp)
    }
}

macro_rules! palette_tokens {
    ($($token:ident = $argb:literal),+ $(,)?) => {
        /// A named entry in the complete AndroidX Material 3 reference palette.
        ///
        /// Only tones present in the pinned source are represented.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum PaletteToken {
            $($token),+
        }

        impl PaletteToken {
            /// All 239 entries, in `PaletteTokens.kt` declaration order.
            pub const ALL: [Self; 239] = [$(Self::$token),+];

            /// The exact source value, encoded as `0xAARRGGBB` in sRGB.
            pub const fn argb(self) -> u32 {
                match self {
                    $(Self::$token => $argb),+
                }
            }

            /// Decodes the source sRGB value into a Rune color with straight alpha.
            pub fn color(self) -> Color {
                let [a, r, g, b] = self.argb().to_be_bytes();
                Color::srgba_u8(r, g, b, a)
            }
        }
    };
}

palette_tokens! {
    Black = 0xFF000000,
    Blue0 = 0xFF000000,
    Blue10 = 0xFF001944,
    Blue100 = 0xFFFFFFFF,
    Blue20 = 0xFF012C6F,
    Blue30 = 0xFF04409F,
    Blue40 = 0xFF1157CE,
    Blue50 = 0xFF3271EA,
    Blue60 = 0xFF4E8FF8,
    Blue70 = 0xFF76ACFF,
    Blue80 = 0xFFA1C9FF,
    Blue90 = 0xFFD0E4FF,
    Blue95 = 0xFFE7F2FF,
    Blue98 = 0xFFF5FAFF,
    BlueVariant0 = 0xFF000000,
    BlueVariant10 = 0xFF001F2D,
    BlueVariant100 = 0xFFFFFFFF,
    BlueVariant20 = 0xFF003549,
    BlueVariant30 = 0xFF004D68,
    BlueVariant40 = 0xFF006788,
    BlueVariant50 = 0xFF0081A8,
    BlueVariant60 = 0xFF009DC9,
    BlueVariant70 = 0xFF00BBEA,
    BlueVariant80 = 0xFF67D4FF,
    BlueVariant90 = 0xFFBDE9FF,
    BlueVariant95 = 0xFFE0F4FF,
    BlueVariant98 = 0xFFF4FAFF,
    Cyan0 = 0xFF000000,
    Cyan10 = 0xFF001F26,
    Cyan100 = 0xFFFFFFFF,
    Cyan20 = 0xFF003641,
    Cyan30 = 0xFF004E5D,
    Cyan40 = 0xFF00687C,
    Cyan50 = 0xFF00839B,
    Cyan60 = 0xFF009EBB,
    Cyan70 = 0xFF00BBDF,
    Cyan80 = 0xFF60D5F3,
    Cyan90 = 0xFFACEDFF,
    Cyan95 = 0xFFD8F6FF,
    Cyan98 = 0xFFF0FBFF,
    Error0 = 0xFF000000,
    Error10 = 0xFF410E0B,
    Error100 = 0xFFFFFFFF,
    Error20 = 0xFF601410,
    Error30 = 0xFF8C1D18,
    Error40 = 0xFFB3261E,
    Error50 = 0xFFDC362E,
    Error60 = 0xFFE46962,
    Error70 = 0xFFEC928E,
    Error80 = 0xFFF2B8B5,
    Error90 = 0xFFF9DEDC,
    Error95 = 0xFFFCEEEE,
    Error98 = 0xFFFFF8F7,
    Error99 = 0xFFFFFBF9,
    Green0 = 0xFF000000,
    Green10 = 0xFF002110,
    Green100 = 0xFFFFFFFF,
    Green20 = 0xFF00381F,
    Green30 = 0xFF00522C,
    Green40 = 0xFF006C35,
    Green50 = 0xFF128937,
    Green60 = 0xFF1AA64A,
    Green70 = 0xFF44C265,
    Green80 = 0xFF80DA88,
    Green90 = 0xFFBEEFBB,
    Green95 = 0xFFDDF8D8,
    Green98 = 0xFFF2FCEF,
    Grey0 = 0xFF000000,
    Grey10 = 0xFF1B1B1C,
    Grey100 = 0xFFFFFFFF,
    Grey20 = 0xFF303030,
    Grey30 = 0xFF474747,
    Grey40 = 0xFF5E5E5E,
    Grey50 = 0xFF777777,
    Grey60 = 0xFF919191,
    Grey70 = 0xFFABABAB,
    Grey80 = 0xFFC7C7C7,
    Grey90 = 0xFFE3E3E3,
    Grey95 = 0xFFF2F2F2,
    Grey98 = 0xFFF9F9F9,
    GreyVariant0 = 0xFF000000,
    GreyVariant10 = 0xFF191D1C,
    GreyVariant100 = 0xFFFFFFFF,
    GreyVariant20 = 0xFF2D312F,
    GreyVariant30 = 0xFF444746,
    GreyVariant40 = 0xFF5C5F5E,
    GreyVariant50 = 0xFF747775,
    GreyVariant60 = 0xFF8E918F,
    GreyVariant70 = 0xFFA9ACAA,
    GreyVariant80 = 0xFFC4C7C5,
    GreyVariant90 = 0xFFE1E3E1,
    GreyVariant95 = 0xFFEFF2EF,
    GreyVariant98 = 0xFFF7FAF7,
    Neutral0 = 0xFF000000,
    Neutral10 = 0xFF1D1B20,
    Neutral100 = 0xFFFFFFFF,
    Neutral12 = 0xFF211F26,
    Neutral17 = 0xFF2B2930,
    Neutral20 = 0xFF322F35,
    Neutral22 = 0xFF36343B,
    Neutral24 = 0xFF3B383E,
    Neutral30 = 0xFF48464C,
    Neutral4 = 0xFF0F0D13,
    Neutral40 = 0xFF605D64,
    Neutral50 = 0xFF79767D,
    Neutral6 = 0xFF141218,
    Neutral60 = 0xFF938F96,
    Neutral70 = 0xFFAEA9B1,
    Neutral80 = 0xFFCAC5CD,
    Neutral87 = 0xFFDED8E1,
    Neutral90 = 0xFFE6E0E9,
    Neutral92 = 0xFFECE6F0,
    Neutral94 = 0xFFF3EDF7,
    Neutral95 = 0xFFF5EFF7,
    Neutral96 = 0xFFF7F2FA,
    Neutral98 = 0xFFFEF7FF,
    Neutral99 = 0xFFFFFBFF,
    NeutralVariant0 = 0xFF000000,
    NeutralVariant10 = 0xFF1D1A22,
    NeutralVariant100 = 0xFFFFFFFF,
    NeutralVariant20 = 0xFF322F37,
    NeutralVariant30 = 0xFF49454F,
    NeutralVariant40 = 0xFF605D66,
    NeutralVariant50 = 0xFF79747E,
    NeutralVariant60 = 0xFF938F99,
    NeutralVariant70 = 0xFFAEA9B4,
    NeutralVariant80 = 0xFFCAC4D0,
    NeutralVariant90 = 0xFFE7E0EC,
    NeutralVariant95 = 0xFFF5EEFA,
    NeutralVariant98 = 0xFFFDF7FF,
    NeutralVariant99 = 0xFFFFFBFE,
    Orange0 = 0xFF000000,
    Orange10 = 0xFF321200,
    Orange100 = 0xFFFFFFFF,
    Orange20 = 0xFF522302,
    Orange30 = 0xFF753403,
    Orange40 = 0xFF9A4600,
    Orange50 = 0xFFC05A01,
    Orange60 = 0xFFE86E00,
    Orange70 = 0xFFFF8D41,
    Orange80 = 0xFFFFB683,
    Orange90 = 0xFFFFDCC3,
    Orange95 = 0xFFFFEDE1,
    Orange98 = 0xFFFFF8F4,
    Pink0 = 0xFF000000,
    Pink10 = 0xFF3D0023,
    Pink100 = 0xFFFFFFFF,
    Pink20 = 0xFF620438,
    Pink30 = 0xFF8D0053,
    Pink40 = 0xFFB60D6E,
    Pink50 = 0xFFDC258D,
    Pink60 = 0xFFF94AAB,
    Pink70 = 0xFFFF7DD2,
    Pink80 = 0xFFFFAEE4,
    Pink90 = 0xFFFFD8EF,
    Pink95 = 0xFFFFECF6,
    Pink98 = 0xFFFFF7FC,
    Primary0 = 0xFF000000,
    Primary10 = 0xFF21005D,
    Primary100 = 0xFFFFFFFF,
    Primary20 = 0xFF381E72,
    Primary30 = 0xFF4F378B,
    Primary40 = 0xFF6750A4,
    Primary50 = 0xFF7F67BE,
    Primary60 = 0xFF9A82DB,
    Primary70 = 0xFFB69DF8,
    Primary80 = 0xFFD0BCFF,
    Primary90 = 0xFFEADDFF,
    Primary95 = 0xFFF6EDFF,
    Primary98 = 0xFFFEF7FF,
    Primary99 = 0xFFFFFBFE,
    Purple0 = 0xFF000000,
    Purple10 = 0xFF280255,
    Purple100 = 0xFFFFFFFF,
    Purple20 = 0xFF400B84,
    Purple30 = 0xFF5629A4,
    Purple40 = 0xFF7438D2,
    Purple50 = 0xFF9254EA,
    Purple60 = 0xFFAD72FF,
    Purple70 = 0xFFC597FF,
    Purple80 = 0xFFD9BAFD,
    Purple90 = 0xFFEEDCFE,
    Purple95 = 0xFFF7ECFE,
    Purple98 = 0xFFFDF8FF,
    Red0 = 0xFF000000,
    Red10 = 0xFF3A0907,
    Red100 = 0xFFFFFFFF,
    Red20 = 0xFF60150F,
    Red30 = 0xFF8A1A16,
    Red40 = 0xFFB3251E,
    Red50 = 0xFFDB372D,
    Red60 = 0xFFF55E57,
    Red70 = 0xFFFF8983,
    Red80 = 0xFFFFB3AE,
    Red90 = 0xFFFFDADC,
    Red95 = 0xFFFFECEE,
    Red98 = 0xFFFFF8F8,
    Secondary0 = 0xFF000000,
    Secondary10 = 0xFF1D192B,
    Secondary100 = 0xFFFFFFFF,
    Secondary20 = 0xFF332D41,
    Secondary30 = 0xFF4A4458,
    Secondary40 = 0xFF625B71,
    Secondary50 = 0xFF7A7289,
    Secondary60 = 0xFF958DA5,
    Secondary70 = 0xFFB0A7C0,
    Secondary80 = 0xFFCCC2DC,
    Secondary90 = 0xFFE8DEF8,
    Secondary95 = 0xFFF6EDFF,
    Secondary98 = 0xFFFEF7FF,
    Secondary99 = 0xFFFFFBFE,
    Tertiary0 = 0xFF000000,
    Tertiary10 = 0xFF31111D,
    Tertiary100 = 0xFFFFFFFF,
    Tertiary20 = 0xFF492532,
    Tertiary30 = 0xFF633B48,
    Tertiary40 = 0xFF7D5260,
    Tertiary50 = 0xFF986977,
    Tertiary60 = 0xFFB58392,
    Tertiary70 = 0xFFD29DAC,
    Tertiary80 = 0xFFEFB8C8,
    Tertiary90 = 0xFFFFD8E4,
    Tertiary95 = 0xFFFFECF1,
    Tertiary98 = 0xFFFFF8F8,
    Tertiary99 = 0xFFFFFBFA,
    White = 0xFFFFFFFF,
    Yellow0 = 0xFF000000,
    Yellow10 = 0xFF2F1400,
    Yellow100 = 0xFFFFFFFF,
    Yellow20 = 0xFF4D2600,
    Yellow30 = 0xFF6D3A01,
    Yellow40 = 0xFF8F4E06,
    Yellow50 = 0xFFB16300,
    Yellow60 = 0xFFD37B00,
    Yellow70 = 0xFFEF9800,
    Yellow80 = 0xFFFCBD00,
    Yellow90 = 0xFFFFE07C,
    Yellow95 = 0xFFFFF2B4,
    Yellow98 = 0xFFFFFADE,
}
