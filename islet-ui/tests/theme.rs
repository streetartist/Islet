use islet_ui::*;
#[derive(Debug)]
struct BadgeColor(Color);

#[test]
fn inherited_scopes_and_instance_overrides_keep_correct_layout() {
    let theme = Theme::light()
        .provide(BadgeColor(rgb(0x112233)))
        .style(
            "Button",
            Style::new().radius(7.).padding((25., 8.)).min_height(40.),
        )
        .style("call", Style::new().radius(13.).background(rgb(0x123456)));
    let layout = LayoutTree::new();
    let paint = |colors: Palette| {
        let root = col![
            button(1, "Default"),
            button(2, "Class").class("call"),
            button(3, "Custom")
                .class("call")
                .radius(3.)
                .padding(4.)
                .min_height(24.),
            canvas(|s, b, _| s.fill(b, 3., s.theme().get::<BadgeColor>().unwrap().0))
                .height(15.)
                .palette(Palette::default()),
            input(4, "", "Name")
        ]
        .theme(theme.clone().palette(colors));
        let mut s = Scene::new(320., 360., Input::default());
        let tree = layout.at_width(root, 320.);
        tree.draw(&mut s, pt(0., 0.));
        s
    };
    let s = paint(Palette::default());
    assert_eq!(s.control(&1).unwrap().radius, 7.);
    assert_eq!(s.control(&2).unwrap().radius, 13.);
    assert_eq!(s.control(&3).unwrap().radius, 3.);
    assert!(s.control(&3).unwrap().bounds.h < s.control(&1).unwrap().bounds.h);
    assert!(s
        .layers
        .iter()
        .any(|l| matches!(l.paint,Paint::Box{fill:Fill::Solid(c),..} if c==rgb(0x112233))));
    let night = paint(Theme::dark().colors());
    assert_eq!(layout.stats().measured, 0);
    assert_eq!(layout.stats().created, 0);
    assert!(night.damage(&s).is_some());
}
#[test]
fn typography_is_inherited_and_subtree_scoped() {
    let theme = Theme::dark().type_scale(1.5);
    let root = col![
        text("body"),
        text("title").heading(),
        text("small").theme(Theme::light()),
        text("final")
    ]
    .theme(theme);
    let mut s: Scene<()> = Scene::new(430., 280., Input::default());
    s.show(root);
    let sizes: Vec<_> = s
        .layers
        .iter()
        .filter_map(|l| match &l.paint {
            Paint::Text { font, .. } => Some(font.size),
            _ => None,
        })
        .collect();
    assert_eq!(sizes, vec![21., 31.5, 14., 21.]);
}
#[test]
fn material_and_canvas_respect_clock_visibility_and_transforms() {
    let mut s: Scene<()> = Scene::new(400., 270., Input::default());
    let now = std::time::Instant::now();
    s.input.pointer = Some(pt(60., 60.));
    s.input.timeline.begin(now, false);
    s.transform(Transform::scale(2., 2.), |s| {
        s.mount(
            rect(10., 15., 120., 100.),
            card()
                .material(
                    Shader::new("float4 shade(float2 p){return float4(p,0,1);}")
                        .live(30)
                        .interactive(),
                )
                .radius(12.),
        )
    });
    assert!(s.input.timeline.finish());
    let v = s
        .layers
        .iter()
        .find_map(|l| match &l.paint {
            Paint::Shader(v) => Some(v),
            _ => None,
        })
        .unwrap();
    assert_eq!(v.pointer, pt(20., 15.));
    assert_eq!(v.radius, 12.);
    let interval = s.input.timeline.next_wakeup().unwrap().duration_since(now);
    assert_eq!(interval.as_millis(), 33);
    s.input.timeline.begin(now, true);
    s.shader(s.bounds, Shader::new("").live(60));
    assert!(!s.input.timeline.finish());
}

#[test]
fn global_square_theme_reaches_paint_hit_shapes_and_chrome() {
    let theme = Theme::light().corner_radius(0.);
    let mut s = Scene::<u8>::new(410., 560., Default::default());
    s.show(
        card()
            .child(button(1, "Save"))
            .child(input(2, "Name", "Name"))
            .child(toggle(3, true, "Sync"))
            .child(checkbox(4, true, "Text"))
            .child(slider(5, Slider::new(5., 0.0..=10., 1.), "Size"))
            .child(progress(0.5))
            .child(segments("mode", [(6, "A"), (7, "B")], 0))
            .theme(theme.clone()),
    );
    assert_eq!(theme.radius_for("Window", 22.), 0.);
    for id in 1..=7 {
        assert_eq!(s.control(&id).unwrap().radius, 0., "control {id}");
    }
    let mut count = 0;
    for l in &s.layers {
        if let Paint::Box { radius, .. } = l.paint {
            assert_eq!(radius, 0., "box {:?}", l.bounds);
            count += 1;
        }
    }
    assert!(count >= 10);
}
#[test]
fn kind_class_and_explicit_corner_override_the_global_default() {
    let theme = Theme::dark()
        .corner_radius(0.)
        .style("Button", Style::new().radius(5.))
        .style("Primary", Style::new().radius(12.));
    let mut s = Scene::<u8>::new(380., 250., Default::default());
    s.show(
        col![
            button(1, "One"),
            button(2, "Two").class("Primary"),
            button(3, "Three").class("Primary").radius(3.)
        ]
        .theme(theme),
    );
    for (id, want) in [(1, 5.), (2, 12.), (3, 3.)] {
        assert_eq!(s.control(&id).unwrap().radius, want);
    }
}
