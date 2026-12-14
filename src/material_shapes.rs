/*
 * Copyright 2022-2024 The Android Open Source Project
 *
 * Licensed under the Apache License, Version 2.0 (the "License");
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 *      http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing, software
 * distributed under the License is distributed on an "AS IS" BASIS,
 * WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
 * See the License for the specific language governing permissions and
 * limitations under the License.
 */

//! The 35 Material3 1.6.0-alpha03 shapes, ported from AndroidX commit
//! `eb1a68925b0b9759246783c594a7533e600dbc8c` and its graphics-shapes 1.1.0 dependency.
//!
//! Coordinates, per-corner rounding and smoothing, repeated/mirrored sections, transforms,
//! cubic ordering, and normalization follow `MaterialShapes.kt`, `RoundedPolygon.kt`,
//! `Shapes.kt`, and `Cubic.kt`. Normalization uses the control-point bounds, as upstream does,
//! rather than fitting the actual curve more tightly.
//!
//! Rune flattens curves when constructing a `Path`. This module keeps the original corner
//! features and cubic curves until [`RoundedPolygon::to_path_at_size`] receives the final drawing size.
//! The resulting Rune path uses Rune's own tessellation; pixel-identical Skia rasterization is
//! outside this API. `to_shape` only creates a fill: it does not clip children/ripples,
//! set a shadow caster, or change hit testing. Wrap a resulting path in
//! [`crate::shape::ShapeOutline::Path`] to query native integration support, and see
//! [`crate::shape`] for the rounded-clip, custom-compositor and accessible-target contracts.
//! Rebuild the path when its drawing size changes.
//!
//! [`Morph`] ports AndroidX's measured-feature mapping, contour shifting, cubic splitting, and
//! interpolation. Rune flattens only when the resulting path is converted at its drawing size.
//! Use [`Morph::try_new`] and [`Morph::try_as_cubics`] to handle invalid input explicitly.
//! Path and fill conveniences return empty geometry when conversion fails.

mod mask;
use crate::shape::ShapeConversionError;
use rune::{Area, Color, FillRule, Path, Shape};
use std::f32::consts::PI;
use std::sync::OnceLock;

const DISTANCE_EPSILON: f32 = 1e-4;
const ANGLE_EPSILON: f32 = 1e-6;
pub type Point = [f32; 2];

/// A requested absolute corner radius and smoothing fraction, before polygon transforms.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CornerRounding {
    pub radius: f32,
    pub smoothing: f32,
}

impl CornerRounding {
    pub const UNROUNDED: Self = Self::new(0.0, 0.0);

    /// Validated when passed to [`RoundedPolygon::from_vertices`].
    pub const fn new(radius: f32, smoothing: f32) -> Self {
        Self { radius, smoothing }
    }
}

/// One cubic Bézier, retaining both anchors and both controls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cubic {
    pub anchor0: Point,
    pub control0: Point,
    pub control1: Point,
    pub anchor1: Point,
}

impl Cubic {
    pub const fn new(anchor0: Point, control0: Point, control1: Point, anchor1: Point) -> Self {
        Self {
            anchor0,
            control0,
            control1,
            anchor1,
        }
    }

    pub fn straight_line(start: Point, end: Point) -> Self {
        Self::new(
            start,
            interpolate(start, end, 1.0 / 3.0),
            interpolate(start, end, 2.0 / 3.0),
            end,
        )
    }

    pub fn point_on_curve(&self, t: f32) -> Point {
        let u = 1.0 - t;
        std::array::from_fn(|i| {
            self.anchor0[i] * (u * u * u)
                + self.control0[i] * (3.0 * t * u * u)
                + self.control1[i] * (3.0 * t * t * u)
                + self.anchor1[i] * (t * t * t)
        })
    }

    /// Splits the curve without flattening it, using the upstream Bézier formulas.
    pub fn split(&self, t: f32) -> (Self, Self) {
        let u = 1.0 - t;
        let middle = self.point_on_curve(t);
        let first_control1 = std::array::from_fn(|i| {
            self.anchor0[i] * (u * u)
                + self.control0[i] * (2.0 * u * t)
                + self.control1[i] * (t * t)
        });
        let second_control0 = std::array::from_fn(|i| {
            self.control0[i] * (u * u)
                + self.control1[i] * (2.0 * u * t)
                + self.anchor1[i] * (t * t)
        });
        (
            Self::new(
                self.anchor0,
                interpolate(self.anchor0, self.control0, t),
                first_control1,
                middle,
            ),
            Self::new(
                middle,
                second_control0,
                interpolate(self.control1, self.anchor1, t),
                self.anchor1,
            ),
        )
    }

    pub fn reversed(&self) -> Self {
        Self::new(self.anchor1, self.control1, self.control0, self.anchor0)
    }

    fn transformed(&self, f: &impl Fn(Point) -> Point) -> Self {
        Self::new(
            f(self.anchor0),
            f(self.control0),
            f(self.control1),
            f(self.anchor1),
        )
    }

    fn zero_length(&self) -> bool {
        near(self.anchor0, self.anchor1)
    }

    fn points(&self) -> [Point; 4] {
        [self.anchor0, self.control0, self.control1, self.anchor1]
    }

    fn bounds(&self, approximate: bool) -> [f32; 4] {
        if self.zero_length() {
            return [
                self.anchor0[0],
                self.anchor0[1],
                self.anchor0[0],
                self.anchor0[1],
            ];
        }
        let mut bounds = [
            self.anchor0[0].min(self.anchor1[0]),
            self.anchor0[1].min(self.anchor1[1]),
            self.anchor0[0].max(self.anchor1[0]),
            self.anchor0[1].max(self.anchor1[1]),
        ];
        if approximate {
            include_point(&mut bounds, self.control0);
            include_point(&mut bounds, self.control1);
            return bounds;
        }
        for axis in 0..2 {
            let a = -self.anchor0[axis] + 3.0 * self.control0[axis] - 3.0 * self.control1[axis]
                + self.anchor1[axis];
            let b =
                2.0 * self.anchor0[axis] - 4.0 * self.control0[axis] + 2.0 * self.control1[axis];
            let c = -self.anchor0[axis] + self.control0[axis];
            let mut include_at = |t: f32| {
                if (0.0..=1.0).contains(&t) {
                    let value = self.point_on_curve(t)[axis];
                    bounds[axis] = bounds[axis].min(value);
                    bounds[axis + 2] = bounds[axis + 2].max(value);
                }
            };
            if a.abs() < DISTANCE_EPSILON {
                if b != 0.0 {
                    include_at(2.0 * c / (-2.0 * b));
                }
            } else {
                let discriminant = b * b - 4.0 * a * c;
                if discriminant >= 0.0 {
                    include_at((-b + discriminant.sqrt()) / (2.0 * a));
                    include_at((-b - discriminant.sqrt()) / (2.0 * a));
                }
            }
        }
        bounds
    }

    fn circular_arc(center: Point, start: Point, end: Point) -> Self {
        let d0 = direction(sub(start, center));
        let d1 = direction(sub(end, center));
        let rotated0 = rotate90(d0);
        let rotated1 = rotate90(d1);
        let clockwise = dot(rotated0, sub(end, center)) >= 0.0;
        let cosine = dot(d0, d1);
        if cosine > 0.999 {
            return Self::straight_line(start, end);
        }
        let k = length(sub(start, center)) * 4.0 / 3.0
            * ((2.0 * (1.0 - cosine)).sqrt() - (1.0 - cosine * cosine).sqrt())
            / (1.0 - cosine)
            * if clockwise { 1.0 } else { -1.0 };
        Self::new(
            start,
            add(start, mul(rotated0, k)),
            sub(end, mul(rotated1, k)),
            end,
        )
    }
}

/// A corner (`convex = Some(...)`) or an edge (`convex = None`) before degenerate cubics
/// are removed. This retains the feature boundaries needed by AndroidX's morph matcher.
#[derive(Clone, Debug, PartialEq)]
pub struct PolygonFeature {
    pub cubics: Vec<Cubic>,
    pub convex: Option<bool>,
}

/// A closed rounded polygon with its cubic geometry and original corner/edge features.
#[derive(Clone, Debug, PartialEq)]
pub struct RoundedPolygon {
    features: Vec<PolygonFeature>,
    cubics: Vec<Cubic>,
    center: Point,
}

impl RoundedPolygon {
    /// Creates a polygon with one rounding value per vertex, in outline order.
    ///
    /// # Panics
    /// Panics for fewer than three vertices, mismatched rounding counts, non-finite inputs,
    /// negative radii, or smoothing outside `0..=1`. Repeated vertices are allowed, as upstream.
    pub fn from_vertices(vertices: &[Point], rounding: &[CornerRounding], center: Point) -> Self {
        assert!(
            vertices.len() >= 3,
            "polygons require at least three vertices"
        );
        assert_eq!(
            vertices.len(),
            rounding.len(),
            "one rounding is required per vertex"
        );
        assert!(
            vertices.iter().copied().chain([center]).all(finite),
            "coordinates must be finite"
        );
        assert!(
            rounding.iter().all(|r| r.radius.is_finite()
                && r.radius >= 0.0
                && r.smoothing.is_finite()
                && (0.0..=1.0).contains(&r.smoothing)),
            "invalid corner rounding"
        );
        let n = vertices.len();
        let rounded: Vec<_> = (0..n)
            .map(|i| {
                RoundedCorner::new(
                    vertices[(i + n - 1) % n],
                    vertices[i],
                    vertices[(i + 1) % n],
                    rounding[i],
                )
            })
            .collect();
        let cuts: Vec<_> = (0..n)
            .map(|i| {
                let round_cut = rounded[i].round_cut + rounded[(i + 1) % n].round_cut;
                let cut = rounded[i].expected_cut() + rounded[(i + 1) % n].expected_cut();
                let side = length(sub(vertices[i], vertices[(i + 1) % n]));
                if round_cut > side {
                    [side / round_cut, 0.0]
                } else if cut > side {
                    [1.0, (side - round_cut) / (cut - round_cut)]
                } else {
                    [1.0, 1.0]
                }
            })
            .collect();
        let corners: Vec<_> = (0..n)
            .map(|i| {
                let allowed = [cuts[(i + n - 1) % n], cuts[i]].map(|adjust| {
                    rounded[i].round_cut * adjust[0]
                        + (rounded[i].expected_cut() - rounded[i].round_cut) * adjust[1]
                });
                rounded[i].cubics(allowed)
            })
            .collect();
        let mut features = Vec::with_capacity(n * 2);
        for i in 0..n {
            let before = sub(vertices[i], vertices[(i + n - 1) % n]);
            let after = sub(vertices[(i + 1) % n], vertices[i]);
            features.push(PolygonFeature {
                cubics: corners[i].clone(),
                convex: Some(before[0] * after[1] - before[1] * after[0] > 0.0),
            });
            features.push(PolygonFeature {
                cubics: vec![Cubic::straight_line(
                    corners[i].last().unwrap().anchor1,
                    corners[(i + 1) % n][0].anchor0,
                )],
                convex: None,
            });
        }
        Self::from_features(features, center)
    }

    fn from_features(features: Vec<PolygonFeature>, center: Point) -> Self {
        let mut ordered = Vec::new();
        if features[0].cubics.len() == 3 {
            let first = &features[0].cubics;
            let (start, end) = first[1].split(0.5);
            ordered.extend([end, first[2]]);
            for feature in &features[1..] {
                ordered.extend_from_slice(&feature.cubics);
            }
            ordered.extend([first[0], start]);
        } else {
            for feature in &features {
                ordered.extend_from_slice(&feature.cubics);
            }
        }
        let mut cubics: Vec<Cubic> = Vec::with_capacity(ordered.len());
        for cubic in ordered {
            if !cubic.zero_length() {
                cubics.push(cubic);
            } else if let Some(last) = cubics.last_mut() {
                last.anchor1 = cubic.anchor1;
            }
        }
        if let Some(first) = cubics.first().copied() {
            cubics.last_mut().unwrap().anchor1 = first.anchor0;
        } else {
            cubics.push(Cubic::straight_line(center, center));
        }
        assert!(
            cubics.iter().flat_map(Cubic::points).all(finite),
            "polygon geometry must be finite"
        );
        let mut previous = cubics.last().unwrap().anchor1;
        for cubic in &cubics {
            assert!(
                (cubic.anchor0[0] - previous[0]).abs() <= DISTANCE_EPSILON
                    && (cubic.anchor0[1] - previous[1]).abs() <= DISTANCE_EPSILON,
                "polygon must be contiguous"
            );
            previous = cubic.anchor1;
        }
        Self {
            features,
            cubics,
            center,
        }
    }

    pub fn cubics(&self) -> &[Cubic] {
        &self.cubics
    }

    pub fn features(&self) -> &[PolygonFeature] {
        &self.features
    }

    pub fn center(&self) -> Point {
        self.center
    }

    /// Maps all feature controls and anchors, then rebuilds upstream cubic ordering.
    /// Panics if the transform produces non-finite or non-contiguous geometry.
    pub fn transformed(&self, f: impl Fn(Point) -> Point) -> Self {
        let center = f(self.center);
        assert!(finite(center), "transformed center must be finite");
        let features = self
            .features
            .iter()
            .map(|feature| PolygonFeature {
                cubics: feature.cubics.iter().map(|c| c.transformed(&f)).collect(),
                convex: feature.convex,
            })
            .collect();
        Self::from_features(features, center)
    }

    /// `[left, top, right, bottom]`; `approximate` includes control points instead of solving
    /// curve extrema. The default upstream normalization uses `approximate = true`.
    pub fn calculate_bounds(&self, approximate: bool) -> [f32; 4] {
        // Float.MIN_VALUE in Kotlin is the smallest positive subnormal, not a negative maximum.
        let mut bounds = [f32::MAX, f32::MAX, f32::from_bits(1), f32::from_bits(1)];
        for cubic in &self.cubics {
            let b = cubic.bounds(approximate);
            include_point(&mut bounds, [b[0], b[1]]);
            include_point(&mut bounds, [b[2], b[3]]);
        }
        bounds
    }

    /// Returns AndroidX's rotation-bounds estimate, sampling each cubic's anchor and midpoint
    /// around the polygon center. This is not an exact bound for arbitrary custom cubics.
    pub fn calculate_max_bounds(&self) -> [f32; 4] {
        let mut max_distance_squared: f32 = 0.0;
        for cubic in &self.cubics {
            let anchor = sub(cubic.anchor0, self.center);
            let midpoint = sub(cubic.point_on_curve(0.5), self.center);
            max_distance_squared =
                max_distance_squared.max(dot(anchor, anchor).max(dot(midpoint, midpoint)));
        }
        let distance = max_distance_squared.sqrt();
        [
            self.center[0] - distance,
            self.center[1] - distance,
            self.center[0] + distance,
            self.center[1] + distance,
        ]
    }

    /// Centers the control bounds in a unit square, preserving their aspect ratio.
    /// Panics for a zero-sized polygon, which cannot be normalized.
    pub fn normalized(&self) -> Self {
        let bounds = self.calculate_bounds(true);
        let width = bounds[2] - bounds[0];
        let height = bounds[3] - bounds[1];
        let side = width.max(height);
        assert!(
            side.is_finite() && side > 0.0,
            "normalization requires nonzero finite bounds"
        );
        let offset = [
            (side - width) / 2.0 - bounds[0],
            (side - height) / 2.0 - bounds[1],
        ];
        self.transformed(|p| div(add(p, offset), side))
    }

    /// Exports a flattened path in the polygon's source coordinates.
    ///
    /// Coordinates are not constrained to `[0, 1]`; call [`Self::normalized`] first when a unit
    /// polygon is required. This is not renderer-facing: Rune's flattening tolerance is measured
    /// in points, so use [`Self::to_path_at_size`] for rendering.
    pub fn to_source_path(&self) -> Path {
        self.to_source_path_with_start_angle(0)
    }

    /// As [`Self::to_source_path`], with the source-compatible start-angle override.
    pub fn to_source_path_with_start_angle(&self, start_angle: i32) -> Path {
        path_from_cubics(&self.cubics, None, start_angle, self.center, false).unwrap_or_default()
    }

    /// Scales X and Y independently and centers the polygon's control-point bounds in `size`,
    /// matching `RoundedPolygon.toShape().createOutline`. Cubics are flattened only after sizing.
    pub fn to_path_at_size(&self, size: Point) -> Path {
        self.to_path_at_size_with_start_angle(size, 0)
    }

    /// As [`Self::to_path_at_size`], with the source-compatible start-angle override.
    pub fn to_path_at_size_with_start_angle(&self, size: Point, start_angle: i32) -> Path {
        self.sized_path(size, start_angle).unwrap_or_default()
    }

    fn sized_path(&self, size: Point, start_angle: i32) -> Result<Path, ShapeConversionError> {
        validate_size(size)?;
        path_from_cubics(&self.cubics, Some(size), start_angle, self.center, true)
    }

    /// Creates a nonzero-winding fill at the final drawing size.
    pub fn to_shape(&self, size: Point, color: Color) -> Shape {
        self.to_shape_with_start_angle(size, color, 0)
    }

    /// As [`Self::to_shape`], with the source-compatible start-angle override.
    pub fn to_shape_with_start_angle(&self, size: Point, color: Color, start_angle: i32) -> Shape {
        let path = self.to_path_at_size_with_start_angle(size, start_angle);
        Shape::new().fill_area(&Area::new(&path, FillRule::NonZero), color)
    }
}

#[derive(Clone, Copy)]
struct ProgressableFeature {
    progress: f32,
    feature_index: usize,
    representative: Point,
    convex: bool,
}

#[derive(Clone, Copy)]
struct MeasuredCubic {
    cubic: Cubic,
    start: f32,
    end: f32,
    size: f32,
}

impl MeasuredCubic {
    fn new(cubic: Cubic, start: f32, end: f32) -> Self {
        Self {
            cubic,
            start,
            end,
            size: measure_cubic(cubic),
        }
    }

    fn cut_at(&self, progress: f32) -> Option<(Self, Self)> {
        if self.end <= self.start || !self.size.is_finite() {
            return None;
        }
        let cut = progress.clamp(self.start, self.end);
        let relative = (cut - self.start) / (self.end - self.start);
        let t = cubic_cut_point(&self.cubic, relative * self.size);
        let (first, second) = self.cubic.split(t);
        Some((
            Self::new(first, self.start, cut),
            Self::new(second, cut, self.end),
        ))
    }
}

#[derive(Clone)]
struct MeasuredPolygon {
    features: Vec<ProgressableFeature>,
    cubics: Vec<MeasuredCubic>,
}

impl MeasuredPolygon {
    fn measure(polygon: &RoundedPolygon) -> Option<Self> {
        // The upstream polygon representation retains a point for an entirely
        // collapsed contour. Sampling a constant cubic can still round away
        // from that point, so check the retained geometry as well as its length.
        if polygon.cubics.iter().all(Cubic::zero_length) {
            return None;
        }
        let mut cubics = Vec::new();
        let mut feature_cubics = Vec::new();
        let mut outline = vec![0.0];
        let mut total = 0.0;
        for feature in &polygon.features {
            for (cubic_index, cubic) in feature.cubics.iter().enumerate() {
                if let Some(convex) = feature.convex
                    && cubic_index == feature.cubics.len() / 2
                {
                    let representative = mul(
                        add(
                            feature.cubics.first()?.anchor0,
                            feature.cubics.last()?.anchor1,
                        ),
                        0.5,
                    );
                    if !finite(representative) {
                        return None;
                    }
                    feature_cubics.push((cubics.len(), representative, convex));
                }
                total += measure_cubic(*cubic);
                cubics.push(*cubic);
                outline.push(total);
            }
        }
        if !total.is_finite() || total <= 0.0 {
            return None;
        }
        for distance in &mut outline {
            *distance /= total;
        }
        let features = feature_cubics
            .into_iter()
            .enumerate()
            .map(
                |(feature_index, (cubic_index, representative, convex))| ProgressableFeature {
                    progress: positive_modulo(
                        (outline[cubic_index] + outline[cubic_index + 1]) / 2.0,
                        1.0,
                    ),
                    feature_index,
                    representative,
                    convex,
                },
            )
            .collect();
        Self::with_outline(features, cubics, outline)
    }

    fn cut_and_shift(&self, cutting_point: f32) -> Option<Self> {
        if cutting_point < DISTANCE_EPSILON {
            return Some(self.clone());
        }
        let target_index = self
            .cubics
            .iter()
            .position(|cubic| (cubic.start..=cubic.end).contains(&cutting_point))?;
        let (before, after) = self.cubics[target_index].cut_at(cutting_point)?;
        let mut cubics = Vec::with_capacity(self.cubics.len() + 1);
        cubics.push(after.cubic);
        for index in 1..self.cubics.len() {
            cubics.push(self.cubics[(index + target_index) % self.cubics.len()].cubic);
        }
        cubics.push(before.cubic);
        let mut outline = Vec::with_capacity(self.cubics.len() + 2);
        for index in 0..self.cubics.len() + 2 {
            outline.push(match index {
                0 => 0.0,
                end if end == self.cubics.len() + 1 => 1.0,
                _ => positive_modulo(
                    self.cubics[(target_index + index - 1) % self.cubics.len()].end - cutting_point,
                    1.0,
                ),
            });
        }
        let features = self
            .features
            .iter()
            .map(|feature| ProgressableFeature {
                progress: positive_modulo(feature.progress - cutting_point, 1.0),
                ..*feature
            })
            .collect();
        Self::with_outline(features, cubics, outline)
    }

    fn with_outline(
        features: Vec<ProgressableFeature>,
        cubics: Vec<Cubic>,
        outline: Vec<f32>,
    ) -> Option<Self> {
        let mut measured = Vec::new();
        let mut start = 0.0;
        for (index, cubic) in cubics.into_iter().enumerate() {
            if outline[index + 1] - outline[index] > DISTANCE_EPSILON {
                measured.push(MeasuredCubic::new(cubic, start, outline[index + 1]));
                start = outline[index + 1];
            }
        }
        // Every interval can fall below the matcher's progress resolution.
        measured.last_mut()?.end = 1.0;
        Some(Self {
            features,
            cubics: measured,
        })
    }
}

fn measure_cubic(cubic: Cubic) -> f32 {
    let mut total = 0.0;
    let mut previous = cubic.anchor0;
    for i in 1..=3 {
        let point = cubic.point_on_curve(i as f32 / 3.0);
        total += length(sub(point, previous));
        previous = point;
    }
    total
}

fn cubic_cut_point(cubic: &Cubic, threshold: f32) -> f32 {
    if threshold <= 0.0 {
        return 0.0;
    }
    let mut remainder = threshold;
    let mut previous = cubic.anchor0;
    for i in 1..=3 {
        let progress = i as f32 / 3.0;
        let point = cubic.point_on_curve(progress);
        let segment = length(sub(point, previous));
        if segment >= remainder {
            return progress - (1.0 - remainder / segment) / 3.0;
        }
        remainder -= segment;
        previous = point;
    }
    1.0
}

#[derive(Clone, Copy)]
struct FeatureMatch {
    distance: f32,
    start: ProgressableFeature,
    end: ProgressableFeature,
}

fn feature_mapping(
    start: &[ProgressableFeature],
    end: &[ProgressableFeature],
) -> Option<DoubleMapper> {
    let mut candidates = Vec::new();
    for first in start {
        for second in end {
            if first.convex == second.convex {
                let delta = sub(first.representative, second.representative);
                let distance = dot(delta, delta);
                if !distance.is_finite() {
                    return None;
                }
                candidates.push(FeatureMatch {
                    distance,
                    start: *first,
                    end: *second,
                });
            }
        }
    }
    candidates.sort_by(|a, b| a.distance.total_cmp(&b.distance));
    let mut matches: Vec<(f32, f32)> = Vec::new();
    let mut used_start = vec![false; start.len()];
    let mut used_end = vec![false; end.len()];
    for candidate in candidates {
        let a = candidate.start;
        let b = candidate.end;
        if used_start[a.feature_index] || used_end[b.feature_index] {
            continue;
        }
        // Coincident vertices can give several corners the same progress.
        // Keep the closest match, just as for nearly coincident corners.
        let Err(insertion) = matches.binary_search_by(|pair| pair.0.total_cmp(&a.progress)) else {
            continue;
        };
        let count = matches.len();
        if count >= 1 {
            let before = matches[(insertion + count - 1) % count];
            let after = matches[insertion % count];
            if progress_distance(a.progress, before.0) <= DISTANCE_EPSILON
                || progress_distance(a.progress, after.0) <= DISTANCE_EPSILON
                || progress_distance(b.progress, before.1) <= DISTANCE_EPSILON
                || progress_distance(b.progress, after.1) <= DISTANCE_EPSILON
            {
                continue;
            }
            if count > 1 && !progress_in_range(b.progress, before.1, after.1) {
                continue;
            }
        }
        matches.insert(insertion, (a.progress, b.progress));
        used_start[a.feature_index] = true;
        used_end[b.feature_index] = true;
    }
    // An unmatched contour uses identity. A single distinct correspondence
    // also fixes its antipode, even if several candidates collapsed to it.
    if matches.is_empty() {
        matches.push((0.0, 0.0));
    }
    if let [(a, b)] = matches.as_slice() {
        matches.push((positive_modulo(a + 0.5, 1.0), positive_modulo(b + 0.5, 1.0)));
    }
    let (source, target) = matches.into_iter().unzip();
    Some(DoubleMapper { source, target })
}

#[derive(Clone)]
struct DoubleMapper {
    source: Vec<f32>,
    target: Vec<f32>,
}

impl DoubleMapper {
    fn map(&self, progress: f32) -> Option<f32> {
        linear_map(&self.source, &self.target, progress)
    }

    fn map_back(&self, progress: f32) -> Option<f32> {
        linear_map(&self.target, &self.source, progress)
    }
}

fn linear_map(source: &[f32], target: &[f32], progress: f32) -> Option<f32> {
    let index = (0..source.len())
        .find(|&i| progress_in_range(progress, source[i], source[(i + 1) % source.len()]))?;
    let next = (index + 1) % source.len();
    let source_size = positive_modulo(source[next] - source[index], 1.0);
    let target_size = positive_modulo(target[next] - target[index], 1.0);
    let position = if source_size < 0.001 {
        0.5
    } else {
        positive_modulo(progress - source[index], 1.0) / source_size
    };
    Some(positive_modulo(target[index] + target_size * position, 1.0))
}

fn progress_in_range(progress: f32, from: f32, to: f32) -> bool {
    if to >= from {
        (from..=to).contains(&progress)
    } else {
        progress >= from || progress <= to
    }
}

fn progress_distance(a: f32, b: f32) -> f32 {
    (a - b).abs().min(1.0 - (a - b).abs())
}

fn positive_modulo(value: f32, modulo: f32) -> f32 {
    (value % modulo + modulo) % modulo
}

/// A polygon morph built with AndroidX's measured-feature mapping and cubic splitting.
#[derive(Clone, Debug, PartialEq)]
pub struct Morph {
    matched: Vec<(Cubic, Cubic)>,
    bounds: [[f32; 4]; 2],
    max_bounds: [f32; 4],
}

impl Morph {
    /// Matches corners by convexity and proximity, then aligns and splits their measured cubics.
    ///
    /// # Panics
    /// Panics if either contour is degenerate or the match cannot be represented.
    /// Use [`Self::try_new`] for input from outside the catalog.
    pub fn new(start: &RoundedPolygon, end: &RoundedPolygon) -> Self {
        Self::try_new(start, end).expect("morph requires two measurable, finite contours")
    }

    /// Matches two contours, rejecting collapsed geometry, unrepresentable
    /// distances and contours with no intervals at the matcher's resolution.
    pub fn try_new(
        start: &RoundedPolygon,
        end: &RoundedPolygon,
    ) -> Result<Self, ShapeConversionError> {
        let bounds = [true, false].map(|approximate| {
            union_bounds(
                start.calculate_bounds(approximate),
                end.calculate_bounds(approximate),
            )
        });
        let max_bounds = union_bounds(start.calculate_max_bounds(), end.calculate_max_bounds());
        if !bounds
            .into_iter()
            .flatten()
            .chain(max_bounds)
            .all(f32::is_finite)
        {
            return Err(ShapeConversionError::InvalidPath);
        }
        let matched = Self::match_cubics(start, end).ok_or(ShapeConversionError::InvalidPath)?;
        Ok(Self {
            matched,
            bounds,
            max_bounds,
        })
    }

    fn match_cubics(start: &RoundedPolygon, end: &RoundedPolygon) -> Option<Vec<(Cubic, Cubic)>> {
        let start = MeasuredPolygon::measure(start)?;
        let end = MeasuredPolygon::measure(end)?;
        let feature_map = feature_mapping(&start.features, &end.features)?;
        let end_cut = feature_map.map(0.0)?;
        let end = end.cut_and_shift(end_cut)?;
        let mut start_index = 0;
        let mut end_index = 0;
        let mut start_cubic = start.cubics.get(start_index).copied();
        start_index += 1;
        let mut end_cubic = end.cubics.get(end_index).copied();
        end_index += 1;
        let mut matched = Vec::new();
        while let (Some(a), Some(b)) = (start_cubic, end_cubic) {
            let a_end = if start_index == start.cubics.len() {
                1.0
            } else {
                a.end
            };
            let b_end = if end_index == end.cubics.len() {
                1.0
            } else {
                feature_map.map_back(positive_modulo(b.end + end_cut, 1.0))?
            };
            let next_progress = a_end.min(b_end);
            let (a_segment, next_a) = if a_end > next_progress + ANGLE_EPSILON {
                let (first, second) = a.cut_at(next_progress)?;
                (first, Some(second))
            } else {
                let next = start.cubics.get(start_index).copied();
                start_index += 1;
                (a, next)
            };
            let (b_segment, next_b) = if b_end > next_progress + ANGLE_EPSILON {
                let cut = positive_modulo(feature_map.map(next_progress)? - end_cut, 1.0);
                let (first, second) = b.cut_at(cut)?;
                (first, Some(second))
            } else {
                let next = end.cubics.get(end_index).copied();
                end_index += 1;
                (b, next)
            };
            if !a_segment
                .cubic
                .points()
                .into_iter()
                .chain(b_segment.cubic.points())
                .all(finite)
            {
                return None;
            }
            matched.push((a_segment.cubic, b_segment.cubic));
            start_cubic = next_a;
            end_cubic = next_b;
        }
        (start_cubic.is_none() && end_cubic.is_none() && !matched.is_empty()).then_some(matched)
    }

    /// The upstream linear cubic interpolation, including an exactly closed final anchor.
    /// Progress is not clamped, so values outside `0..=1` can be used for overshoot.
    /// Returns an empty contour for invalid samples. See [`Self::try_as_cubics`].
    pub fn as_cubics(&self, progress: f32) -> Vec<Cubic> {
        self.try_as_cubics(progress).unwrap_or_default()
    }

    /// Accepts finite overshoot provided every interpolated coordinate is finite.
    pub fn try_as_cubics(&self, progress: f32) -> Result<Vec<Cubic>, ShapeConversionError> {
        if !progress.is_finite() {
            return Err(ShapeConversionError::InvalidProgress);
        }
        let mut cubics = Vec::with_capacity(self.matched.len());
        for (a, b) in &self.matched {
            let cubic = Cubic::new(
                interpolate(a.anchor0, b.anchor0, progress),
                interpolate(a.control0, b.control0, progress),
                interpolate(a.control1, b.control1, progress),
                interpolate(a.anchor1, b.anchor1, progress),
            );
            if !cubic.points().into_iter().all(finite) {
                return Err(ShapeConversionError::InvalidPath);
            }
            cubics.push(cubic);
        }
        let (last, rest) = cubics
            .split_last_mut()
            .ok_or(ShapeConversionError::InvalidPath)?;
        last.anchor1 = rest.first().map_or(last.anchor0, |first| first.anchor0);
        Ok(cubics)
    }

    pub fn matched_cubics(&self) -> &[(Cubic, Cubic)] {
        &self.matched
    }

    /// Returns the union of the start and end polygon bounds.
    pub fn calculate_bounds(&self, approximate: bool) -> [f32; 4] {
        let index = usize::from(!approximate);
        self.bounds[index]
    }

    /// Returns the union of the start and end polygons' sampled rotation-bounds estimates.
    pub fn calculate_max_bounds(&self) -> [f32; 4] {
        self.max_bounds
    }

    /// Exports a flattened interpolated path in the morph's source coordinates.
    ///
    /// Coordinates are not constrained to `[0, 1]`; normalize the input polygons before creating
    /// the morph when unit coordinates are required. This is not renderer-facing: Rune's
    /// flattening tolerance is measured in points, so use [`Self::to_path_at_size`] for rendering.
    pub fn to_source_path(&self, progress: f32) -> Path {
        self.to_source_path_with_start_angle(progress, 0)
    }

    /// As [`Self::to_source_path`], with the source-compatible start-angle override.
    pub fn to_source_path_with_start_angle(&self, progress: f32, start_angle: i32) -> Path {
        path_from_cubics(
            &self.as_cubics(progress),
            None,
            start_angle,
            [0.0, 0.0],
            false,
        )
        .unwrap_or_default()
    }

    /// Scales the interpolated source coordinates before Rune flattens them, preserving their
    /// translation relative to the source origin.
    pub fn to_path_at_size(&self, progress: f32, size: Point) -> Path {
        self.to_path_at_size_with_start_angle(progress, size, 0)
    }

    /// As [`Self::to_path_at_size`], with the source-compatible start-angle override.
    pub fn to_path_at_size_with_start_angle(
        &self,
        progress: f32,
        size: Point,
        start_angle: i32,
    ) -> Path {
        self.sized_path(progress, size, start_angle)
            .unwrap_or_default()
    }

    fn sized_path(
        &self,
        progress: f32,
        size: Point,
        start_angle: i32,
    ) -> Result<Path, ShapeConversionError> {
        validate_size(size)?;
        let cubics = self.try_as_cubics(progress)?;
        path_from_cubics(&cubics, Some(size), start_angle, [0.0, 0.0], false)
    }
}

/// Stable names and ordering for every entry in the pinned Material shape catalog.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum MaterialShapes {
    Circle,
    Square,
    Slanted,
    Arch,
    Fan,
    Arrow,
    SemiCircle,
    Oval,
    Pill,
    Triangle,
    Diamond,
    ClamShell,
    Pentagon,
    Gem,
    Sunny,
    VerySunny,
    Cookie4Sided,
    Cookie6Sided,
    Cookie7Sided,
    Cookie9Sided,
    Cookie12Sided,
    Ghostish,
    Clover4Leaf,
    Clover8Leaf,
    Burst,
    SoftBurst,
    Boom,
    SoftBoom,
    Flower,
    Puffy,
    PuffyDiamond,
    PixelCircle,
    PixelTriangle,
    Bun,
    Heart,
}

impl MaterialShapes {
    #[rustfmt::skip]
    pub const ALL: [Self; 35] = [
        Self::Circle, Self::Square, Self::Slanted, Self::Arch, Self::Fan,
        Self::Arrow, Self::SemiCircle, Self::Oval, Self::Pill, Self::Triangle,
        Self::Diamond, Self::ClamShell, Self::Pentagon, Self::Gem, Self::Sunny,
        Self::VerySunny, Self::Cookie4Sided, Self::Cookie6Sided, Self::Cookie7Sided,
        Self::Cookie9Sided, Self::Cookie12Sided, Self::Ghostish, Self::Clover4Leaf,
        Self::Clover8Leaf, Self::Burst, Self::SoftBurst, Self::Boom, Self::SoftBoom,
        Self::Flower, Self::Puffy, Self::PuffyDiamond, Self::PixelCircle,
        Self::PixelTriangle, Self::Bun, Self::Heart,
    ];

    #[rustfmt::skip]
    pub const fn name(self) -> &'static str {
        [
            "Circle", "Square", "Slanted", "Arch", "Fan",
            "Arrow", "SemiCircle", "Oval", "Pill", "Triangle",
            "Diamond", "ClamShell", "Pentagon", "Gem", "Sunny",
            "VerySunny", "Cookie4Sided", "Cookie6Sided", "Cookie7Sided",
            "Cookie9Sided", "Cookie12Sided", "Ghostish", "Clover4Leaf",
            "Clover8Leaf", "Burst", "SoftBurst", "Boom", "SoftBoom",
            "Flower", "Puffy", "PuffyDiamond", "PixelCircle",
            "PixelTriangle", "Bun", "Heart",
        ][self as usize]
    }

    /// Lazily cached, normalized cubic geometry, as in the source catalog getters.
    pub fn polygon(self) -> &'static RoundedPolygon {
        static CATALOG: [OnceLock<RoundedPolygon>; 35] = [const { OnceLock::new() }; 35];
        CATALOG[self as usize].get_or_init(|| self.unnormalized().normalized())
    }

    #[rustfmt::skip]
    fn unnormalized(self) -> RoundedPolygon {
        macro_rules! recipe {
            ($repetitions:expr, $mirroring:expr; $(($x:expr,$y:expr,$r:expr,$s:expr)),+ $(,)?) => {
                custom(&[$(vertex($x,$y,$r,$s)),+], $repetitions, $mirroring)
            };
        }
        match self {
            Self::Circle => circle(10),
            Self::Square => rectangle(1.0, 1.0, [round(0.3); 4]),
            Self::Slanted => recipe!(2, false; (0.926,0.970,0.189,0.811), (-0.021,0.967,0.187,0.057)),
            Self::Arch => regular(4, 1.0, &[round(1.0), round(1.0), round(0.2), round(0.2)])
                .transformed(|p| rotate_matrix(p, -135.0)),
            Self::Fan => recipe!(1, false; (1.004,1.000,0.148,0.417), (0.000,1.000,0.151,0.0), (0.000,-0.003,0.148,0.0), (0.978,0.020,0.803,0.0)),
            Self::Arrow => recipe!(1, false; (0.500,0.892,0.313,0.0), (-0.216,1.050,0.207,0.0), (0.499,-0.160,0.215,1.000), (1.225,1.060,0.211,0.0)),
            Self::SemiCircle => {
                rectangle(1.6, 1.0, [round(0.2), round(0.2), round(1.0), round(1.0)])
            }
            Self::Oval => circle(8)
                .transformed(|p| [p[0], p[1] * 0.64])
                .transformed(|p| rotate_matrix(p, -45.0)),
            Self::Pill => recipe!(2, true; (0.961,0.039,0.426,0.0), (1.001,0.428,0.0,0.0), (1.000,0.609,1.000,0.0)),
            Self::Triangle => regular(3, 1.0, &[round(0.2); 3])
                .transformed(|p| rotate_matrix(p, -90.0)),
            Self::Diamond => recipe!(2, false; (0.500,1.096,0.151,0.524), (0.040,0.500,0.159,0.0)),
            Self::ClamShell => recipe!(2, false; (0.171,0.841,0.159,0.0), (-0.020,0.500,0.140,0.0), (0.170,0.159,0.159,0.0)),
            Self::Pentagon => recipe!(1, true; (0.500,-0.009,0.172,0.0), (1.030,0.365,0.164,0.0), (0.828,0.970,0.169,0.0)),
            Self::Gem => recipe!(1, true; (0.499,1.023,0.241,0.778), (-0.005,0.792,0.208,0.0), (0.073,0.258,0.228,0.0), (0.433,-0.000,0.491,0.0)),
            Self::Sunny => star(8, 0.8, round(0.15)),
            Self::VerySunny => recipe!(8, false; (0.500,1.080,0.085,0.0), (0.358,0.843,0.085,0.0)),
            Self::Cookie4Sided => recipe!(4, false; (1.237,1.236,0.258,0.0), (0.500,0.918,0.233,0.0)),
            Self::Cookie6Sided => recipe!(6, false; (0.723,0.884,0.394,0.0), (0.500,1.099,0.398,0.0)),
            Self::Cookie7Sided => star(7, 0.75, round(0.5))
                .transformed(|p| rotate_matrix(p, -90.0)),
            Self::Cookie9Sided => star(9, 0.8, round(0.5))
                .transformed(|p| rotate_matrix(p, -90.0)),
            Self::Cookie12Sided => star(12, 0.8, round(0.5))
                .transformed(|p| rotate_matrix(p, -90.0)),
            Self::Ghostish => recipe!(1, true; (0.500,0.0,1.000,0.0), (1.0,0.0,1.000,0.0), (1.0,1.140,0.254,0.106), (0.575,0.906,0.253,0.0)),
            Self::Clover4Leaf => recipe!(4, true; (0.500,0.074,0.0,0.0), (0.725,-0.099,0.476,0.0)),
            Self::Clover8Leaf => recipe!(8, false; (0.500,0.036,0.0,0.0), (0.758,-0.101,0.209,0.0)),
            Self::Burst => recipe!(12, false; (0.500,-0.006,0.006,0.0), (0.592,0.158,0.006,0.0)),
            Self::SoftBurst => recipe!(10, false; (0.193,0.277,0.053,0.0), (0.176,0.055,0.053,0.0)),
            Self::Boom => recipe!(15, false; (0.457,0.296,0.007,0.0), (0.500,-0.051,0.007,0.0)),
            Self::SoftBoom => recipe!(16, true; (0.733,0.454,0.0,0.0), (0.839,0.437,0.532,0.0), (0.949,0.449,0.439,1.000), (0.998,0.478,0.174,0.0)),
            Self::Flower => recipe!(8, true; (0.370,0.187,0.0,0.0), (0.416,0.049,0.381,0.0), (0.479,0.001,0.095,0.0)),
            Self::Puffy => recipe!(2, true; (0.500,0.053,0.0,0.0), (0.545,-0.040,0.405,0.0), (0.670,-0.035,0.426,0.0), (0.717,0.066,0.574,0.0), (0.722,0.128,0.0,0.0), (0.777,0.002,0.360,0.0), (0.914,0.149,0.660,0.0), (0.926,0.289,0.660,0.0), (0.881,0.346,0.0,0.0), (0.940,0.344,0.126,0.0), (1.003,0.437,0.255,0.0)).transformed(|p| [p[0], p[1] * 0.742]),
            Self::PuffyDiamond => recipe!(4, true; (0.870,0.130,0.146,0.0), (0.818,0.357,0.0,0.0), (1.000,0.332,0.853,0.0)),
            Self::PixelCircle => recipe!(2, true; (0.500,0.000,0.0,0.0), (0.704,0.000,0.0,0.0), (0.704,0.065,0.0,0.0), (0.843,0.065,0.0,0.0), (0.843,0.148,0.0,0.0), (0.926,0.148,0.0,0.0), (0.926,0.296,0.0,0.0), (1.000,0.296,0.0,0.0)),
            Self::PixelTriangle => recipe!(1, true; (0.110,0.500,0.0,0.0), (0.113,0.000,0.0,0.0), (0.287,0.000,0.0,0.0), (0.287,0.087,0.0,0.0), (0.421,0.087,0.0,0.0), (0.421,0.170,0.0,0.0), (0.560,0.170,0.0,0.0), (0.560,0.265,0.0,0.0), (0.674,0.265,0.0,0.0), (0.675,0.344,0.0,0.0), (0.789,0.344,0.0,0.0), (0.789,0.439,0.0,0.0), (0.888,0.439,0.0,0.0)),
            Self::Bun => recipe!(2, true; (0.796,0.500,0.0,0.0), (0.853,0.518,1.0,0.0), (0.992,0.631,1.0,0.0), (0.968,1.000,1.0,0.0)),
            Self::Heart => recipe!(1, true; (0.500,0.268,0.016,0.0), (0.792,-0.066,0.958,0.0), (1.064,0.276,1.000,0.0), (0.501,0.946,0.129,0.0)),
        }
    }
}

struct RoundedCorner {
    previous: Point,
    vertex: Point,
    next: Point,
    d1: Point,
    d2: Point,
    radius: f32,
    smoothing: f32,
    round_cut: f32,
}

impl RoundedCorner {
    fn new(previous: Point, vertex: Point, next: Point, rounding: CornerRounding) -> Self {
        let v1 = sub(previous, vertex);
        let v2 = sub(next, vertex);
        let l1 = length(v1);
        let l2 = length(v2);
        if l1 > 0.0 && l2 > 0.0 {
            let d1 = div(v1, l1);
            let d2 = div(v2, l2);
            let cosine = dot(d1, d2);
            let sine = (1.0 - cosine * cosine).sqrt();
            Self {
                previous,
                vertex,
                next,
                d1,
                d2,
                radius: rounding.radius,
                smoothing: rounding.smoothing,
                round_cut: if sine > 1e-3 {
                    rounding.radius * (cosine + 1.0) / sine
                } else {
                    0.0
                },
            }
        } else {
            Self {
                previous,
                vertex,
                next,
                d1: [0.0; 2],
                d2: [0.0; 2],
                radius: 0.0,
                smoothing: 0.0,
                round_cut: 0.0,
            }
        }
    }

    fn expected_cut(&self) -> f32 {
        (1.0 + self.smoothing) * self.round_cut
    }

    fn actual_smoothing(&self, allowed_cut: f32) -> f32 {
        if allowed_cut > self.expected_cut() {
            self.smoothing
        } else if allowed_cut > self.round_cut {
            self.smoothing * (allowed_cut - self.round_cut) / (self.expected_cut() - self.round_cut)
        } else {
            0.0
        }
    }

    fn cubics(&self, allowed: [f32; 2]) -> Vec<Cubic> {
        let cut = allowed[0].min(allowed[1]);
        if self.round_cut < DISTANCE_EPSILON
            || cut < DISTANCE_EPSILON
            || self.radius < DISTANCE_EPSILON
        {
            return vec![Cubic::straight_line(self.vertex, self.vertex)];
        }
        let actual_cut = cut.min(self.round_cut);
        let radius = self.radius * actual_cut / self.round_cut;
        let center_distance = (radius * radius + actual_cut * actual_cut).sqrt();
        let center = add(
            self.vertex,
            mul(direction(div(add(self.d1, self.d2), 2.0)), center_distance),
        );
        let intersection0 = add(self.vertex, mul(self.d1, actual_cut));
        let intersection2 = add(self.vertex, mul(self.d2, actual_cut));
        let flank0 = self.flanking_curve(
            actual_cut,
            self.actual_smoothing(allowed[0]),
            self.previous,
            intersection0,
            intersection2,
            center,
            radius,
        );
        let flank2 = self
            .flanking_curve(
                actual_cut,
                self.actual_smoothing(allowed[1]),
                self.next,
                intersection2,
                intersection0,
                center,
                radius,
            )
            .reversed();
        vec![
            flank0,
            Cubic::circular_arc(center, flank0.anchor1, flank2.anchor0),
            flank2,
        ]
    }

    #[allow(clippy::too_many_arguments)]
    fn flanking_curve(
        &self,
        cut: f32,
        smoothing: f32,
        side_start: Point,
        intersection: Point,
        other_intersection: Point,
        center: Point,
        radius: f32,
    ) -> Cubic {
        let side_direction = direction(sub(side_start, self.vertex));
        let curve_start = add(self.vertex, mul(mul(side_direction, cut), 1.0 + smoothing));
        let p = interpolate(
            intersection,
            div(add(intersection, other_intersection), 2.0),
            smoothing,
        );
        let curve_end = add(center, mul(direction(sub(p, center)), radius));
        let tangent = rotate90(sub(curve_end, center));
        let rotated_tangent = rotate90(tangent);
        let denominator = dot(side_direction, rotated_tangent);
        let numerator = dot(sub(curve_end, side_start), rotated_tangent);
        let anchor_end = if denominator.abs() < DISTANCE_EPSILON
            || denominator.abs() < DISTANCE_EPSILON * numerator.abs()
        {
            intersection
        } else {
            add(side_start, mul(side_direction, numerator / denominator))
        };
        Cubic::new(
            curve_start,
            div(add(curve_start, mul(anchor_end, 2.0)), 3.0),
            anchor_end,
            curve_end,
        )
    }
}

fn validate_size(size: Point) -> Result<(), ShapeConversionError> {
    if !finite(size) || size[0] <= 0.0 || size[1] <= 0.0 {
        return Err(ShapeConversionError::InvalidBounds);
    }
    Ok(())
}

fn path_from_cubics(
    cubics: &[Cubic],
    size: Option<Point>,
    start_angle: i32,
    pivot: Point,
    center_bounds: bool,
) -> Result<Path, ShapeConversionError> {
    let anchor = cubics
        .first()
        .ok_or(ShapeConversionError::InvalidPath)?
        .anchor0;
    let rotation = if start_angle == 0 {
        None
    } else {
        let first = sub(anchor, pivot);
        if !finite(first) {
            return Err(ShapeConversionError::InvalidPath);
        }
        let angle = (f64::from(first[1].atan2(first[0])) * 180.0 / std::f64::consts::PI) as f32;
        Some(-angle + start_angle as f32)
    };
    let transform = |point: Point| {
        let point = rotation.map_or(point, |degrees| rotate_matrix(point, degrees));
        size.map_or(point, |size| [point[0] * size[0], point[1] * size[1]])
    };
    let first = transform(anchor);
    let mut bounds = [first[0], first[1], first[0], first[1]];
    for cubic in cubics {
        for point in cubic.transformed(&transform).points() {
            if !finite(point) {
                return Err(ShapeConversionError::InvalidPath);
            }
            include_point(&mut bounds, point);
        }
    }
    let offset = size.filter(|_| center_bounds).map_or([0.0; 2], |size| {
        [
            size[0] / 2.0 - (bounds[0] + bounds[2]) / 2.0,
            size[1] / 2.0 - (bounds[1] + bounds[3]) / 2.0,
        ]
    });
    // Translation can still overflow or collapse the control bounds. Rune
    // uses squared f32 distances when choosing the cubic flattening steps.
    let min = add([bounds[0], bounds[1]], offset);
    let max = add([bounds[2], bounds[3]], offset);
    let extent = sub(max, min);
    if extent[0] <= 0.0 || extent[1] <= 0.0 || !dot(extent, extent).is_finite() {
        return Err(ShapeConversionError::InvalidPath);
    }
    let mut path = Path::new().move_to(add(first, offset));
    for cubic in cubics {
        let cubic = cubic.transformed(&transform);
        path = path.cubic_to(
            add(cubic.control0, offset),
            add(cubic.control1, offset),
            add(cubic.anchor1, offset),
        );
    }
    Ok(path.close())
}

#[derive(Clone, Copy)]
struct Vertex {
    position: Point,
    rounding: CornerRounding,
}

fn vertex(x: f32, y: f32, radius: f32, smoothing: f32) -> Vertex {
    Vertex {
        position: [x, y],
        rounding: CornerRounding::new(radius, smoothing),
    }
}

fn custom(points: &[Vertex], repetitions: usize, mirroring: bool) -> RoundedPolygon {
    let center = [0.5, 0.5];
    let mut actual = Vec::new();
    if mirroring {
        let angles: Vec<_> = points
            .iter()
            .map(|p| {
                let p = sub(p.position, center);
                p[1].atan2(p[0]) * 180.0 / PI
            })
            .collect();
        let distances: Vec<_> = points
            .iter()
            .map(|p| length(sub(p.position, center)))
            .collect();
        let actual_repetitions = repetitions * 2;
        let section_angle = 360.0 / actual_repetitions as f32;
        for repetition in 0..actual_repetitions {
            for index in 0..points.len() {
                let i = if repetition % 2 == 0 {
                    index
                } else {
                    points.len() - 1 - index
                };
                if i > 0 || repetition % 2 == 0 {
                    let angle = section_angle * repetition as f32
                        + if repetition % 2 == 0 {
                            angles[i]
                        } else {
                            section_angle - angles[i] + 2.0 * angles[0]
                        };
                    let radians = radians(angle);
                    actual.push(Vertex {
                        position: add(mul([radians.cos(), radians.sin()], distances[i]), center),
                        rounding: points[i].rounding,
                    });
                }
            }
        }
    } else {
        for i in 0..points.len() * repetitions {
            let point = points[i % points.len()];
            actual.push(Vertex {
                position: add(
                    rotate(
                        sub(point.position, center),
                        (i / points.len()) as f32 * 360.0 / repetitions as f32,
                    ),
                    center,
                ),
                rounding: point.rounding,
            });
        }
    }
    RoundedPolygon::from_vertices(
        &actual.iter().map(|p| p.position).collect::<Vec<_>>(),
        &actual.iter().map(|p| p.rounding).collect::<Vec<_>>(),
        center,
    )
}

fn regular(count: usize, radius: f32, rounding: &[CornerRounding]) -> RoundedPolygon {
    let vertices: Vec<_> = (0..count)
        .map(|i| {
            let angle = PI / count as f32 * 2.0 * i as f32;
            mul([angle.cos(), angle.sin()], radius)
        })
        .collect();
    RoundedPolygon::from_vertices(&vertices, rounding, [0.0, 0.0])
}

fn circle(count: usize) -> RoundedPolygon {
    regular(
        count,
        1.0 / (PI / count as f32).cos(),
        &vec![round(1.0); count],
    )
}

fn rectangle(width: f32, height: f32, rounding: [CornerRounding; 4]) -> RoundedPolygon {
    let x = width / 2.0;
    let y = height / 2.0;
    RoundedPolygon::from_vertices(&[[x, y], [-x, y], [-x, -y], [x, -y]], &rounding, [0.0, 0.0])
}

fn star(count: usize, inner_radius: f32, rounding: CornerRounding) -> RoundedPolygon {
    let vertices: Vec<_> = (0..count * 2)
        .map(|i| {
            let angle = if i % 2 == 0 {
                PI / count as f32 * 2.0 * (i / 2) as f32
            } else {
                PI / count as f32 * i as f32
            };
            mul(
                [angle.cos(), angle.sin()],
                if i % 2 == 0 { 1.0 } else { inner_radius },
            )
        })
        .collect();
    RoundedPolygon::from_vertices(&vertices, &vec![rounding; vertices.len()], [0.0, 0.0])
}

fn round(radius: f32) -> CornerRounding {
    CornerRounding::new(radius, 0.0)
}
fn finite(p: Point) -> bool {
    p.into_iter().all(f32::is_finite)
}
fn near(a: Point, b: Point) -> bool {
    (a[0] - b[0]).abs() < DISTANCE_EPSILON && (a[1] - b[1]).abs() < DISTANCE_EPSILON
}
fn add(a: Point, b: Point) -> Point {
    [a[0] + b[0], a[1] + b[1]]
}
fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}
fn mul(p: Point, scale: f32) -> Point {
    [p[0] * scale, p[1] * scale]
}
fn div(p: Point, scale: f32) -> Point {
    [p[0] / scale, p[1] / scale]
}
fn dot(a: Point, b: Point) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}
fn length(p: Point) -> f32 {
    dot(p, p).sqrt()
}
fn direction(p: Point) -> Point {
    let distance = length(p);
    assert!(distance > 0.0, "direction requires a nonzero vector");
    div(p, distance)
}
fn rotate90(p: Point) -> Point {
    [-p[1], p[0]]
}
fn radians(degrees: f32) -> f32 {
    degrees / 360.0 * 2.0 * PI
}
fn rotate(p: Point, degrees: f32) -> Point {
    let angle = radians(degrees);
    [
        p[0] * angle.cos() - p[1] * angle.sin(),
        p[0] * angle.sin() + p[1] * angle.cos(),
    ]
}
fn rotate_matrix(p: Point, degrees: f32) -> Point {
    let angle = f64::from(degrees) * (std::f64::consts::PI / 180.0);
    let (sin, cos) = (angle.sin() as f32, angle.cos() as f32);
    [p[0] * cos - p[1] * sin, p[0] * sin + p[1] * cos]
}
fn interpolate(a: Point, b: Point, t: f32) -> Point {
    [((1.0 - t) * a[0]) + t * b[0], ((1.0 - t) * a[1]) + t * b[1]]
}
fn include_point(bounds: &mut [f32; 4], point: Point) {
    bounds[0] = bounds[0].min(point[0]);
    bounds[1] = bounds[1].min(point[1]);
    bounds[2] = bounds[2].max(point[0]);
    bounds[3] = bounds[3].max(point[1]);
}
fn union_bounds(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}
