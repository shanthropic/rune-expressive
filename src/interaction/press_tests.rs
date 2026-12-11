use super::*;

#[test]
fn touch_press_pairs_release_and_scroll_cancellation_after_delay() {
    let source = PressInteractionSource::new();
    let mut receiver = source.subscribe();
    let candidate = TouchPressCandidate::new(
        TouchTarget::new([10.0, 10.0, 30.0, 30.0], [48.0, 48.0]).unwrap(),
        source,
    );
    let mut touch = TouchPressAdapter::new();

    assert_eq!(touch.begin([9.0, 20.0], &[candidate]), Some(0));
    assert!(receiver.poll().events.is_empty());
    let id = touch.press_timeout_elapsed().unwrap();
    assert!(matches!(
        receiver.poll().events.as_slice(),
        [PressInteraction::Pressed { id: pressed, position }]
            if *pressed == id && *position == [-1.0, 10.0]
    ));
    assert!(touch.scroll_claimed());
    assert!(matches!(
        receiver.poll().events.as_slice(),
        [PressInteraction::Cancelled { id: cancelled, .. }] if *cancelled == id
    ));
}

#[test]
fn direct_hits_precede_expansion_and_expanded_hits_choose_nearest() {
    let expanded = TouchTarget::new([0.0, 0.0, 20.0, 20.0], [48.0, 48.0]).unwrap();
    let direct = TouchTarget::new([24.0, 0.0, 44.0, 20.0], [48.0, 48.0]).unwrap();
    assert_eq!(
        arbitrate_touch_target([25.0, 10.0], &[expanded, direct]),
        Some(1)
    );
    assert_eq!(
        arbitrate_touch_target([22.0, 10.0], &[expanded, direct]),
        Some(0)
    );
}

#[test]
fn event_receivers_are_independent_and_report_overflow_snapshot() {
    let source = PressInteractionSource::new();
    let mut first = source.subscribe();
    let mut second = source.subscribe();
    let id = source.press([1.0, 2.0]).unwrap();
    for _ in 0..9 {
        let press = source.press([3.0, 4.0]).unwrap();
        source.release(press);
    }
    let first_batch = first.poll();
    assert!(first_batch.dropped > 0);
    assert_eq!(first_batch.active, source.active());
    assert_eq!(second.poll().events, first_batch.events);
    assert!(source.cancel(id));
}
