// Copyright 2024 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Deterministic checks derived from the pinned LoadingIndicator.kt,
//! FloatSpringSpec/SpringSimulation/SpringEstimation and graphics-shapes Morph.
//! These establish animation/geometry behavior, not rasterization equivalence.

use super::*;

fn indeterminate() -> Sequence {
    build_sequence(
        &LoadingIndicatorDefaults::indeterminate_indicator_polygons(),
        true,
    )
    .unwrap()
}

fn trace(sequence: &Sequence, frames: &[u64]) -> Vec<Sample> {
    let mut animation = MorphAnimation::INITIAL;
    frames
        .iter()
        .map(|&millis| {
            let (next, sample) = animation
                .advance(sequence, Duration::from_millis(millis))
                .unwrap();
            animation = next;
            sample
        })
        .collect()
}

fn regular_sample(sequence: &Sequence, millis: u64) -> Sample {
    let mut frames = Vec::new();
    for start in (0..=millis).step_by(650) {
        frames.push(start);
        if start + 297 <= millis {
            frames.push(start + 297);
        }
    }
    frames.push(millis);
    *trace(sequence, &frames).last().unwrap()
}

#[test]
fn dropped_frames_do_not_replay_morphs_that_never_started() {
    let sequence = indeterminate();
    let samples = trace(&sequence, &[0, 300, 1000, 1100]);
    assert_eq!(samples[1].index, 1);
    assert_eq!(samples[1].progress, 0.0);
    assert_eq!(samples[2].index, 1);
    assert_eq!(samples[2].progress, 0.0);
    assert_eq!(samples[3].index, 1);
    near(samples[3].progress, reference_spring(100));
}

#[test]
fn late_restart_begins_at_actual_frame_instead_of_scheduled_deadline() {
    let sequence = indeterminate();
    let samples = trace(&sequence, &[0, 300, 656, 756]);
    assert_eq!(samples[2].index, 1);
    assert_eq!(samples[2].progress, 0.0);
    near(samples[3].progress, reference_spring(100));
}

fn near(actual: f32, expected: f32) {
    assert!(
        (actual - expected).abs() <= 0.000_03,
        "actual {actual}, expected {expected}"
    );
}

fn near_rotation(actual: f32, expected: f32) {
    // Independent millisecond-vs-nanosecond tween arithmetic can differ by
    // one f32 ULP at the top of the rotation range.
    assert!(
        (actual - expected).abs() <= 0.000_1,
        "{actual} != {expected}"
    );
}

// Closed-form solution for the reference mass-one, underdamped spring. Derive
// independently rather than calling the animation implementation under test.
fn reference_spring(millis: u64) -> f32 {
    let damping = f64::from(0.6_f32);
    let frequency = 200.0_f64.sqrt();
    let damped = frequency * (1.0 - damping * damping).sqrt();
    let t = millis as f64 / 1000.0;
    (1.0 - (-damping * frequency * t).exp()
        * ((damped * t).cos() + damping * frequency / damped * (damped * t).sin())) as f32
}

#[test]
fn spring_samples_and_completion_follow_reference_not_a_650_ms_tween() {
    let sequence = indeterminate();
    // SpringEstimation's normalized displacement is 1 / 0.1 = 10. Its
    // underdamped envelope ends at floor(ln(10 / sqrt(1 - .6²)) / (.6√200)).
    assert_eq!(sequence.spring.duration(), Duration::from_millis(297));
    for millis in [0, 16, 50, 100, 150, 200, 250, 296] {
        let sample = regular_sample(&sequence, millis);
        assert_eq!(sample.index, 0);
        near(sample.progress, reference_spring(millis));
    }
    assert!(reference_spring(296) > 1.0);
    for (millis, expected) in [
        (100, 0.527_367_5),
        (200, 1.011_090_8),
        (250, 1.086_345_8),
        (296, 1.091_920_5),
    ] {
        near(regular_sample(&sequence, millis).progress, expected);
    }
}

#[test]
fn completion_advances_immediately_then_holds_until_next_interval() {
    let sequence = indeterminate();
    let before = regular_sample(&sequence, 296);
    assert_eq!(before.index, 0);
    assert!(before.progress > 1.0);
    for millis in [297, 400, 649, 650] {
        let sample = regular_sample(&sequence, millis);
        assert_eq!(sample.index, 1, "at {millis} ms");
        assert_eq!(sample.progress, 0.0, "at {millis} ms");
    }
    let next = regular_sample(&sequence, 666);
    assert_eq!(next.index, 1);
    near(next.progress, reference_spring(16));
}

#[test]
fn morph_target_rotation_wraps_at_four_quarters_like_reference() {
    let sequence = indeterminate();
    for step in 0..28_u64 {
        let elapsed = Duration::from_millis(step * 650);
        let sample = regular_sample(&sequence, step * 650);
        let global = (elapsed.as_nanos() % GLOBAL_ROTATION_NANOS) as f32
            / GLOBAL_ROTATION_NANOS as f32
            * 360.0;
        assert_eq!(sample.index, step as usize % 7);
        assert_eq!(sample.progress, 0.0);
        near_rotation(sample.rotation, ((step + 1) % 4) as f32 * 90.0 + global);
    }
}

#[test]
fn global_rotation_is_independent_of_morph_and_shape_cycles() {
    let sequence = indeterminate();
    for millis in [650_u64, 1950, 4550, 4665, 4666, 9332, 1_000_000] {
        let cycles = millis / 650;
        let phase = millis % 650;
        let completed = u64::from(phase >= 297);
        let progress = if completed == 1 {
            0.0
        } else {
            reference_spring(phase)
        };
        let sample = regular_sample(&sequence, millis);
        assert_eq!(sample.index, (cycles + completed) as usize % 7);
        near(sample.progress, progress);
        near_rotation(
            sample.rotation,
            progress * 90.0
                + ((cycles + completed + 1) % 4) as f32 * 90.0
                + (millis % 4666) as f32 / 4666.0 * 360.0,
        );
    }
}

#[test]
fn late_completion_gates_next_launch_and_does_not_skip_shapes() {
    let sequence = indeterminate();
    let samples = trace(&sequence, &[0, 4000, 4016, 4116, 4316]);
    assert_eq!(samples[1].index, 1);
    assert_eq!(samples[1].progress, 0.0);
    assert_eq!(samples[2].index, 1);
    assert_eq!(samples[2].progress, 0.0);
    near(samples[3].progress, reference_spring(100));
    assert_eq!(samples[4].index, 2);
    assert_eq!(samples[4].progress, 0.0);
}

#[test]
fn restart_delay_is_anchored_to_request_not_first_rendered_frame() {
    let sequence = indeterminate();
    // The request at 650 starts rendering at 1000. Its concurrent delay ends
    // at 1300, not 1650. Completion at 1300 permits the next frame to start it.
    let samples = trace(&sequence, &[0, 300, 1000, 1300, 1316, 1416]);
    assert_eq!(samples[3].index, 2);
    assert_eq!(samples[3].progress, 0.0);
    assert_eq!(samples[4].index, 2);
    assert_eq!(samples[4].progress, 0.0);
    near(samples[5].progress, reference_spring(100));
}

fn active() -> Active {
    let sequence = Rc::new(indeterminate());
    let cubics = sequence.morphs[0].as_cubics(0.0);
    let path = render_path(&cubics, 90.0, sequence.scale, [48.0; 2]).unwrap();
    Active {
        source: None,
        sequence,
        indeterminate: true,
        reduced: false,
        elapsed: Duration::ZERO,
        last_poll: None,
        animation: MorphAnimation::INITIAL,
        sample: Sample::INITIAL,
        cubics,
        cached: RefCell::new(CachedPath {
            size: [48.0; 2],
            path,
        }),
    }
}

#[test]
fn paused_clock_keeps_trajectory_cubics_path_and_revision_unchanged() {
    let mut active = active();
    assert!(!active.advance(Duration::ZERO).unwrap());
    assert!(active.advance(Duration::from_millis(100)).unwrap());
    let sample = active.sample;
    let animation = active.animation;
    let cubics = active.cubics.clone();
    let allocation = active.cubics.as_ptr();
    let path = active.cached.borrow().path.clone();
    for _ in 0..64 {
        // A false result is the exact condition used to avoid LiveRev::bump.
        assert!(!active.advance(Duration::from_millis(100)).unwrap());
        assert_eq!(active.sample, sample);
        assert_eq!(active.animation, animation);
        assert_eq!(active.elapsed, Duration::from_millis(100));
        assert_eq!(active.cubics.as_ptr(), allocation);
        assert_eq!(active.cubics, cubics);
        assert_eq!(active.cached.borrow().path, path);
    }
}

#[test]
fn first_poll_establishes_origin_even_when_window_clock_is_already_running() {
    let mut active = active();
    assert!(!active.advance(Duration::from_secs(123)).unwrap());
    assert_eq!(active.elapsed, Duration::ZERO);
    assert_eq!(active.sample, Sample::INITIAL);
    active.advance(Duration::from_millis(123_100)).unwrap();
    near(active.sample.progress, reference_spring(100));
}

#[test]
fn raw_spring_overshoot_reaches_morph_geometry_without_clamping() {
    let mut active = active();
    active.advance(Duration::ZERO).unwrap();
    active.advance(Duration::from_millis(296)).unwrap();
    assert!(active.sample.progress > 1.0);
    assert_eq!(
        active.cubics,
        active.sequence.morphs[0].as_cubics(reference_spring(296))
    );
    assert_ne!(active.cubics, active.sequence.morphs[0].as_cubics(1.0));
}

#[test]
fn global_rotation_hold_reuses_cubics_and_prepares_paint_path_once() {
    let mut active = active();
    active.advance(Duration::ZERO).unwrap();
    active.advance(Duration::from_millis(300)).unwrap();
    let allocation = active.cubics.as_ptr();
    let cubics = active.cubics.clone();
    let path = active.cached.borrow().path.clone();
    assert!(active.advance(Duration::from_millis(400)).unwrap());
    assert_eq!(active.cubics.as_ptr(), allocation);
    assert_eq!(active.cubics, cubics);
    assert_ne!(active.cached.borrow().path, path);
    let expected = RuneShape::new().fill_path(&active.cached.borrow().path, Color::WHITE);
    // A cache hit must not try to flatten the cubics again. Make them
    // deliberately unavailable, so this detects an accidental extra pass.
    active.cubics.clear();
    let error = Cell::new(None);
    assert_eq!(
        active.paint([48.0; 2], Color::WHITE, &error, RuneShape::new()),
        expected
    );
    assert_eq!(error.get(), None);
}

#[test]
fn invalid_resize_preserves_last_path_and_return_to_cached_size_clears_error() {
    let active = active();
    let error = Cell::new(None);
    let expected = active.paint([48.0; 2], Color::WHITE, &error, RuneShape::new());
    assert_eq!(
        active.paint([0.0, 48.0], Color::WHITE, &error, RuneShape::new()),
        expected
    );
    assert_eq!(error.get(), Some(LoadingIndicatorError::InvalidSize));
    assert_eq!(active.cached.borrow().size, [48.0; 2]);
    assert_eq!(
        active.paint([48.0; 2], Color::WHITE, &error, RuneShape::new()),
        expected
    );
    assert_eq!(error.get(), None);
}

#[test]
fn layout_resize_is_cached_at_final_size_and_used_by_following_poll() {
    let mut active = active();
    let error = Cell::new(None);
    active.paint([96.0; 2], Color::WHITE, &error, RuneShape::new());
    assert_eq!(error.get(), None);
    assert_eq!(active.cached.borrow().size, [96.0; 2]);
    active.advance(Duration::ZERO).unwrap();
    active.advance(Duration::from_millis(100)).unwrap();
    let expected = render_path(
        &active.cubics,
        active.sample.rotation,
        active.sequence.scale,
        [96.0; 2],
    )
    .unwrap();
    assert_eq!(active.cached.borrow().path, expected);
}

#[test]
fn failed_frame_conversion_or_clock_leaves_trajectory_and_live_geometry_intact() {
    let mut active = active();
    active.advance(Duration::ZERO).unwrap();
    let sample = active.sample;
    let animation = active.animation;
    let cubics = active.cubics.clone();
    let path = active.cached.borrow().path.clone();
    // Force a final-size conversion failure after the spring was sampled.
    active.cached.get_mut().size = [0.0, 48.0];
    assert_eq!(
        active.advance(Duration::from_millis(100)),
        Err(LoadingIndicatorError::InvalidSize)
    );
    assert_eq!(active.sample, sample);
    assert_eq!(active.animation, animation);
    assert_eq!(active.elapsed, Duration::ZERO);
    assert_eq!(active.last_poll, Some(Duration::ZERO));
    assert_eq!(active.cubics, cubics);
    assert_eq!(active.cached.borrow().path, path);
    active.cached.get_mut().size = [48.0; 2];
    assert!(active.advance(Duration::from_millis(100)).unwrap());
    near(active.sample.progress, reference_spring(100));
    let sample = active.sample;
    assert_eq!(
        active.advance(Duration::from_millis(99)),
        Err(LoadingIndicatorError::InvalidTime)
    );
    assert_eq!(active.sample, sample);
    assert_eq!(active.last_poll, Some(Duration::from_millis(100)));
}

#[test]
fn determinate_custom_sequence_boundaries_and_endpoints_are_not_circular() {
    let polygons = [
        MaterialShapes::Circle.polygon().clone(),
        MaterialShapes::Pentagon.polygon().clone(),
        MaterialShapes::SoftBurst.polygon().clone(),
    ];
    let sequence = build_sequence(&polygons, false).unwrap();
    assert_eq!(sequence.morphs.len(), 2);
    for (progress, index, adjusted, rotation) in [
        (-1.0, 0, 0.0, 0.0),
        (0.0, 0, 0.0, 0.0),
        (0.25, 0, 0.5, -45.0),
        (0.5, 1, 0.0, -90.0),
        (0.75, 1, 0.5, -135.0),
        (1.0, 1, 1.0, -180.0),
        (2.0, 1, 1.0, -180.0),
    ] {
        assert_eq!(
            Sample::determinate(progress, sequence.morphs.len()),
            Sample {
                index,
                progress: adjusted,
                rotation,
            }
        );
    }
    let last = &sequence.morphs[1];
    assert_eq!(
        last.try_as_cubics(1.0).unwrap(),
        Morph::new(&polygons[1].normalized(), &polygons[2].normalized()).as_cubics(1.0)
    );
}

#[test]
fn official_sequences_normalize_each_shape_and_close_only_indeterminate_loop() {
    let expected = [
        MaterialShapes::SoftBurst,
        MaterialShapes::Cookie9Sided,
        MaterialShapes::Pentagon,
        MaterialShapes::Pill,
        MaterialShapes::Sunny,
        MaterialShapes::Cookie4Sided,
        MaterialShapes::Oval,
    ];
    let polygons = LoadingIndicatorDefaults::indeterminate_indicator_polygons();
    let sequence = build_sequence(&polygons, true).unwrap();
    assert_eq!(sequence.morphs.len(), 7);
    for (i, shape) in expected.into_iter().enumerate() {
        assert_eq!(&polygons[i], shape.polygon());
        assert_eq!(
            sequence.morphs[i],
            Morph::new(
                &polygons[i].normalized(),
                &polygons[(i + 1) % 7].normalized()
            )
        );
    }
    let determinate = LoadingIndicatorDefaults::determinate_indicator_polygons();
    let (sin, cos) = 18.0_f32.to_radians().sin_cos();
    assert_eq!(
        determinate[0],
        MaterialShapes::Circle
            .polygon()
            .transformed(|[x, y]| [x * cos - y * sin, x * sin + y * cos])
    );
    assert_eq!(&determinate[1], MaterialShapes::SoftBurst.polygon());
    assert_eq!(build_sequence(&determinate, false).unwrap().morphs.len(), 1);
}

#[test]
fn rotation_safe_scale_uses_larger_axis_ratio_and_38_over_48_token() {
    let polygons = LoadingIndicatorDefaults::indeterminate_indicator_polygons();
    let mut expected = 1.0_f32;
    for polygon in &polygons {
        let b = polygon.calculate_bounds(true);
        let m = polygon.calculate_max_bounds();
        expected = expected.min(((b[2] - b[0]) / (m[2] - m[0])).max((b[3] - b[1]) / (m[3] - m[1])));
    }
    near(
        build_sequence(&polygons, true).unwrap().scale,
        expected * 38.0 / 48.0,
    );
}
