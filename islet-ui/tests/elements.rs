use islet_ui::*;

fn settings<'a>(enabled: bool) -> Element<'a, u8> {
    ui! {
        Card(padding: 16., radius: 18.) {
            Row(gap: 12.) {
                Column(flex: 1., gap: 4.) {
                    Text("共享全部项目").text_size(16.).bold()
                    Text("包括当前项目和以后自动发现的新项目").secondary().wrap()
                }
                Toggle(1, enabled, "共享全部项目").key("switch")
            }
        }
    }
}

#[test]
fn content_controls_height_and_changed_paint_keeps_layout() {
    let tree = LayoutTree::new();
    let wide = tree.at_width(settings(false), 468.);
    let wide_h = wide.bounds().h;
    assert!(tree.stats().measured > 0);
    let selected = tree.at_width(settings(true).background(rgb(0x334455)), 468.);
    assert_eq!(wide.bounds(), selected.bounds());
    assert_eq!(tree.stats().measured, 0);
    assert_eq!(tree.stats().changed, 0);
    assert_eq!(tree.stats().created, 0);
    let narrow = tree.at_width(settings(false), 232.);
    assert!(narrow.bounds().h > wide_h);
    let content = narrow.parts()[0].parts()[0].bounds();
    let switch = narrow.by_key("switch").unwrap();
    assert!(content.right() + 11.99 <= switch.x);
    assert_eq!(switch.right(), 216.);
    assert_eq!(switch.cy(), content.cy());
    let mut scene = Scene::new(232., 300., Input::default());
    narrow.draw(&mut scene, pt(0., 8.));
    assert_eq!(scene.control(&1).unwrap().bounds, switch.offset(0., 8.));
}
#[test]
fn stable_keys_survive_insert_remove_and_reorder() {
    let tree = LayoutTree::new();
    let list = |keys: &[u8]| {
        column::<u8>().children(keys.iter().map(|&id| button(id, id.to_string()).key(id)))
    };
    let ids = |view: Element<u8>| {
        let mut ids = vec![];
        view.inspect(|n| {
            if n.interactive {
                ids.push(n.identity)
            }
        });
        ids
    };
    let a = ids(tree.at_width(list(&[1, 2, 3]), 300.));
    let b = ids(tree.at_width(list(&[3, 1, 2]), 300.));
    assert_eq!(a[2], b[0]);
    assert_eq!(tree.stats().created, 0);
    assert_eq!(tree.stats().removed, 0);
    let _ = tree.at_width(list(&[3]), 300.);
    assert_eq!(tree.stats().removed, 4);
    let _ = tree.at_width(list(&[1, 1]), 300.);
    assert_eq!(tree.stats().duplicate_keys, 1);
}
#[test]
fn transforms_move_ink_and_interactions_together() {
    let mut scene = Scene::<u8>::new(400., 400., Input::default());
    let e = space()
        .size(120., 20.)
        .rotate(std::f32::consts::FRAC_PI_2)
        .on_click(42, "rotate")
        .background(rgb(0xffffff));
    scene.show(stack![e]);
    assert!(scene.hit(pt(150., 200.)).is_none());
    assert_eq!(scene.hit(pt(200., 150.)).unwrap().id, 42);
    assert!(scene.layers[0].extent().contains(pt(200., 150.)));
}
#[test]
fn grid_wrap_and_scroll_follow_constraints() {
    let tree = LayoutTree::new();
    let grid = grid::<u8>(2)
        .gap(10.)
        .children((0..4).map(|i| space().height(20.).key(i)));
    let g = tree.at_width(grid, 210.);
    assert_eq!(g.by_key(3).unwrap(), rect(110., 30., 100., 20.));
    let box_ = tree.fit(col![g].scroll(0, 20.), 210., 30.);
    let v = box_.view_port().unwrap();
    assert_eq!(v.limit, 20.);
    assert_eq!(v.offset, 20.);
}
