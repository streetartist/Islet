use islet_ui::*;
use std::{cell::RefCell, rc::Rc};

#[test]
fn keyed_children_keep_their_state_and_release_resources() {
    let log = Rc::new(RefCell::new(vec![]));
    let layout = LayoutTree::new();
    let render = |ids: &[u32], version: u32| {
        let root = column().children(ids.iter().copied().map(|id| {
            let log = log.clone();
            component(move |cx| {
                let n = cx.state("edits", || 0);
                if cx.first_mount() {
                    assert_eq!(n.get(), 0)
                } else {
                    assert!(cx.previous_bounds().is_some())
                }
                cx.effect("watch", version, || {
                    let events = log.clone();
                    events.borrow_mut().push((id, true));
                    Box::new(move || events.borrow_mut().push((id, false)))
                });
                let next = n.update(|v| {
                    *v += 1;
                    *v
                });
                text(format!("{id}/{next}")).height(25.)
            })
            .key(id)
        }));
        let mut s: Scene<()> = Scene::new(350., 200., Input::default());
        layout.mount(&mut s, sized(), root);
        s.layers
            .into_iter()
            .filter_map(|l| {
                if let Paint::Text { value, .. } = l.paint {
                    Some(value)
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
    };
    fn sized() -> Rect {
        rect(0., 0., 350., 200.)
    }
    assert_eq!(render(&[1, 2], 0), ["1/1", "2/1"]);
    assert_eq!(render(&[2, 1, 3], 0), ["2/2", "1/2", "3/1"]);
    assert_eq!(*log.borrow(), [(1, true), (2, true), (3, true)]);
    assert_eq!(render(&[1, 3], 0), ["1/3", "3/2"]);
    assert_eq!(log.borrow().last(), Some(&(2, false)));
    assert_eq!(render(&[1], 1), ["1/4"]);
    assert_eq!(&log.borrow()[4..], [(1, false), (1, true), (3, false)]);
    layout.clear();
    assert_eq!(log.borrow().last(), Some(&(1, false)));
}
#[test]
fn responsive_components_see_this_frame_and_preserve_local_state() {
    let mut tree = Retained::<usize>::new();
    for (i, width) in [890., 430., 890.].into_iter().enumerate() {
        let mut s = Scene::new(width, 140., Input::default());
        let area = s.bounds;
        tree.mount(&mut s, area, || {
            component(move |cx| {
                let calls = cx.state("count", || 0usize);
                assert_eq!(cx.constraints().width, Some(width));
                assert_eq!(cx.constraints().height, Some(140.));
                assert_eq!(cx.below(720.), i == 1);
                assert_eq!(calls.get(), i);
                calls.replace(i + 1);
                let body = column()
                    .child(button(1, "hello").height(300.))
                    .scroll(3, 0.)
                    .scroll_gutter(12.);
                let page = if cx.below(720.) {
                    col![body.flex(1.)]
                } else {
                    row![body.flex(1.)].align(Cross::Stretch)
                };
                page.flex(1.)
            })
        });
        let thumb = s.scrolls[0].1.thumb().unwrap();
        assert!(s.control(&1).unwrap().bounds.right() < thumb.x - 3.);
    }
}
