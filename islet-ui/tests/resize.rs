use islet_ui::*;
use std::time::{Duration, Instant};

#[test]
fn segment_indicator_tracks_reflow_without_a_spring_on_window_coordinates() {
    let start = Instant::now();
    let time = Timeline::default();
    let tree = LayoutTree::new();
    let theme = Theme::light();
    let panel = theme.colors().card;
    let render = |n: u64, selected: usize, x: f32, y: f32, w: f32, reduced: bool| {
        let mut s = Scene::<u8>::new(
            1540.,
            930.,
            Input {
                timeline: time.clone(),
                ..Default::default()
            },
        );
        time.begin(start + Duration::from_millis(n), reduced);
        let e =
            segments(31, [(1, "宋体"), (2, "黑体"), (3, "楷体")], selected).theme(theme.clone());
        tree.at_width(e, w).draw(&mut s, pt(x, y));
        s.finish();
        let hot = time.finish();
        let bg = s
            .layers
            .iter()
            .find(|l| matches!(l.paint,Paint::Box{fill:Fill::Solid(c),..} if c==panel))
            .unwrap();
        let mark = bg.transform.bounds(bg.bounds);
        let hit = s.control(&(selected as u8 + 1)).unwrap().bounds;
        assert_eq!(mark.y, hit.y);
        assert_eq!(mark.h, hit.h);
        assert!(mark.x >= x - 0.01 && mark.right() <= x + w + 0.01);
        (mark, hit, hot)
    };
    for i in 0..160 {
        let (actual, want, hot) = render(
            i * 9,
            1,
            ((i * 13) % 93) as f32,
            ((i * 27) % 401) as f32,
            280. + ((i * 37) % 355) as f32,
            false,
        );
        assert_eq!(actual, want, "resize frame {i}");
        assert!(!hot, "resizing alone requested a follow-up frame");
    }
    let (first, want, hot) = render(1500, 2, 37., 220., 445., false);
    assert!(hot && first.x < want.x);
    let (sliding, want, hot) = render(1533, 2, 20., 110., 383., false);
    assert!(hot && sliding.x < want.x);
    let (at_rest, want, hot) = render(1940, 2, 50., 56., 349., false);
    assert_eq!(at_rest, want);
    assert!(!hot);
    let (instant, want, hot) = render(1950, 0, 80., 342., 405., true);
    assert_eq!(instant, want);
    assert!(!hot);
}

#[test]
fn clamp_then_reverse_keeps_the_original_grab_offset_on_all_edges() {
    for edge in ResizeEdge::ALL {
        let min = pt(410., 300.);
        let max = pt(1200., 900.);
        let original = rect(21., 62., 624., 398.);
        let start_size = pt(original.w, original.h);
        let mut current = original;
        for travel in [
            pt(-820., -725.),
            pt(-760., -715.),
            pt(824., 760.),
            pt(730., 681.),
            pt(-8., -2.),
            pt(0., 0.),
        ] {
            let drag = ResizeDrag {
                edge,
                start_size,
                travel,
            };
            current = drag.apply(current, min, max);
            assert_eq!(current, edge.apply(original, travel, min, max));
        }
        assert_eq!(current, original);
    }
}
