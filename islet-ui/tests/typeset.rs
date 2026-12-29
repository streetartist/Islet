use islet_ui::*;

#[test]
fn caret_and_selection_remain_at_grapheme_boundaries() {
    let text = "a\u{301}试🧑‍💻 x\n\n界";
    let p = Paragraph::prepare(text, font(20.).wrap());
    let mut layout = p.layout(420.);
    assert_eq!(layout.rows().len(), 3);
    let ear = layout.caret(0);
    assert_eq!(ear, layout.caret(1));
    let start = text.find("🧑").unwrap();
    let end = text.find(" x").unwrap();
    for byte in start..end {
        assert_eq!(layout.caret(byte), layout.caret(start))
    }
    let a = layout.caret(start);
    let b = layout.caret(end);
    let mut boxes = vec![];
    layout.selection(start + 1..end - 2, |r| boxes.push(r));
    assert_eq!(boxes.len(), 1);
    assert!((boxes[0].w - (b.x - a.x)).abs() < 0.001);
    let hit = layout.hit_test(pt(a.x + 0.1, 3.));
    assert!(hit.inside);
    assert_eq!(hit.byte, start);
    assert_eq!(layout.hit_test(pt(b.x - 0.1, 3.)).byte, end);
    let blank = layout.hit_test(pt(100., p.leading() * 1.5));
    assert!(!blank.inside);
    assert_eq!(blank.byte, text.find("\n\n").unwrap() + 1);
    let stats = text_cache_stats();
    for w in 1..=500 {
        layout.reflow(w as f32);
        assert_eq!(layout.rows().len(), p.measure(w as f32).lines);
        for c in layout.rows() {
            let r = layout.caret_in(
                layout.hit_test(pt(0., c.bounds.cy())).row,
                c.line.bytes.start,
            );
            assert_eq!(r.y, c.bounds.y)
        }
    }
    assert_eq!(stats.shaped, text_cache_stats().shaped);
}
#[test]
fn clamp_hides_nonvisible_rows_and_selection() {
    let p = Paragraph::prepare("one\ntwo\nthree", font(17.).wrap().center()).max_lines(2);
    let layout = p.layout(210.);
    assert_eq!(layout.rows().len(), 2);
    assert!(layout.caret(0).x > 45.);
    assert_eq!(layout.hit_test(pt(400., 1000.)).byte, 7);
    let mut n = 0;
    layout.selection(8..13, |_| n += 1);
    assert_eq!(n, 0);
    let mut s = Scene::<()>::new(500., 500., Input::default());
    layout.draw(&mut s, pt(2., 4.), rgb(0));
    assert_eq!(s.layers.len(), 2);
    assert!(matches!(&s.layers[1].paint,Paint::Text{value,..} if value=="two…"));
}
#[test]
fn tabs_and_soft_wrap_endpoints() {
    let p = Paragraph::prepare("A\tB\tC", font(19.).wrap());
    let layout = p.layout(500.);
    assert!((layout.caret(p.text().len()).x - p.natural_width()).abs() < 0.02);
    let p = Paragraph::prepare("一二三四五六", font(18.).wrap());
    let layout = p.layout(46.);
    let first = &layout.rows()[0];
    let hit = layout.hit_test(pt(45., 4.));
    assert_eq!(hit.byte, first.line.bytes.end);
    assert_eq!(layout.caret_in(hit.row, hit.byte).y, 0.);
    assert_eq!(layout.caret(hit.byte).y, p.leading());
}
#[cfg(windows)]
#[test]
fn directional_runs_use_visual_order() {
    let p = Paragraph::prepare("שלום", font(21.).rtl().wrap());
    let layout = p.layout(350.);
    assert!(layout.caret(0).x > layout.caret(2).x);
    assert!((350. - layout.caret(0).x).abs() < 0.05);
    let text = "a אבג b";
    let mixed = Paragraph::prepare(text, font(21.).wrap()).layout(350.);
    let start = text.find('א').unwrap();
    let middle = text.find('ב').unwrap();
    let end = text.find('ג').unwrap();
    assert!(mixed.caret(start).x > mixed.caret(middle).x);
    assert!(mixed.caret(middle).x > mixed.caret(end).x);
    let mut boxes = vec![];
    mixed.selection(0..middle, |r| boxes.push(r));
    assert_eq!(boxes.len(), 2);
}
#[test]
fn transformed_selection_and_clipboard_target_are_bound_to_the_current_row() {
    use std::rc::Rc;
    let text = "晴天🧑‍💻 abc";
    let p = Paragraph::prepare(text, font(20.).wrap());
    let layout = Rc::new(p.layout(300.));
    let mut s = Scene::new(600., 190., Input::default());
    let t = Transform::translate(60., 40.).child(Transform::scale(1.3, 1.3));
    s.transform(t, |s| {
        s.selectable(5, rect(0., 0., 300., p.leading()), layout.clone(), rgb(0));
    });
    let hit = s.control(&5).unwrap();
    let mut input = Input::default();
    input.select_at(hit, t.point(pt(0., 4.)), false);
    input.select_at(hit, t.point(pt(layout.caret(6).x + 0.01, 4.)), true);
    assert_eq!(input.selected_text(hit), Some("晴天"));
    input.move_selection(hit, TextMove::Next, true);
    assert_eq!(input.selected_text(hit), Some("晴天🧑‍💻"));
    input.move_selection(hit, TextMove::LineStart, false);
    assert_eq!(input.selected_text(hit), None);
    input.select_all(hit);
    assert_eq!(input.selected_text(hit), Some(text));
    let mut later = Scene::new(500., 190., input.clone());
    later.selectable(
        5,
        rect(0., 0., 300., p.leading()),
        Rc::new(Paragraph::prepare("新的内容", font(20.)).layout(300.)),
        rgb(0),
    );
    assert!(input.selected_text(later.control(&5).unwrap()).is_none());
}
#[test]
fn label_uses_the_same_selection_index_as_canvas() {
    let mut scene = Scene::<u8>::new(180., 200., Input::default());
    let mut host = Retained::new();
    let area = scene.bounds;
    let body = || text("需要复制的内容").wrap().selectable(1);
    host.mount(&mut scene, area, body);
    let hit = scene.control(&1).unwrap();
    let mut input = Input::default();
    input.select_all(hit);
    assert_eq!(input.selected_text(hit), Some("需要复制的内容"));
    let mut next = Scene::new(180., 200., input);
    host.mount(&mut next, area, body);
    assert!(next.layers.len() > scene.layers.len());
}
