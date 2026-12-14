// Copyright 2019 The Android Open Source Project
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

//! Material animation vectors. Color follows Compose's sRGB `Color.VectorConverter`.

use rune::{Color, Vec2};

/// A value represented by independent scalar animation lanes.
///
/// Implementations must return finite lanes for valid values. `from_vector` receives
/// finite lanes, which may overshoot the endpoints, and must return a valid value.
/// [`crate::motion::AnimatedValue`] carries velocity directly between trajectories
/// in vector space. For color these lanes are `[alpha, L, a, b]`. Compose's
/// `Animatable<Color>` converts inherited velocity through `Color`, which can clamp
/// and quantize it, so interrupted color animations can follow different paths.
pub trait MaterialValue<const N: usize>: Copy + PartialEq {
    fn to_vector(self) -> [f32; N];
    fn from_vector(vector: [f32; N]) -> Self;
}

impl MaterialValue<1> for f32 {
    fn to_vector(self) -> [f32; 1] {
        [self]
    }
    fn from_vector([value]: [f32; 1]) -> Self {
        value
    }
}

impl<const N: usize> MaterialValue<N> for [f32; N] {
    fn to_vector(self) -> [f32; N] {
        self
    }
    fn from_vector(vector: [f32; N]) -> Self {
        vector
    }
}

impl MaterialValue<2> for Vec2 {
    fn to_vector(self) -> [f32; 2] {
        [self.x, self.y]
    }
    fn from_vector([x, y]: [f32; 2]) -> Self {
        Self::new(x, y)
    }
}

/// Converts Rune's linear sRGB to independent `[alpha, L, a, b]` lanes.
///
/// The supported color space is sRGB: input is clamped and packed to sRGB8, as a
/// Compose sRGB `Color`, then converted through XYZ D50 to Oklab. Oklab components
/// are rounded to half precision and alpha to ten bits, matching Compose's packed
/// representation. Non-finite input produces non-finite lanes for validation by
/// the animation API. Wide-gamut color spaces are not represented by this converter.
impl MaterialValue<4> for Color {
    fn to_vector(self) -> [f32; 4] {
        if ![self.r, self.g, self.b, self.a]
            .into_iter()
            .all(f32::is_finite)
        {
            return [f32::NAN; 4];
        }
        let rgb = [self.r, self.g, self.b]
            .map(|v| decode_srgb(pack(rune::color::srgb_encode(v.clamp(0.0, 1.0)), 255.0)));
        let xyz = multiply(SRGB_TO_XYZ_D50, rgb);
        let lms = multiply(XYZ_TO_LMS, xyz).map(fast_cbrt);
        let [l, a, b] = multiply(LMS_TO_OKLAB, lms);
        [
            pack(pack(self.a, 255.0), 1023.0),
            half(l.clamp(0.0, 1.0)),
            half(a.clamp(-0.5, 0.5)),
            half(b.clamp(-0.5, 0.5)),
        ]
    }

    /// Clamps and packs Oklab before conversion, then packs encoded sRGB8 and alpha.
    /// The returned Rune color stores those sRGB8 channels in linear light.
    fn from_vector([alpha, l, a, b]: [f32; 4]) -> Self {
        let lab = [
            half(l.clamp(0.0, 1.0)),
            half(a.clamp(-0.5, 0.5)),
            half(b.clamp(-0.5, 0.5)),
        ];
        let lms = multiply(OKLAB_TO_LMS, lab).map(|v| v * v * v);
        let xyz = multiply(LMS_TO_XYZ, lms);
        let [r, g, b] = multiply(XYZ_D50_TO_SRGB, xyz)
            .map(|v| rune::color::srgb_decode(pack(encode_srgb(v), 255.0)));
        Self {
            r,
            g,
            b,
            a: pack(pack(alpha, 1023.0), 255.0),
        }
    }
}

// Column-major matrices from ui-graphics 1.13.0-alpha03's sRGB/D50 connector and
// Oklab companion. Keep the two matrix products: combining them changes f32 rounding.
const SRGB_TO_XYZ_D50: [f32; 9] = [
    0.43602175,
    0.22247513,
    0.013928129,
    0.38510883,
    0.71690667,
    0.09710153,
    0.14308129,
    0.060618237,
    0.7141588,
];
const XYZ_D50_TO_SRGB: [f32; 9] = [
    3.1343124,
    -0.97874373,
    0.07194816,
    -1.6172329,
    1.916114,
    -0.2289863,
    -0.490686,
    0.033449814,
    1.4052706,
];
const XYZ_TO_LMS: [f32; 9] = [
    0.7706913,
    0.0056468793,
    0.04636898,
    0.34922713,
    0.93706733,
    0.252901,
    -0.11203287,
    0.069691114,
    0.8516457,
];
const LMS_TO_XYZ: [f32; 9] = [
    1.2886301,
    -0.002604977,
    -0.06938761,
    -0.53787726,
    1.0923469,
    -0.29509315,
    0.21353269,
    -0.08973064,
    1.1892171,
];
const LMS_TO_OKLAB: [f32; 9] = [
    0.21045426,
    1.9779985,
    0.025904037,
    0.7936178,
    -2.4285922,
    0.78277177,
    -0.004072047,
    0.4505937,
    -0.80867577,
];
const OKLAB_TO_LMS: [f32; 9] = [
    1.0000001,
    1.0,
    1.0000001,
    0.3963378,
    -0.105561346,
    -0.08948418,
    0.21580376,
    -0.06385418,
    -1.2914855,
];

fn multiply(m: [f32; 9], [x, y, z]: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| m[i] * x + m[i + 3] * y + m[i + 6] * z)
}

fn pack(value: f32, max: f32) -> f32 {
    (value.clamp(0.0, 1.0) * max + 0.5) as u32 as f32 / max
}

// Compose's transfer functions run in Double, then store Float before matrix math.
fn decode_srgb(value: f32) -> f32 {
    let v = f64::from(value);
    (if v >= 0.04045 {
        ((1.0 / 1.055) * v + 0.055 / 1.055).powf(2.4)
    } else {
        (1.0 / 12.92) * v
    }) as f32
}

fn encode_srgb(value: f32) -> f32 {
    let v = f64::from(value);
    (if v >= (1.0 / 12.92) * 0.04045 {
        (v.powf(1.0 / 2.4) - 0.055 / 1.055) / (1.0 / 1.055)
    } else {
        v / (1.0 / 12.92)
    }) as f32
}

fn fast_cbrt(x: f32) -> f32 {
    let bits = (x.to_bits() as i32 as i64 as u64) & 0x1_ffff_ffff;
    let mut estimate = f32::from_bits(0x2a51_0554u32.wrapping_add((bits / 3) as u32));
    estimate -= (estimate - x / (estimate * estimate)) * (1.0 / 3.0);
    estimate -= (estimate - x / (estimate * estimate)) * (1.0 / 3.0);
    estimate
}

// Float16.kt rounds ties away from zero, rather than IEEE's usual ties-to-even.
// Only finite, clamped Oklab components reach this conversion.
fn half(value: f32) -> f32 {
    let bits = value.to_bits();
    let sign = bits & 0x8000_0000;
    let exponent = ((bits >> 23) & 0xff) as i32 - 127 + 15;
    let mut mantissa = bits & 0x7f_ffff;
    let packed = if exponent <= 0 {
        if exponent < -10 {
            0
        } else {
            mantissa = (mantissa | 0x80_0000) >> (1 - exponent);
            (mantissa + (mantissa & 0x1000) * 2) >> 13
        }
    } else {
        ((exponent as u32) << 10 | mantissa >> 13) + u32::from(mantissa & 0x1000 != 0)
    };
    let exponent = packed >> 10;
    let mantissa = packed & 0x3ff;
    let magnitude = if exponent == 0 {
        mantissa as f32 * (1.0 / 16_777_216.0)
    } else {
        f32::from_bits((exponent + 112) << 23 | mantissa << 13)
    };
    f32::from_bits(magnitude.to_bits() | sign)
}
