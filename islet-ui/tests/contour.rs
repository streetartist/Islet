#[test]
fn rich_columns_resume_without_skipping_and_share_one_float() {
    let t = "左岸的山脊掠过海面。".repeat(15);
    let article = RichText::<u8>::new(font(16.))
        .text(&t)
        .float(
            Exclusion::new(Align::Center, 0., 100., 36.).gap(2.),
            |_, _| {},
        )
        .prepare();
    let layout = article.layout();
    let h = layout.leading();
    let frame = rect(22., 31., 400., 3. * h);
    let areas = [rect(22., 31., 190., 3. * h), rect(232., 31., 190., 3. * h)];
    let mut cursor = InlineCursor::default();
    let mut collected = String::new();
    for _ in 0..10 {
        layout.columns(&mut cursor, frame, &areas, |line| {
            if line.region.y < 69. {
                assert!(line.region.right() <= 170.01 || line.region.x >= 273.99)
            }
            assert!(line.region.bottom() <= frame.bottom() + 0.001);
            layout.fragments(line, |part| {
                collected.push_str(layout.materialize(&part).unwrap())
            });
        });
        if cursor.finished() {
            break;
        }
    }
    assert!(cursor.finished());
    assert_eq!(collected, t);
    let mut scene = Scene::new(480., 300., Input::default());
    let mut view_cursor = InlineCursor::default();
    article.draw_columns(&mut scene, &mut view_cursor, frame, &areas, rgb(0));
    assert!(!view_cursor.finished() && !scene.layers.is_empty());
}
#[test]
fn obstacles_and_line_clamps_are_bounded() {
    let article = RichText::<u8>::new(font(16.))
        .link(4, "https://islet.example/long-link")
        .float(
            Exclusion::new(Align::Start, 0., 160., 1_000_000.)
                .max_fraction(1.)
                .gap(0.),
            |_, _| {},
        )
        .prepare();
    let mut lines = 0;
    article.layout().walk(80., |l| {
        lines += 1;
        assert!(l.region.y >= 1_000_000.);
        assert!(l.width <= 80.01);
    });
    assert!(lines >= 3);
    let p = Paragraph::prepare("第一行\n第二行\n秘密的第三行", font(15.).wrap()).max_lines(2);
    let lines = p.lines(450.);
    assert!(lines[1].truncated);
    assert_eq!(p.materialize(&lines[1]), Some("第二行"));
}
use islet_ui::*;

#[test]
fn drawing_wrapping_and_hit_testing_agree() {
    let raw = Path::svg("M0 0 L100 0 L0 100 Z").unwrap();
    let shape = raw.fit(rect(40., 10., 100., 100.));
    let mut s = Scene::<usize>::new(500., 400., Input::default());
    let t = Transform::translate(90., 35.).child(Transform::rotate(0.15));
    s.transform(t, |s| {
        s.interact_path(11, &shape, Role::Button, "triangle");
    });
    assert_eq!(s.hit(t.point(pt(60., 30.))).unwrap().id, 11);
    assert!(s.hit(t.point(pt(120., 90.))).is_none());
    let contour = Silhouette::from_path(&raw).unwrap();
    let r = shape.bounds();
    let (a, b) = contour.interval(r, 60., 80., 0.).unwrap();
    assert!((a - 40.).abs() < 0.25 && (b - 90.).abs() < 0.25);
    assert!(contour.interval(r, 160., 180., 0.).is_none());
    assert!(Silhouette::from_path(&Path::default()).is_none());
    let from = Path::from_kurbo(&raw.to_kurbo());
    assert_eq!(raw, from);
    let stroke = raw.stroke_outline(&kurbo::Stroke::new(8.), 0.01);
    assert!(stroke.contains(pt(3., 25.)) && !stroke.contains(pt(18., 25.)));
}
#[test]
fn arbitrary_float_reuses_shaped_buffers() {
    let path = Path::svg("M0 0 Q90 4 100 12 L 0 100Z").unwrap();
    let mut article = RichText::<u8>::new(font(15.))
        .text("滑动图形让文字自然地绕过边缘。".repeat(35))
        .float(
            Exclusion::new(Align::Center, 0., 140., 180.)
                .gap(6.)
                .path(&path),
            |_, _| {},
        )
        .prepare();
    let stats = text_cache_stats();
    for x in -70..=70 {
        let figure = article.figure_mut(0).unwrap();
        figure.offset = x as f32;
        let b = figure.bounds(430.);
        let Contour::Path(shadow) = figure.contour.clone() else {
            panic!()
        };
        let mut n = 0;
        article.layout().walk(430., |line| {
            let slot = line.region;
            if let Some((l, r)) = shadow.interval(b, slot.y, slot.bottom(), 6.) {
                assert!(slot.right() <= l + 0.001 || slot.x >= r - 0.001);
            }
            article.layout().fragments(line, |frag| {
                n += article.layout().materialize(&frag).unwrap().chars().count()
            })
        });
        assert_eq!(n, "滑动图形让文字自然地绕过边缘。".chars().count() * 35);
    }
    assert_eq!(stats.shaped, text_cache_stats().shaped);
}
#[test]
fn nearest_and_path_type_use_arc_length() {
    let guide = Path::svg("M 10 12 L 110 12 L110 112").unwrap().measure();
    let (t, d) = guide.nearest(pt(130., 62.)).unwrap();
    assert!((t - 0.75).abs() < 0.001 && (d - 20.).abs() < 0.01);
    let (p, a) = guide.pose(t).unwrap();
    assert!((p.y - 62.).abs() < 0.01 && (a - std::f32::consts::FRAC_PI_2).abs() < 0.001);
    let mut s = Scene::<u8>::new(200., 140., Input::default());
    let p = Paragraph::prepare("A e\u{301} B", font(12.).center());
    s.text_on_path(&guide, 12., &p, rgb(0x113355));
    assert_eq!(s.layers.len(), 3);
    let empty = Path::default().measure();
    assert!(empty.nearest(pt(0., 0.)).is_none());
    assert!(empty.pose(0.).is_none());
}
#[cfg(windows)]
#[test]
fn transforms_and_nonzero_winding_keep_raster_and_hit_geometry_in_sync() {
    let mut renderer = win::Renderer::new(false).unwrap();
    let mut s = Scene::new(140., 100., Input::default());
    let square = Path::svg("M0 0H40V40H0Z M10 10H30V30H10Z").unwrap();
    for (i, x) in [10., 70.].into_iter().enumerate() {
        s.transform(Transform::translate(x, 20.), |s| {
            s.interact_path(i, &square, Role::Button, "shape");
            s.path(square.bounds(), square.clone(), rgb(0xff7733), 0.);
        });
    }
    let (_, _, pixels) = renderer.rgba(&s, 1.).unwrap();
    let (_, _, repeat) = renderer.rgba(&s, 1.).unwrap();
    assert_eq!(pixels, repeat);
    let stats = renderer.resources();
    assert_eq!(stats.geometry_hits, 3);
    assert_eq!(stats.geometries, 1);
    for x in [21, 30, 60, 75, 90, 115] {
        let offset = (40 * 140 + x) * 4;
        assert_eq!(
            pixels[offset + 3] == 255,
            s.hit(pt(x as f32, 40.)).is_some()
        );
    }
}
