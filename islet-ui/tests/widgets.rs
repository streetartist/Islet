use islet_ui::*;

#[test]
fn popup_is_above_clipped_parent_and_holes_do_not_dismiss() {
    let mut s = Scene::<u8>::new(390., 310., Default::default());
    let anchor = button(1, "Choices")
        .width(153.)
        .popup(Popup::menu(8, card().padding(15.).child(button(3, "Pick"))).width(175.));
    s.mount(
        rect(44., 12., 200., 57.),
        column()
            .child(anchor)
            .clip()
            .transform(Transform::translate(12., 8.)),
    );
    s.finish();
    assert!(s.is_menu());
    assert_eq!(s.dismiss_action(), Some(&8));
    assert!(s.control(&1).is_none());
    assert_eq!(s.focus_next(false), Some(3));
    let hit = s.control(&3).unwrap();
    assert!(hit.bounds.y > 69. && hit.bounds.x >= 69.);
    assert_eq!(s.hit(pt(hit.bounds.cx(), hit.bounds.cy())).unwrap().id, 3);
    assert!(s.hit(pt(hit.bounds.x - 6., hit.bounds.cy())).is_none());
    assert_eq!(s.hit(pt(4., 300.)).unwrap().id, 8);
}
#[test]
fn modal_focus_and_semantics_are_isolated_and_placement_flips() {
    let root = col![
        space().height(157.),
        button(1, "Near bottom")
            .popup(Popup::menu(8, card().child(button(9, "Option"))).width(300.)),
    ];
    let mut s = Scene::<u8>::new(220., 210., Default::default());
    s.show(root);
    s.finish();
    let a = s.control(&9).unwrap().bounds;
    assert!(a.bottom() <= 157. && a.right() <= 220.);
    let mut next = Scene::<u8>::new(220., 210., Default::default());
    next.show(
        column().child(
            button(1, "Show").popup(Popup::dialog(
                5,
                card()
                    .child(button(2, "Confirm"))
                    .child(button(3, "Cancel")),
            )),
        ),
    );
    next.finish();
    assert_eq!(next.dismiss_action(), Some(&5));
    assert!(!next.is_menu());
    assert_eq!(next.focus_next(false), Some(2));
    assert_eq!(next.focus_next(true), Some(3));
}
#[test]
fn tooltip_obeys_focus_and_does_not_own_actions() {
    for (keyboard, want) in [(false, false), (true, true)] {
        let input = Input {
            focus: Some(1),
            keyboard,
            ..Default::default()
        };
        let mut scene = Scene::<u8>::new(320., 170., input);
        scene.show(column().child(button(1, "Share").tooltip("Copy link")));
        scene.finish();
        assert_eq!(
            scene
                .layers
                .iter()
                .any(|l| matches!(&l.paint,Paint::Text{value,..} if value=="Copy link")),
            want
        );
        assert_eq!(scene.hits.len(), 1);
        assert!(scene.dismiss_action().is_none());
    }
}
#[test]
fn checkbox_slider_segment_and_disabled_state_use_typed_actions() {
    let slider_model = Slider::new(3.4, 0.0..=10.0, 0.5);
    let mut scene = Scene::<u8>::new(350., 310., Default::default());
    scene.show(col![
        checkbox(1, true, "Layer"),
        slider(2, slider_model, "Amount"),
        segments("tone", [(3, "Light"), (4, "Dark")], 1),
        checkbox(5, false, "Locked").enabled(false),
        progress(0.4),
    ]);
    assert_eq!(scene.control(&1).unwrap().role, Role::Check(true));
    let track = scene.control(&2).unwrap().bounds;
    assert_eq!(slider_model.value, 3.5);
    assert_eq!(slider_model.at(track, pt(track.cx(), track.cy())), 5.);
    assert_eq!(slider_model.at(track, pt(-10., 0.)), 0.);
    assert_eq!(slider_model.at(track, pt(900., 0.)), 10.);
    assert_eq!(scene.control(&4).unwrap().role, Role::Radio(true));
    assert!(scene.control(&5).is_none());
    assert_eq!(scene.focus_next(true), Some(4));
}
#[test]
fn tab_shows_partly_visible_item_before_leaving_a_list() {
    let mut scene = Scene::<u8>::new(
        300.,
        270.,
        Input {
            focus: Some(1),
            keyboard: true,
            ..Default::default()
        },
    );
    scene.show(col![
        column()
            .scroll(10, 0.)
            .height(61.)
            .children((1..=5).map(|n| space().height(42.).on_click(n, "Row"))),
        button(6, "Next")
    ]);
    assert!(
        matches!(scene.tab_step(false),TabStep::Reveal{scroll:10,target:2,offset} if (offset-23.).abs()<0.05)
    );
    scene.input.focus = Some(2);
    assert!(matches!(
        scene.tab_step(false),
        TabStep::More {
            scroll: 10,
            reverse: false,
            ..
        }
    ));
}
#[test]
fn select_commits_to_signal_and_restores_its_closed_state() {
    let selected = Signal::new(0);
    let tree = LayoutTree::new();
    let frame = || {
        let mut s = Scene::new(270., 188., Input::default());
        let area = s.bounds;
        tree.mount(
            &mut s,
            area,
            component(|cx| {
                cx.select(
                    "Theme",
                    &["Mica", "Smoke", "Teal", "Linen", "Coral", "Sky"],
                    &selected,
                )
            }),
        );
        s.finish();
        s
    };
    let a = frame();
    a.hits[0].id.dispatch(Interaction::Click);
    let b = frame();
    assert!(b.is_menu());
    assert_eq!(b.scrolls.len(), 1);
    assert!(b.scrolls[0].1.limit > 0.);
    b.hits
        .iter()
        .find(|x| x.label == "Smoke")
        .unwrap()
        .id
        .dispatch(Interaction::Click);
    let c = frame();
    assert_eq!(selected.get(), 1);
    assert!(!c.is_menu());
    assert!(c.hits[0].label.contains("Smoke"));
}
