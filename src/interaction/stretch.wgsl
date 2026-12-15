// Copyright (C) 2021 The Android Open Source Project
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

// WGSL port of libs/hwui/effects/StretchEffect.cpp (AOSP android-15.0.0_r1).
// Distance from the opposite edge in full viewport units.
fn stretch_distance(distance: f32, amount: f32) -> f32 {
    if (distance < 0.0) {
        return distance;
    }
    let intensity = amount * mix(1.0, distance, 0.7);
    return distance / (1.0 + intensity);
}

fn stretch_axis(pos: f32, stretch: f32, lo: f32, hi: f32) -> f32 {
    if (stretch == 0.0) {
        return pos;
    }

    // Rune can capture only part of the viewport. Anchor the same curve at
    // the nearest captured point so clamping never repeats a strip of pixels.
    let from_start = stretch > 0.0;
    let anchor = clamp(select(1.0, 0.0, from_start), lo, hi);
    let span = select(anchor, 1.0 - anchor, from_start);
    let offset = select(pos, 1.0 - pos, from_start);
    let amount = abs(stretch);
    let source = stretch_distance(span, amount) - stretch_distance(offset, amount);
    return select(anchor - source, anchor + source, from_start);
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let stretch = u_rune.params[0].xy;
    // Keep Rune's layer padding intact. Sampling stretched content there would
    // paint past the opposite edge of an inset viewport.
    if (all(stretch == vec2<f32>(0.0)) || any(in.uv < vec2<f32>(0.0)) || any(in.uv > vec2<f32>(1.0))) {
        return textureLoad(t_src, vec2<i32>(in.pos.xy), 0);
    }
    let lo = u_rune.layer_offset / u_rune.pixel_size;
    let hi = (u_rune.layer_offset + u_rune.layer_size) / u_rune.pixel_size;
    let uv = vec2<f32>(
        stretch_axis(in.uv.x, stretch.x, lo.x, hi.x),
        stretch_axis(in.uv.y, stretch.y, lo.y, hi.y),
    );
    return textureSampleLevel(t_src, s_src, rune_src_uv(uv), 0.0);
}
