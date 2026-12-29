use islet_ui::*;

#[test]
fn soft_hyphens_are_conditional_and_selection_covers_the_visible_dash() {
    let f = font(21.).family("Consolas").wrap();
    let raw = "type\u{ad}setting";
    let p = Paragraph::prepare(raw, f);
    let prefix = Paragraph::prepare("type", f).natural_width();
    let dash = Paragraph::prepare("-", f).natural_width();
    let w = prefix + dash + 0.25;
    let lines = p.lines(w);
    assert!(lines[0].hyphenated, "{lines:?}");
    assert_eq!(p.materialize(&lines[0]), Some("type\u{ad}"));
    assert_eq!(p.display_line(&lines[0]).unwrap(), "type-");
    assert!((lines[0].width - prefix - dash).abs() < 0.01);
    let wide = p.lines(900.);
    assert!(!wide[0].hyphenated);
    assert_eq!(p.display_line(&wide[0]).unwrap(), "typesetting");
    let tight = p.lines(prefix + 0.1);
    assert!(!tight[0].hyphenated);
    assert!(tight[0].width <= prefix + 0.1);
    let capped = p.clone().max_lines(1).lines(w);
    assert!(capped[0].truncated && !capped[0].hyphenated);
    let layout = p.layout(w);
    let mut rects = vec![];
    layout.selection(4..6, |r| rects.push(r));
    assert_eq!(rects.len(), 1);
    assert!((rects[0].w - dash).abs() < 0.01);
    assert_eq!(layout.hit_test(pt(prefix + dash * 0.75, 5.)).byte, 6);
    assert!((layout.caret_in(0, 6).x - lines[0].width).abs() < 0.01);
    let mut scene = Scene::<()>::new(430., 280., Default::default());
    layout.draw(&mut scene, pt(0., 0.), rgb(0));
    assert!(scene
        .layers
        .iter()
        .any(|l| matches!(&l.paint,Paint::Text{value,..} if value=="type-")));
}

#[test]
fn prepared_segments_are_grapheme_safe_and_reusable() {
    let raw = "abc\u{200b}def\u{ad}g\t👩‍💻e\u{301}\n内\u{a0}容";
    let p = Paragraph::prepare(raw, font(19.).wrap());
    let before = text_cache_stats().shaped;
    let parts: Vec<_> = p.segments().collect();
    assert_eq!(parts.iter().map(|s| s.text).collect::<String>(), raw);
    assert_eq!(p.segments().next_back().unwrap().text, "容");
    for s in &parts {
        assert_eq!(s.text, &raw[s.bytes.clone()])
    }
    for (text, kind) in [
        ("\u{200b}", SegmentKind::ZeroWidthSpace),
        ("\u{ad}", SegmentKind::SoftHyphen),
        ("\u{a0}", SegmentKind::NonBreakingSpace),
        ("\t", SegmentKind::Tab),
        ("\n", SegmentKind::LineBreak),
        ("👩‍💻", SegmentKind::Text),
        ("e\u{301}", SegmentKind::Text),
    ] {
        let part = parts
            .iter()
            .find(|s| s.text == text)
            .unwrap_or_else(|| panic!("missing {text:?} in {parts:?}"));
        assert_eq!(part.kind, kind);
        if matches!(kind, SegmentKind::SoftHyphen | SegmentKind::ZeroWidthSpace) {
            assert!(part.break_after && part.advance == 0.)
        }
        if kind == SegmentKind::NonBreakingSpace {
            assert!(!part.break_after)
        }
    }
    let mut layout = p.layout(0.);
    for width in 0..350 {
        layout.reflow(width as f32);
        let materialized: String = layout
            .rows()
            .iter()
            .map(|row| p.materialize(&row.line).unwrap())
            .collect();
        assert_eq!(materialized, raw.replace('\n', ""));
    }
    assert_eq!(text_cache_stats().shaped, before);
}
#[test]
fn inline_wrap_and_link_bounds_include_only_rendered_hyphens() {
    let f = font(20.).family("Consolas").wrap();
    let raw = "type\u{ad}setting";
    let rich = RichText::<u8>::new(f).link(3, raw).prepare();
    let layout = rich.layout();
    let w = Paragraph::prepare("type-", f).natural_width();
    let mut first = None;
    layout.walk(w + 0.05, |line| {
        layout.fragments(line, |frag| {
            if first.is_none() {
                first = Some(frag)
            }
        })
    });
    let f = first.unwrap();
    assert!(f.hyphenated);
    assert_eq!(layout.materialize(&f), Some("type\u{ad}"));
    assert_eq!(layout.display_fragment(&f).unwrap(), "type-");
    assert!((f.bounds.w - w).abs() < 0.05);
    let mut scene = Scene::<u8>::new(430., 280., Default::default());
    rich.draw(&mut scene, rect(0., 0., w + 0.05, 260.), rgb(0));
    assert!(scene
        .layers
        .iter()
        .any(|l| matches!(&l.paint,Paint::Text{value,..} if value=="type-")));
    assert!(scene
        .hit(pt(w - 1., layout.leading() * 0.5))
        .is_some_and(|h| h.id == 3))
}

#[test]
fn inline_objects_only_enlarge_the_row_they_occupy() {
    let f = font(15.).wrap();
    let p = RichText::<()>::new(f)
        .options(TextOptions::default())
        .text("第一行\n")
        .inline(33., 86., |_, _| {})
        .text("\n第三行")
        .prepare();
    let l = p.layout();
    let h = l.leading();
    assert!(h < 42.);
    let mut heights = vec![];
    let metrics = l.walk(320., |line| heights.push(line.region.h));
    assert_eq!(heights, vec![h, 86., h]);
    assert_eq!(metrics.lines, 3);
    assert_eq!(metrics.height, 2. * h + 86.);
    let mut c = InlineCursor::default();
    let frame = rect(0., 0., 620., 300.);
    let mut got = vec![];
    l.columns(&mut c, frame, &[rect(0., 0., 300., h + 85.)], |line| {
        got.push(line.region.h)
    });
    assert_eq!(got, vec![h]);
    assert!(!c.finished());
    l.columns(&mut c, frame, &[rect(320., 0., 300., h + 86.)], |line| {
        got.push(line.region.h)
    });
    assert_eq!(got, heights);
    assert!(c.finished());
    let mut columns = [rect(0., 0., 300., 250.), rect(320., 0., 300., 250.)];
    assert!(l.balance_columns(InlineCursor::default(), frame, &mut columns));
    assert_eq!(columns[0].h, h + 86.);
    assert_eq!(columns[0].h, columns[1].h);
}

#[test]
fn tall_link_and_image_never_paint_through_a_float_below_the_baseline() {
    let f = font(15.);
    let float = Exclusion::new(Align::Start, 33., 87., 58.).gap(0.);
    let p = RichText::<u8>::new(f)
        .options(TextOptions::default())
        .text("A\n")
        .inline(75., 66., |_, _| {})
        .action(1, TextSpan::new("B", font(27.)))
        .text("\nC")
        .float(float.clone(), |_, _| {})
        .prepare();
    let l = p.layout();
    let obstacle = float.bounds(300.);
    let mut heights = vec![];
    l.walk(300., |line| {
        heights.push(line.region.h);
        l.fragments(line, |f| assert!(f.bounds.clip(obstacle).empty(), "{f:?}"))
    });
    assert_eq!(heights, vec![l.leading(), 66., l.leading()]);
    let mut cursor = InlineCursor::default();
    let short = rect(0., 0., 300., l.leading() + 24.);
    let mut painted = 0;
    l.columns(&mut cursor, short, &[short], |_| painted += 1);
    assert_eq!(painted, 1);
    assert!(!cursor.finished());
}

#[test]
fn floats_share_the_height_of_the_tallest_lane_without_new_shaping() {
    let f = font(16.);
    let article = RichText::<u8>::new(f)
        .text("A")
        .inline(76., 59., |_, _| {})
        .text("BCDEFGH")
        .float(
            Exclusion::new(Align::Center, 0., 24., 100.).gap(6.),
            |_, _| {},
        )
        .prepare();
    let layout = article.layout();
    let before = text_cache_stats().shaped;
    let mut seen = vec![];
    layout.walk(204., |line| seen.push(line.region));
    assert!(seen.len() >= 2);
    assert_eq!(seen[0].y, seen[1].y);
    assert_eq!(seen[0].h, 59.);
    assert_eq!(seen[1].h, 59.);
    for w in 1..600 {
        layout.measure(w as f32);
    }
    assert_eq!(before, text_cache_stats().shaped);
}
