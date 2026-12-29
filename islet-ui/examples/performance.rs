//! Repeatable CPU work measurements. This program deliberately does not
//! measure GPU presentation. Use studio --profile <csv> for native submits.
use islet_ui::*;
use std::{cell::Cell, hint::black_box, time::Instant};

fn bench(name: &str, n: usize, mut step: impl FnMut(usize)) {
    let mut samples = Vec::with_capacity(n);
    for i in 0..n {
        let begin = Instant::now();
        step(i);
        samples.push(begin.elapsed().as_nanos());
    }
    samples.sort_unstable();
    let micros = |p: usize| samples[p * n / 100] as f64 / 1000.;
    println!(
        "{name:<38} n={n:<6} p50={:>9.3} us   p95={:>9.3} us   p99={:>9.3} us",
        micros(50),
        micros(95),
        micros(99)
    );
}
fn main() {
    println!(
        "Islet {} / {} {} / CPU only",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    clear_text_cache();
    let prose="多语言文字随容器宽度改变。每一行都会重新选择断行位置，同时保留原始内容。 A picture moves through the paragraphs while the words flow around its contour. Rust, Ελληνικά, ひらがな, e\u{301}, 🧑‍💻. ".repeat(14);
    let start = Instant::now();
    let para = Paragraph::prepare(&prose, font(15.).wrap());
    println!(
        "Prepared {} Unicode scalars in {:.3} ms, native metrics = {}",
        prose.chars().count(),
        start.elapsed().as_secs_f64() * 1000.,
        para.native_metrics()
    );
    let before = text_cache_stats();
    bench("One prepared paragraph / width", 2000, |i| {
        black_box(para.measure(254. + (i % 730) as f32));
    });
    println!(
        "Additional shaping passes during reflow = {}",
        text_cache_stats().shaped - before.shaped
    );
    let mut rich = RichText::<()>::new(font(15.))
        .text(prose)
        .float(
            Exclusion::new(Align::Center, 15., 165., 230.).ellipse(),
            |_, _| {},
        )
        .justified()
        .prepare();
    let before = text_cache_stats();
    bench("Animated ellipse / rich text", 1000, |i| {
        rich.figure_mut(0).unwrap().progress = (i % 100) as f32 / 100.;
        black_box(rich.layout().measure(740.));
    });
    println!(
        "Additional shaping passes around figure = {}",
        text_cache_stats().shaped - before.shaped
    );
    let n = 100_000;
    let rows = VirtualList::new().overscan(2);
    let tree = LayoutTree::new();
    let built = Cell::new(0usize);
    let mut frame = |i: usize| {
        built.set(0);
        let items = rows.fixed(n, 48., |i| {
            built.set(built.get() + 1);
            row![
                text(format!("#{i}")).code().width(87.),
                text("Local project").medium().flex(1.),
                toggle(i, i % 2 == 1, "Active")
            ]
            .padding((14., 4.))
            .gap(10.)
        });
        let root = col![items].scroll(n, 1_200_000. + i as f32 * 17.);
        let mut s = Scene::new(640., 672., Input::default());
        let b = s.bounds;
        tree.mount(&mut s, b, root);
        black_box(s);
        assert!(built.get() <= 19);
    };
    frame(0);
    let before = text_cache_stats();
    bench("100,000 rows / build, layout and draw", 1300, &mut frame);
    println!("Viewport 672 DIP, row 48 DIP, overscan 2 per side, last built = {}, shapes while scrolling = {}",built.get(),text_cache_stats().shaped-before.shaped);
    let mut index = RowHeights::new(0..n, 48.);
    bench("100,000 mixed heights / update + seek", 10000, |i| {
        index.measure(i * 41 % n, (34 + i % 107) as f32);
        black_box(index.visible((i * 77 % n) as f32 * 46., 672., 2));
    });
    let mut s: Scene<usize> = Scene::new(320., 780., Default::default());
    let area = s.bounds;
    let panel = |i| {
        column()
            .children((0..15).map(|j| {
                row![
                    text(format!("Item {j}")).flex(1.),
                    toggle(j, j % 2 == 1, "Select")
                ]
                .height(52.)
            }))
            .palette(if i % 2 == 0 {
                Palette::default()
            } else {
                Theme::dark().colors()
            })
    };
    tree.mount(&mut s, area, panel(0));
    bench("Theme switch / 15 controls", 1000, |i| {
        let mut s = Scene::new(320., 780., Default::default());
        tree.mount(&mut s, area, panel(i));
        black_box(s);
        assert_eq!(tree.stats().measured, 0);
    });
    println!(
        "Theme switch: {} nodes, {} created, {} measured.",
        tree.stats().nodes,
        tree.stats().created,
        tree.stats().measured
    );
    let mut static_view = Retained::new();
    let draw = |i: usize| {
        Scene::new(
            320.,
            780.,
            Input {
                hover: Some(i % 15),
                ..Default::default()
            },
        )
    };
    bench("Pointer move / rebuild 15 controls", 2000, |i| {
        let mut s = draw(i);
        tree.mount(&mut s, area, panel(0));
        black_box(s);
    });
    bench("Pointer move / retained 15 controls", 2000, |i| {
        let mut s = draw(i);
        static_view.mount(&mut s, area, || panel(0));
        black_box(s);
    });
    println!(
        "Retained layout passes for 2000 pointer moves = {}",
        static_view.layouts()
    );
    assert_eq!(static_view.layouts(), 1);
}
