use super::*;

#[test]
fn text_overflow_combinations_match_rune_capabilities() {
    let defaults = TextLayoutOptions::default();
    assert_eq!(defaults.validate(), Ok(None));

    let wrapped = TextLayoutOptions {
        overflow: TextOverflow::Ellipsis,
        max_lines: Some(3),
        ..defaults
    };
    assert_eq!(wrapped.validate(), Ok(Some(3)));

    let single_line = TextLayoutOptions {
        soft_wrap: false,
        overflow: TextOverflow::Ellipsis,
        ..defaults
    };
    assert_eq!(single_line.validate(), Ok(Some(1)));

    assert_eq!(
        TextLayoutOptions {
            max_lines: Some(2),
            ..defaults
        }
        .validate(),
        Err(TextLayoutError::LineLimitRequiresEllipsis)
    );
    assert_eq!(
        TextLayoutOptions {
            overflow: TextOverflow::Ellipsis,
            ..defaults
        }
        .validate(),
        Err(TextLayoutError::EllipsisRequiresLineLimit)
    );
    assert_eq!(
        TextLayoutOptions {
            overflow: TextOverflow::MiddleEllipsis,
            max_lines: Some(2),
            ..defaults
        }
        .validate(),
        Err(TextLayoutError::MultilineEllipsisUnsupported)
    );
}

#[test]
fn minimum_line_height_uses_measured_reference_lines_and_device_rounding() {
    let font = TextStyle::new(14.0, 400.0);
    let one = minimum_height(font, LineHeightMode::Absolute, 1, 2.0).unwrap();
    let two = minimum_height(font, LineHeightMode::Absolute, 2, 2.0).unwrap();
    assert!(two >= one);
    assert_eq!((two * 2.0).fract(), 0.0);
    assert_eq!(
        minimum_height(font, LineHeightMode::Absolute, 0, 1.0),
        Err(TextLayoutError::InvalidMetrics)
    );
}
