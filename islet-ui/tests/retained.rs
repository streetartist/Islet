use islet_ui::*;
use std::{cell::Cell, rc::Rc};
#[test]
fn paint_and_hover_reuse_solved_tree_and_signals_keep_waking_the_parent() {
    let name = Signal::new("One".to_string());
    let color = Signal::new(rgb(0x331144));
    let mut host = Observer::default();
    let mut retained = Retained::<u8>::new();
    let builds = Cell::new(0);
    let mut frame = |host: &mut Observer, width: f32, hover: Option<u8>| {
        host.observe(|| {
            let mut s = Scene::new(
                width,
                90.,
                Input {
                    hover,
                    ..Default::default()
                },
            );
            let area = s.bounds;
            retained.mount(&mut s, area, || {
                builds.set(builds.get() + 1);
                let ink = color.clone();
                col![
                    button(1, name.get()),
                    canvas(move |s, r, _| s.fill(r, 2., ink.read(Phase::Paint))).height(20.)
                ]
            });
            s
        })
    };
    let s = frame(&mut host, 320., None);
    let h = frame(&mut host, 320., Some(1));
    assert!(h.damage(&s).is_some());
    assert_eq!(builds.get(), 1);
    assert_eq!(host.dependencies(), 2);
    color.set(rgb(0x22ff33));
    assert_eq!(host.dirty(), Phase::Paint);
    let c = frame(&mut host, 320., Some(1));
    assert!(c.damage(&h).unwrap().h <= 24.);
    assert_eq!(builds.get(), 1);
    name.set("Two".into());
    assert_eq!(host.dirty(), Phase::Layout);
    let s = frame(&mut host, 320., None);
    assert_eq!(s.control(&1).unwrap().label, "Two");
    frame(&mut host, 370., None);
    assert_eq!(builds.get(), 3);
}
#[test]
fn rebuilding_preserves_state_while_clearing_unmounts_it() {
    let retired = Rc::new(Cell::new(0));
    let mut tree = Retained::<u8>::new();
    for i in 0..4 {
        if i == 2 {
            tree.invalidate();
        }
        let end = retired.clone();
        let mut s = Scene::new(320., 250., Default::default());
        let area = s.bounds;
        tree.mount(&mut s, area, || {
            component(move |cx| {
                let end = end.clone();
                cx.effect("lifecycle", (), move || {
                    Box::new(move || end.set(end.get() + 1))
                });
                button(1, "OK")
            })
        });
    }
    assert_eq!(tree.layouts(), 2);
    assert_eq!(retired.get(), 0);
    tree.clear();
    assert_eq!(retired.get(), 1);
}
#[test]
fn virtual_list_in_callback_widget_keeps_only_visible_rows() {
    let visits = Rc::new(Cell::new(0));
    let count = visits.clone();
    let mut s = Scene::new(320., 300., Default::default());
    s.show(component(move |cx| {
        let count = count.clone();
        cx.list("items", 100000, 42., move |i| {
            count.set(count.get() + 1);
            text(i.to_string()).on_click(Handler::click(i, || {}), "Open")
        })
    }));
    assert!(visits.get() >= 7 && visits.get() <= 10);
    assert!(s.scrolls[0].1.limit > 4_000_000.);
}
