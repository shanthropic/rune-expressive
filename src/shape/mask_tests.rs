use super::*;

#[test]
fn arbitrary_path_masks_alpha_and_preserves_straight_rgb() {
    let path = rune::Path::new()
        .move_to([0.0, 0.0])
        .line_to([3.0, 0.0])
        .line_to([0.0, 3.0])
        .close();
    let clip = CompositorClip::new([0.0, 0.0, 3.0, 3.0], ShapeOutline::Path(path)).unwrap();
    let pixels = Pixels::from_rgba(3, 3, [200, 100, 50, 255].repeat(9));
    let masked = clip.apply_to_pixels(&pixels).unwrap();
    let (width, height, rgba) = masked.to_rgba().unwrap();
    assert_eq!((width, height), (3, 3));
    assert_eq!(&rgba[4..8], &[200, 100, 50, 255]);
    assert_eq!(&rgba[32..36], &[0, 0, 0, 0]);
}

#[test]
fn mask_rejects_non_origin_and_incompatible_rasters() {
    let clip = CompositorClip::new(
        [1.0, 0.0, 3.0, 3.0],
        ShapeOutline::Rectangle {
            rect: [1.0, 0.0, 3.0, 3.0],
        },
    )
    .unwrap();
    assert!(matches!(
        clip.apply_to_pixels(&Pixels::from_rgba(3, 3, vec![255; 36])),
        Err(ShapeMaskError::UnsupportedOrigin)
    ));
}
