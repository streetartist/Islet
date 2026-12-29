use islet_ui::*;
#[test]
fn fit_preserves_aspect_and_selects_the_requested_crop() {
    let img = Image::rgba(100, 50, vec![255; 100 * 50 * 4]).unwrap();
    let bounds = rect(11., 17., 80., 80.);
    let mid = pt(0.5, 0.5);
    let all = rect(0., 0., 100., 50.);
    let p = ImageFit::Contain.placement(&img, bounds, mid).unwrap();
    assert_eq!(p.source, all);
    assert_eq!(p.destination, rect(11., 37., 80., 40.));
    let p = ImageFit::Cover.placement(&img, bounds, pt(1., 0.)).unwrap();
    assert_eq!(p.source, rect(50., 0., 50., 50.));
    assert_eq!(p.destination, bounds);
    let p = ImageFit::ScaleDown
        .placement(&img, rect(0., 0., 350., 110.), mid)
        .unwrap();
    assert_eq!(p.source, all);
    assert_eq!(p.destination, rect(125., 30., 100., 50.));
    assert!(ImageFit::Cover
        .placement(&img, Rect::default(), mid)
        .is_none());
    let mut s = Scene::<()>::new(80., 80., Default::default());
    s.show(
        picture(&img)
            .size(80., 80.)
            .image_fit(ImageFit::Cover)
            .image_position(1., 0.5)
            .radius(12.),
    );
    let Paint::Image(image) = &s.layers.last().unwrap().paint else {
        panic!()
    };
    assert_eq!(image.source_rect(), rect(50., 0., 50., 50.));
    assert_eq!(image.corner_radius(), 12.);
}
#[cfg(windows)]
mod native {
    use super::*;
    fn png() -> Vec<u8> {
        let mut bytes = vec![];
        let mut e = png::Encoder::new(&mut bytes, 80, 40);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        let mut w = e.write_header().unwrap();
        let row = [
            [249u8, 14, 42, 255].repeat(40),
            [10u8, 193, 249, 128].repeat(40),
        ]
        .concat();
        w.write_image_data(&row.repeat(40)).unwrap();
        drop(w);
        bytes
    }
    #[test]
    fn thumbnail_and_com_lifetime_are_thread_local() {
        let img = std::thread::spawn(|| Image::decode_thumbnail(&png(), 16).unwrap())
            .join()
            .unwrap();
        assert_eq!((img.width, img.height), (16, 8));
        assert!(Image::decode(&[0, 1, 2, 3]).is_err());
        assert!(Image::decode_thumbnail(&png(), 0).is_err());
        let img = Image::decode_thumbnail(&png(), 999).unwrap();
        assert_eq!((img.width, img.height), (80, 40));
    }
    #[test]
    fn decoded_bgra_and_rounded_crop_match_at_multiple_dpis() {
        let mut rt = win::Renderer::new(false).unwrap();
        let image = Image::decode(&png()).unwrap();
        for dpi in [1., 1.5, 2.] {
            let mut s = Scene::<()>::new(124., 64., Default::default());
            s.image_at(
                rect(5., 8., 48., 48.),
                &image,
                ImageFit::Cover,
                pt(0., 0.),
                0.,
            );
            s.image_at(
                rect(66., 8., 48., 48.),
                &image,
                ImageFit::Cover,
                pt(1., 0.),
                18.,
            );
            let (w, _, bytes) = rt.rgba(&s, dpi).unwrap();
            let pixel = |x: f32, y: f32| {
                let i = ((y * dpi) as usize * w as usize + (x * dpi) as usize) * 4;
                &bytes[i..i + 4]
            };
            assert_eq!(pixel(23., 20.), &[249, 14, 42, 255]);
            assert_eq!(pixel(66., 8.), &[0; 4]);
            let c = pixel(90., 27.);
            for (got, want) in c.iter().zip([10u8, 193, 249, 128]) {
                assert!(got.abs_diff(want) <= 2, "{c:?}")
            }
        }
    }
}
