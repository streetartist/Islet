//! A draggable vector specimen, a lettered seal and two linked columns.
//! The silhouette, line breaking and hit geometry share the same coordinates.
use super::*;

const INK: Color = rgb(0x152643);
pub(super) const PAPER: Color = rgb(0xf7f5ee);
const BLUE: Color = rgb(0x1746c7);
const FRAME: Rect = rect(50., 229., 1180., 393.);
const WIDTH: f32 = 456.;
const HEIGHT: f32 = 285.;

const ESSAY:&str=concat!(
    "先看见的是两片蓝。在树影最浓的地方，它们一闪，合拢，消失。再亮起来时，已经越过了半条小径。我把本子摊在膝上，等这位清晨的访客回来。",
    "风停了一会儿。一只蓝闪蝶落在溪边，翅膀竖起，露出褐色的背面。几枚深浅相套的眼斑，像雨水在枯叶上洇开的圈。我这才明白，刚才它就停在离我很近的地方。",
    "我试着在纸上调出那种蓝。先用群青，加一点湖蓝，再在边缘压一笔墨色。每次抬头，颜色都和刚才不一样。有时像午后的海，有时又近乎银白。只要轻轻转一下身，整片翅面便暗下去。",
    "索性收起颜料，只记下光走过的路线。从靠近身体的细纹出发，沿着翅脉向外，在黑色的边缘前停住。那里有几粒小小的白点，仿佛夜里隔着海湾看见的灯。",
    "回程时又经过那条小径。林间已起了风，叶片的正反面交替翻动。我放慢脚步，想从这一片深浅不一的绿里，再等到一次蓝色的闪烁。"
);
pub(super) struct Specimen {
    body: PreparedRich<'static, Action>,
    offset: Signal<Point>,
    ring: MeasuredPath,
    stamp: Paragraph,
}
impl Specimen {
    pub(super) fn new() -> Self {
        let insect = Butterfly::new();
        let figure = Exclusion::new(Align::Center, 42., WIDTH, HEIGHT)
            .path(&insect.outline)
            .gap(19.);
        let body = RichText::new(font(20.))
            .line_height(32.)
            .min_lane(115.)
            .text(ESSAY)
            .float(figure, move |s, b| insect.paint(s, b))
            .prepare();
        let ring = Path::svg("M1140 154 A43 43 0 1 1 1226 154 A43 43 0 1 1 1140 154")
            .unwrap()
            .measure();
        let stamp = Paragraph::prepare(
            "ISLET   •   FIELD   NOTES   •   ISLET   •   FIELD   NOTES   •",
            font(9.3)
                .family("Segoe UI")
                .bold()
                .letter_spacing(0.65)
                .center(),
        );
        Self {
            body,
            offset: Signal::new(pt(0., 0.)),
            ring,
            stamp,
        }
    }
    pub(super) fn nudge(&self, delta: Point) {
        let p = self.offset.get();
        self.offset.set(pt(
            (p.x + delta.x).clamp(-352., 352.),
            (p.y + delta.y).clamp(-39., 62.),
        ));
    }
    pub(super) fn reset(&self) {
        self.offset.set(pt(0., 0.));
    }
    fn columns(offset: Point) -> [Rect; 2] {
        // Move the gutter toward the empty side of the page. At the
        // outer margin the wide column still has room for a useful lane.
        let shift = -0.58 * offset.x;
        [
            rect(FRAME.x, FRAME.y, 564. + shift, FRAME.h),
            rect(FRAME.right() - 564. + shift, FRAME.y, 564. - shift, FRAME.h),
        ]
    }
    pub(super) fn paint(&self, s: &mut Art, demo: Option<f32>) {
        let offset = demo.map_or_else(
            || self.offset.get(),
            |t| {
                let phase = (t / 7.5).clamp(0., 1.) * std::f32::consts::TAU;
                let angle = phase - phase.sin();
                pt(306. * angle.sin(), -29. * (angle * 2.).sin())
            },
        );
        let mut article = self.body.clone();
        let v = article.figure_mut(0).unwrap();
        v.offset = offset.x;
        v.top += offset.y;
        let tag = font(13.).family("Segoe UI").bold().letter_spacing(1.7);
        s.text(
            rect(50., 99., 830., 27.),
            "FIELD NOTES     /     03                                   林 间 手 记",
            tag,
            BLUE,
        );
        s.text(
            rect(46., 124., 360., 85.),
            "蓝闪蝶",
            font(57.).bold().letter_spacing(-2.4),
            INK,
        );
        s.text(
            rect(248., 120., 700., 91.),
            "Blue Morpho",
            font(59.).family("Georgia").letter_spacing(-2.0),
            BLUE,
        );
        s.text_on_path(&self.ring, 0., &self.stamp, BLUE);
        s.outline(rect(1153., 124., 60., 60.), 30., 1., BLUE);
        s.text(
            rect(1153., 123., 60., 60.),
            "03",
            font(27.).family("Georgia").center(),
            BLUE,
        );
        let mut columns = Self::columns(offset);
        let mut cursor = InlineCursor::default();
        article
            .layout()
            .balance_columns(cursor, FRAME, &mut columns);
        article.draw_columns(s, &mut cursor, FRAME, &columns, INK);
        s.line(pt(45., 640.), pt(W - 45., 640.), 1., INK.alpha(0.25));
        s.dot(55., 674., 5., BLUE);
        s.text(
            rect(74., 655., 520., 38.),
            "拖动蝴蝶，文字会沿翅缘重新排列",
            font(16.).medium(),
            INK,
        );
        s.text(
            rect(770., 655., 325., 38.),
            "也可用方向键微调位置",
            font(15.).end(),
            INK.alpha(0.72),
        );
        let r = rect(1120., 655., 108., 37.);
        let hot = s.interact(Action::Recenter, r, 20., Role::Button, "蝴蝶归位");
        if hot.hovered {
            s.fill(r, 20., BLUE)
        } else {
            s.outline(r, 20., 1., BLUE)
        }
        s.text(
            r,
            "归位",
            font(15.).medium().center(),
            if hot.hovered { PAPER } else { BLUE },
        );
    }
}

// All art is drawn as geometry. One half is reflected across the thorax.
struct Butterfly {
    outline: Path,
    wing: Path,
    blue: Path,
    lower: Path,
    veins: Path,
    glints: Path,
    antenna: Path,
    eyes: Path,
    bands: Path,
}
impl Butterfly {
    fn new() -> Self {
        let svg = |d: &str| Path::svg(d).expect("specimen path");
        let wing=svg("M0 119 C34 66 90 28 184 4 Q217 -5 225 9 C232 17 227 45 220 61 Q226 72 215 85 Q221 96 207 109 Q211 120 198 130 Q198 143 181 151 L154 158 Q179 168 167 195 Q166 213 152 220 Q150 238 130 245 Q121 262 99 263 Q79 283 58 273 Q34 286 25 264 Q9 241 0 176 Z");
        let mut outline = wing.clone();
        outline
            .0
            .extend(wing.transformed(Transform::scale(-1., 1.)).0);
        let blue=svg("M4 129 C38 72 108 29 193 15 Q175 33 197 49 Q179 60 191 74 Q172 82 185 101 Q166 103 171 121 Q155 121 152 141 C93 153 61 156 8 156 Z");
        let lower=svg("M7 147 C44 144 108 140 141 157 Q158 173 146 193 Q131 192 129 209 Q114 209 110 226 Q96 222 86 241 Q68 234 54 251 Q40 239 33 248 Q16 216 7 157 Z");
        let veins=svg("M4 139 C54 82 122 34 202 11 M5 139 Q84 74 199 46 M6 140 Q98 90 200 72 M4 142 Q75 116 199 99 M6 145 Q92 141 190 119 M6 150 Q69 155 171 148 M5 153 C50 145 121 161 156 190 M6 150 Q89 161 139 210 M6 152 Q75 169 118 227 M5 152 Q68 177 94 240 M6 152 Q48 186 63 252 M6 153 Q37 213 35 249 M97 63 Q91 74 104 83 Q97 95 114 105 Q109 118 121 131 M50 161 Q47 174 37 186");
        let glints=svg("M19 122 Q93 48 168 28 M20 134 Q87 84 172 56 M16 139 Q100 101 160 90 M20 144 Q110 123 155 118 M18 158 Q88 160 138 185 M18 163 Q78 181 111 216 M19 168 Q57 203 75 235 M22 181 Q40 217 46 231");
        let antenna = svg("M2 115 Q10 78 42 55");
        let eyes=svg("M206 15 Q221 7 214 25 Q203 39 206 15Z M201 49 Q214 35 212 49 Q208 61 201 49Z M199 71 Q206 62 204 73 Q200 79 199 71Z M49 259 Q61 251 72 259 Q58 268 49 259Z M87 249 Q97 237 109 241 Q103 250 87 249Z M115 235 Q121 223 133 223 Q131 231 115 235Z");
        let bands=svg("M3 151 C65 137 141 137 177 154 Q123 145 87 152 Q65 153 12 158Z M2 136 Q14 119 62 94 Q19 129 20 141 Q17 157 45 188 Q20 174 13 166 Q10 192 22 221 Q6 201 2 177Z");
        Self {
            outline,
            wing,
            blue,
            lower,
            veins,
            glints,
            antenna,
            eyes,
            bands,
        }
    }
    fn paint(&self, s: &mut Art, b: Rect) {
        let bounds = self.outline.bounds();
        let space = Transform::translate(b.x, b.y)
            .child(Transform::scale(b.w / bounds.w, b.h / bounds.h))
            .child(Transform::translate(-bounds.x, -bounds.y));
        let black = rgb(0x0d1833);
        let aqua = rgb(0x59e5fa);
        s.transform(space, |s| {
            let hot = s.interact_path(Action::Specimen, &self.outline, Role::Drag, "移动蓝闪蝶");
            let lit = hot.hovered || hot.pressed;
            for k in [-1., 1.] {
                s.transform(Transform::scale(k, 1.), |s| {
                    let art = rect(-2., -2., 236., 290.);
                    s.path(
                        art,
                        self.wing.clone(),
                        Fill::Linear(pt(210., 0.), pt(94., 245.), rgb(0x202e50), black),
                        0.,
                    );
                    let shine = if lit { rgb(0x68fcff) } else { rgb(0x3ae5ff) };
                    s.path(
                        art,
                        self.lower.clone(),
                        Fill::Radial(
                            rect(-52., 96., 212., 227.),
                            pt(23., -5.),
                            shine,
                            rgb(0x1828b9),
                        ),
                        0.,
                    );
                    s.path(
                        art,
                        self.blue.clone(),
                        Fill::Radial(
                            rect(-32., -30., 228., 210.),
                            pt(3., 22.),
                            shine,
                            rgb(0x1031c4),
                        ),
                        0.,
                    );
                    s.path(art, self.glints.clone(), aqua.alpha(0.36), 2.4);
                    s.path(art, self.veins.clone(), black.alpha(0.75), 1.35);
                    s.path(art, self.bands.clone(), black.alpha(0.9), 0.);
                    s.path(art, self.eyes.clone(), PAPER, 0.);
                    for (x, y, r) in [
                        (203., 96., 3.),
                        (193., 118., 2.4),
                        (179., 137., 2.4),
                        (156., 192., 3.),
                        (143., 211., 2.2),
                        (129., 233., 1.4),
                        (93., 255., 2.),
                        (61., 270., 1.8),
                        (35., 259., 2.5),
                    ] {
                        s.dot(x, y, r, aqua)
                    }
                    s.path(art, self.antenna.clone(), black, 1.5);
                    s.dot(42., 55., 2.3, black);
                });
            }
            s.fill(rect(-5.6, 118., 11.2, 89.), 6., black);
            s.fill(rect(-9., 114., 18., 43.), 9., black);
            s.dot(0., 111., 7., black);
            for i in 0..7 {
                s.line(
                    pt(-3., 158. + 6. * i as f32),
                    pt(3., 158. + 6. * i as f32),
                    1.2,
                    rgb(0x657ca5),
                )
            }
            s.dot(0., 121., 2.6, BLUE);
        })
    }
}
#[test]
fn check_specimen_flow() {
    let mut article = Specimen::new().body;
    let mut overflow = 0;
    let mut example = pt(0., 0.);
    let mut worst = 0;
    let mut best = usize::MAX;
    for x in -352..=352 {
        for y in -39..=62 {
            let offset = pt(x as f32, y as f32);
            let f = article.figure_mut(0).unwrap();
            f.top = 42. + offset.y;
            f.offset = offset.x;
            let mut cursor = InlineCursor::default();
            let mut count = 0;
            let mut columns = Specimen::columns(offset);
            article
                .layout()
                .balance_columns(cursor, FRAME, &mut columns);
            article
                .layout()
                .columns(&mut cursor, FRAME, &columns, |line| {
                    assert!(line.region.w >= 114.99);
                    article.layout().fragments(line, |frag| {
                        count += article.layout().materialize(&frag).unwrap().chars().count()
                    });
                });
            if !cursor.finished() || count != ESSAY.chars().count() {
                overflow += 1;
                if count < best {
                    best = count;
                    example = offset;
                }
            }
            worst = worst.max(count);
        }
    }
    assert_eq!(
        overflow, 0,
        "first clipped example {example:?}, min {best}, full {worst}"
    );
}
