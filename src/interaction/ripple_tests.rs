use super::*;
use crate::interaction::PressInteractionSource;
use std::time::Duration;

fn configured_ripple(size: [f32; 2]) -> RippleState {
    let ripple = RippleState::new();
    ripple
        .configure(
            Some(ResolvedRipple {
                bounded: true,
                radius_dp: None,
                color: Color::BLACK,
                pressed_alpha: Some(0.1),
                focus: Some(ResolvedRippleFocus::Opacity(0.1)),
                hovered_alpha: Some(0.08),
                dragged_alpha: Some(0.16),
            }),
            RippleLayout::new(size),
            MotionScheme::default(),
            false,
            1.0,
        )
        .unwrap();
    ripple
}

fn press_id() -> PressId {
    PressInteractionSource::new().press([0.0, 0.0]).unwrap()
}

#[test]
fn quick_release_completes_enter_then_fades_and_stops() {
    let ripple = configured_ripple([100.0, 40.0]);
    let id = press_id();
    ripple
        .handle(
            PressInteraction::Pressed {
                id,
                position: [10.0, 5.0],
            },
            Duration::ZERO,
        )
        .unwrap();
    let down = ripple.sample(Duration::ZERO).unwrap().ripples[0];
    assert_eq!(down.radius, 100.0 * RippleTokens::START_RADIUS_FRACTION);
    assert_eq!(down.color.a, 0.0);
    ripple
        .handle(
            PressInteraction::Released {
                id,
                position: [10.0, 5.0],
            },
            Duration::from_millis(10),
        )
        .unwrap();
    assert!(ripple.sample(Duration::from_millis(225)).unwrap().ripples[0].center[0] > 49.9);
    assert!(
        ripple
            .sample(Duration::from_millis(374))
            .unwrap()
            .ripples
            .len()
            == 1
    );
    assert!(
        ripple
            .sample(Duration::from_millis(375))
            .unwrap()
            .ripples
            .is_empty()
    );
    assert!(ripple.is_animating());
}

#[test]
fn resize_does_not_retarget_a_press_already_in_flight() {
    let ripple = configured_ripple([100.0, 40.0]);
    let id = press_id();
    ripple
        .handle(
            PressInteraction::Pressed {
                id,
                position: [4.0, 5.0],
            },
            Duration::ZERO,
        )
        .unwrap();
    let before = ripple.sample(Duration::from_millis(80)).unwrap();
    ripple
        .configure(
            Some(ResolvedRipple {
                bounded: true,
                radius_dp: None,
                color: Color::BLACK,
                pressed_alpha: Some(0.1),
                focus: Some(ResolvedRippleFocus::Opacity(0.1)),
                hovered_alpha: Some(0.08),
                dragged_alpha: Some(0.16),
            }),
            RippleLayout::new([200.0, 100.0]),
            MotionScheme::default(),
            false,
            1.0,
        )
        .unwrap();
    assert_eq!(before, ripple.sample(Duration::from_millis(80)).unwrap());
}

#[test]
fn unmatched_terminal_and_invalid_event_leave_press_state_unchanged() {
    let ripple = configured_ripple([40.0, 40.0]);
    let id = press_id();
    ripple
        .handle(
            PressInteraction::Released {
                id,
                position: [0.0, 0.0],
            },
            Duration::ZERO,
        )
        .unwrap();
    assert_eq!(
        ripple.sample(Duration::ZERO).unwrap(),
        RippleFrame::default()
    );
    assert_eq!(
        ripple.handle(
            PressInteraction::Pressed {
                id,
                position: [f32::NAN, 0.0]
            },
            Duration::ZERO
        ),
        Err(RippleError::InvalidPosition)
    );
    assert_eq!(
        ripple.sample(Duration::ZERO).unwrap(),
        RippleFrame::default()
    );
}
