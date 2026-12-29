use super::*;
use std::f32::consts::TAU;
const INK: Color = rgb(0x19180e);
const PAPER: Color = rgb(0xffe622);
const VERMILION: Color = rgb(0xec4923);
fn label(size: f32) -> Font {
    font(size).family("Segoe UI").bold().letter_spacing(1.65)
}
fn serif(size: f32) -> Font {
    font(size).family("Georgia")
}

pub(super) struct Article {
    pages: [PreparedRich<'static, Action>; 2],
    trees: [LayoutTree; 2],
}
impl Article {
    pub(super) fn new() -> Self {
        let flow = |id: Action, text: &str, link: &str, rest: &str, art: fn(&mut Art, Rect)| {
            RichText::new(font(22.).family("Segoe UI"))
                .line_height(31.)
                .justified()
                .highlight(INK, PAPER)
                .text(text)
                .link(id, link)
                .text(rest)
                .float(Exclusion::new(Align::End, 101., 163., 151.).gap(8.), art)
                .prepare()
        };
        let east=flow(Action::Island,"On the quiet side of the island, a path of white stones leads to the ","old lighthouse",
            ". Every evening, a keeper climbs the narrow stairs to light a lantern. From the sea, it looks like a single star, low on the horizon. A boat turns home. The last gull folds its wings and the harbour goes still.",lighthouse);
        let north=flow(Action::Peak,"A little further north, above the last row of houses, stands ","Mount Sol",
            ". The trail bends through a grove of pines before it reaches the ridge. On a clear morning, you can see both shores from here. In winter, a line of cloud settles below the summit and the whole island seems to float.",mountain);
        Self {
            pages: [east, north],
            trees: Default::default(),
        }
    }
    pub(super) fn paint(&self, s: &mut Art, pinned: [bool; 2]) {
        s.text(
            rect(45., 110., 248., 28.),
            "FIELD NOTES    01",
            label(14.),
            INK,
        );
        s.text(
            rect(43., 145., 245., 83.),
            "Island",
            serif(60.).letter_spacing(-2.3),
            INK,
        );
        s.text(
            rect(43., 206., 245., 83.),
            "Atlas",
            serif(60.).letter_spacing(-2.3),
            INK,
        );
        emblem(s, pt(118., 391.), 65.);
        s.text(
            rect(46., 495., 241., 27.),
            "岛屿手记",
            font(16.).medium().letter_spacing(3.),
            INK,
        );
        s.text(
            rect(46., 532., 225., 57.),
            "悬停展开插图\\n点击固定，再点收起".replace("\\n", "\n"),
            font(14.5).wrap(),
            INK,
        );
        s.line(pt(288., 116.), pt(288., 602.), 1., INK.alpha(0.32));
        for (i, (id, title, note)) in [
            (
                Action::Island,
                "01    /    EAST SHORE",
                "灯塔亮起，归航的船沿着光走。",
            ),
            (
                Action::Peak,
                "02    /    NORTH RIDGE",
                "在山脊上，可以同时望见两边的海。",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let x = 327. + i as f32 * 473.;
            let width = 431.;
            let mut flow = self.pages[i].clone();
            let hot = s.input.hover == Some(id) || s.input.focus == Some(id) && s.input.keyboard;
            let progress =
                s.input
                    .timeline
                    .spring(("figure", i), (hot || pinned[i]) as u8 as f32, 11.);
            flow.figure_mut(0).unwrap().progress = progress;
            let title = row![text(title).font(label(14.)), spacer()]
                .when(pinned[i], |v| {
                    v.child(
                        text("已固定")
                            .font(font(13.).medium())
                            .ink(INK)
                            .padding((10., 3.))
                            .radius(20.)
                            .border(INK, 1.),
                    )
                })
                .height(26.);
            let view = col![
                title,
                flow.into_element(),
                text(note).font(font(15.).medium()).ink(INK.alpha(0.74))
            ]
            .gap(18.)
            .ink(INK);
            let arranged = self.trees[i].at_width(view, width);
            arranged.draw(s, pt(x, 111.));
        }
        s.line(pt(42., 640.), pt(W - 42., 640.), 1., INK.alpha(0.36));
        s.text(
            rect(46., 653., 440., 39.),
            "ISLET    /    TYPE STUDIES",
            label(13.),
            INK,
        );
        for i in 0..2 {
            let c = if pinned[i] { VERMILION } else { INK };
            s.dot(881. + i as f32 * 18., 673., 4.5, c);
        }
        s.text(
            rect(944., 653., 292., 39.),
            "流动排版  ·  双栏 / 悬停 / 固定",
            font(14.).end(),
            INK,
        );
    }
}
fn emblem(s: &mut Art, c: Point, r: f32) {
    s.dot(c.x + 24., c.y - 23., 22., VERMILION);
    for i in 0..5 {
        let y = c.y + 6. + i as f32 * 9.;
        let mut path = Path::at(c.x - r, y);
        for j in 0..4 {
            let x = c.x - r + j as f32 * r / 2.;
            path = path.cubic(
                pt(x + r / 6., y - 14.),
                pt(x + r / 3., y + 14.),
                pt(x + r / 2., y),
            );
        }
        s.path(rect(c.x - r, y - 10., r * 2., 20.), path, INK, 2.);
    }
    s.outline(
        rect(c.x - r - 7., c.y - r - 7., 2. * r + 14., 2. * r + 14.),
        r + 7.,
        1.5,
        INK,
    );
}
fn art(s: &mut Art, r: Rect, draw: impl FnOnce(&mut Art)) {
    let k = (r.w / 166.).min(r.h / 152.);
    s.transform(
        Transform::translate(r.cx(), r.cy())
            .child(Transform::scale(k, k))
            .child(Transform::translate(-83., -76.)),
        draw,
    );
}
fn line(s: &mut Art, a: (f32, f32), b: (f32, f32), w: f32) {
    s.line(pt(a.0, a.1), pt(b.0, b.1), w, INK)
}
fn path(s: &mut Art, svg: &str, stroke: f32) {
    let v = Path::svg(svg).unwrap();
    s.path(rect(0., 0., 166., 152.), v, INK, stroke)
}
fn lighthouse(s: &mut Art, r: Rect) {
    art(s, r, |s| {
        s.dot(114., 45., 30., VERMILION);
        for j in 0..18 {
            let a = j as f32 * TAU / 18.;
            line(
                s,
                (68. + a.cos() * 21., 35. + a.sin() * 13.),
                (68. + a.cos() * 30., 35. + a.sin() * 20.),
                1.,
            );
        }
        path(
            s,
            "M8 121 L30 116 L45 103 L62 104 L74 97 L96 100 L104 109 L127 113 L155 121 Z",
            1.7,
        );
        path(s,"M55 103 L61 46 H76 L83 99 M54 44 H84 V39 H54 Z M60 39 V24 H77 V39 M56 24 L68 13 L81 24 Z M68 13 V7",1.8);
        s.fill(rect(63., 27., 11., 9.), 1., INK);
        for j in 0..4 {
            let y = 53. + j as f32 * 12.;
            line(s, (60. - j as f32, y + 7.), (76. + j as f32, y), 2.);
            line(s, (60. - j as f32, y + 10.), (76. + j as f32, y + 3.), 1.);
        }
        s.fill(rect(66., 88., 6., 11.), 2., INK);
        for j in 0..13 {
            let x = 42. + j as f32 * 5.;
            line(s, (x, 118.), (x + 9., 107. + ((j * 7) % 7) as f32), 0.85);
        }
        for j in 0..4 {
            let y = 125. + j as f32 * 5.;
            let x = 11. + (j * 17 % 25) as f32;
            line(s, (x, y), (142. - j as f32 * 9., y), 1.1);
        }
        path(
            s,
            "M105 76 Q111 72 115 79 Q119 72 127 71 M123 90 Q132 85 136 91 Q137 85 145 84",
            1.5,
        );
    })
}
fn mountain(s: &mut Art, r: Rect) {
    art(s, r, |s| {
        s.dot(42., 52., 29., VERMILION);
        path(s,"M7 119 L37 76 L49 82 L85 22 L95 40 L103 45 L141 106 L151 111 L160 122 M20 116 L58 98 L85 23 M85 23 L92 83 L130 118 M92 83 L119 96 L133 105 M39 114 L66 89 L81 58 L77 96 L58 110",1.6);
        path(s, "M64 58 L74 51 L78 60 L85 43 L95 55 L99 52 L113 59", 1.4);
        for j in 0..10 {
            let x = 91. + j as f32 * 4.6;
            let y = 61. + j as f32 * 6.;
            line(s, (x, y), (x + 13., y + 18.), 1.);
            line(s, (x + 3., y + 9.), (x + 15., y + 23.), 0.9);
        }
        for j in 0..3 {
            let y = 125. + j as f32 * 6.;
            line(
                s,
                (14. + j as f32 * 14., y),
                (153. - j as f32 * 17., y),
                1.1,
            )
        }
        path(s, "M109 21 H135 M121 26 H156 M13 89 H26 M4 94 H20", 1.);
        for j in 0..6 {
            let x = 22. + j as f32 * 7.;
            let h = 9. + ((j * 7) % 10) as f32;
            line(s, (x, 120.), (x, 120. - h), 1.2);
            for l in 0..3 {
                let y = 120. - h + l as f32 * 3.;
                line(s, (x - 4., y + 6.), (x, y), 1.1);
                line(s, (x, y), (x + 4., y + 6.), 1.1)
            }
        }
    })
}
pub(super) fn cursor(s: &mut Art, time: f32) {
    let at = |id| {
        s.control(&id)
            .map(|v| pt(v.bounds.cx(), v.bounds.cy() + 3.))
            .unwrap_or_default()
    };
    let a = at(Action::Island);
    let b = at(Action::Peak);
    let from = pt(156., 482.);
    let p = Clip::new(from)
        .hold(0.1)
        .to(0.66, a, Ease::Smoother)
        .hold(1.74)
        .to(0.55, b, Ease::Smoother)
        .hold(2.15)
        .to(0.55, a, Ease::Smoother)
        .hold(1.2)
        .to(0.5, pt(271., 145.), Ease::Smooth)
        .at(time);
    let scale = 1. - 0.18 * Cue(time).after(4.60).envelope(0.1, 0.04, 0.12);
    s.transform(
        Transform::translate(p.x, p.y).child(Transform::scale(scale, scale)),
        |s| {
            let cursor = Path::svg("M0 0 L3 26 L10 19 L16 31 L21 28 L15 17 L25 16 Z").unwrap();
            let bounds = rect(-2., -2., 30., 37.);
            s.path(bounds, cursor.clone(), INK, 3.);
            s.path(bounds, cursor, rgb(0xffffff), 0.);
        },
    )
}
