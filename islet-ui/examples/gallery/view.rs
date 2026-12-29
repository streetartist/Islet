use islet_ui::{win::window, *};
use std::{cell::Cell, rc::Rc};

const LAGOON: Shader = material!("lagoon", "lagoon.hlsl");
const COUNT: usize = 100_000;
const ROW: f32 = 50.;
#[derive(Clone, Copy)]
struct Scheme {
    name: &'static str,
    caption: &'static str,
    colors: [u32; 4],
    accent: u32,
}
const SETS: [Scheme; 4] = [
    Scheme {
        name: "暮色群岛",
        caption: "DUSK  ARCHIPELAGO",
        colors: [0x15224b, 0xffaa72, 0xab88bb, 0x141932],
        accent: 0x6a52dc,
    },
    Scheme {
        name: "月下松湾",
        caption: "MOONLIT  INLET",
        colors: [0x09162f, 0x81dfce, 0x396f99, 0x081c2a],
        accent: 0x066c6a,
    },
    Scheme {
        name: "云上桃源",
        caption: "APRICOT  VALLEY",
        colors: [0x913953, 0xffc86e, 0xf28578, 0x421e3d],
        accent: 0xb53454,
    },
    Scheme {
        name: "雾隐蓝山",
        caption: "MISTY  RIDGES",
        colors: [0x162377, 0x9cd5ff, 0x6378ce, 0x0d1738],
        accent: 0x2d53c9,
    },
];
fn scheme(n: usize) -> Scheme {
    if let Some(v) = SETS.get(n) {
        return *v;
    }
    let hue = ((n as f64 * 137.50776405) % 360.) as f32;
    let channel = |h: f32, s: f32, l: f32| {
        let f = |v: f32| {
            let t = (h / 30. + v).rem_euclid(12.);
            let c = l - (s * l.min(1. - l)) * (t - 3.).min(9. - t).clamp(-1., 1.);
            (c * 255.).round() as u32
        };
        (f(0.) << 16) | (f(8.) << 8) | f(4.)
    };
    let shift = 76. + (n % 95) as f32;
    Scheme {
        name: "光谱群岛",
        caption: "SPECTRAL  ISLANDS",
        colors: [
            channel(hue, 0.58, 0.21),
            channel(hue + shift, 0.94, 0.73),
            channel(hue + shift * 0.36, 0.45, 0.58),
            channel(hue, 0.48, 0.12),
        ],
        accent: channel(hue, 0.70, 0.35),
    }
}
fn tone(n: usize, dark: bool) -> Theme {
    let scheme = scheme(n);
    let accent = if dark {
        rgb(scheme.colors[1]).blend(rgb(0xffffff), 0.14)
    } else {
        rgb(scheme.accent)
    };
    let p = if dark {
        Palette {
            surface: rgb(0x11131a),
            card: rgb(0x1a1d27),
            raised: rgb(0x292d3a),
            line: rgb(0x323747),
            text: rgb(0xf1f3ff),
            muted: rgb(0xafb6c8),
            accent,
            on_accent: rgb(0x101322),
            focus: accent,
        }
    } else {
        Palette {
            surface: rgb(0xf6f6fa),
            card: rgb(0xffffff),
            raised: rgb(0xefeef4),
            line: rgb(0xe6e5ec),
            text: rgb(0x1c1c27),
            muted: rgb(0x686978),
            accent,
            on_accent: rgb(0xffffff),
            focus: accent,
        }
    };
    Theme::new(p)
        .style("Button", Style::new().radius(14.).padding((16., 10.)))
        .style("Card", Style::new().radius(21.))
}
#[derive(Clone)]
struct State {
    theme: Signal<Theme>,
    dark: Signal<bool>,
    idx: Signal<usize>,
    page: Signal<usize>,
    reset: Signal<bool>,
    full: Signal<bool>,
    sun_x: Signal<f32>,
    sun_y: Signal<f32>,
    play: Signal<bool>,
    speed: Signal<f32>,
    wave: Signal<f32>,
    seed: Signal<usize>,
    stars: Signal<bool>,
    title: Signal<String>,
    offset: Signal<f32>,
    scroll: Signal<f32>,
    panel: Rc<Cell<Rect>>,
}
impl State {
    fn new() -> Self {
        Self {
            theme: Signal::new(tone(0, false)),
            dark: Signal::new(false),
            idx: Signal::new(0),
            page: Signal::new(0),
            reset: Signal::new(false),
            full: Signal::new(false),
            sun_x: Signal::new(68.),
            sun_y: Signal::new(39.),
            play: Signal::new(true),
            speed: Signal::new(1.),
            wave: Signal::new(72.),
            seed: Signal::new(0),
            stars: Signal::new(true),
            title: Signal::new(String::new()),
            offset: Signal::new(0.),
            scroll: Signal::new(0.),
            panel: Rc::new(Cell::new(Rect::default())),
        }
    }
    fn apply(&self, n: usize, dark: bool) {
        self.idx.set(n);
        self.dark.set(dark);
        self.theme.set(tone(n, dark));
    }
    fn reset(&self) {
        self.apply(0, false);
        self.sun_x.set(68.);
        self.sun_y.set(39.);
        self.play.set(true);
        self.speed.set(1.);
        self.wave.set(72.);
        self.seed.set(0);
        self.stars.set(true);
        self.title.set(String::new());
        self.reset.set(false);
        self.offset.set(0.);
        self.scroll.set(0.);
        self.page.set(0);
    }
    fn preview(&self, cx: &Scope<'_>) -> Widget {
        let s = self.clone();
        let scenery = canvas(move |sc: &mut Scene<Handler>, r, _| {
            s.panel.set(r);
            let n = s.idx.read(Phase::Paint);
            let scheme = scheme(n);
            let time = sc.input.timeline.playback(
                "lake",
                if s.play.read(Phase::Paint) {
                    s.speed.read(Phase::Paint)
                } else {
                    0.
                },
                60,
            );
            let seed = s.seed.read(Phase::Paint) as f32 * 3.7 + 3.81;
            let dims = [
                s.sun_x.read(Phase::Paint) * 0.01,
                s.sun_y.read(Phase::Paint) * 0.01,
                seed,
                s.wave.read(Phase::Paint) * 0.013,
            ];
            let mut shader = LAGOON
                .time(time)
                .rounded(21.)
                .fallback(rgb(scheme.colors[0]));
            for (i, key) in scheme.colors.into_iter().enumerate() {
                let c = rgb(key);
                let channels = [c.0, c.1, c.2];
                let mut params = [0.; 4];
                for j in 0..3 {
                    params[j] =
                        sc.input
                            .timeline
                            .spring(("palette", i, j), channels[j] as f32 / 255., 14.);
                }
                params[3] = dims[i];
                shader = shader.uniform(i, params);
            }
            if !s.stars.read(Phase::Paint) {
                shader.params[2][3] = -seed;
            }
            sc.shader(r, shader);
        })
        .fraction(1., 1.);
        let drag = self.clone();
        let handle = cx.handler("sun", move |ev| {
            if let Interaction::Drag { delta, .. } = ev {
                let size = drag.panel.get();
                drag.sun_x
                    .update(|x| *x = (*x + 100. * delta.x / size.w.max(1.)).clamp(8., 92.));
                drag.sun_y
                    .update(|y| *y = (*y + 100. * delta.y / size.h.max(1.)).clamp(14., 51.));
            }
        });
        let palette = scheme(self.idx.get());
        let title = self.title.get();
        let name = if title.trim().is_empty() {
            palette.name
        } else {
            title.trim()
        };
        let tag = format!("N° {:02}     /     {}", self.idx.get() + 1, palette.caption);
        let header = col![
            text(tag)
                .font(font(10.8).family("Segoe UI").medium().letter_spacing(1.5))
                .ink(rgb(0xf1f2ff)),
            text(name)
                .font(font(37.).family("SimSun").letter_spacing(3.7))
                .ink(rgb(0xffffff)),
        ]
        .gap(9.);
        let white = rgb(0xffffff);
        let playing = self.play.get();
        let play = self.play.clone();
        let player = canvas(move |s: &mut Scene<Handler>, b, _| {
            let x = b.cx();
            let y = b.cy();
            if playing {
                for dx in [-2.5, 2.5] {
                    s.line(pt(x + dx, y - 5.5), pt(x + dx, y + 5.5), 2.7, white);
                }
            } else {
                s.line(pt(x - 3.7, y - 6.), pt(x - 3.7, y + 6.), 2., white);
                s.line(pt(x - 3.7, y - 6.), pt(x + 5., y), 2., white);
                s.line(pt(x - 3.7, y + 6.), pt(x + 5., y), 2., white);
            }
        })
        .square(38.)
        .radius(19.)
        .background(white.alpha(0.15))
        .border(white.alpha(0.25), 1.)
        .hover(white.alpha(0.25))
        .press_scale(0.94)
        .on_click(
            Handler::click("pause", move || play.toggle()),
            if playing {
                "暂停动画"
            } else {
                "播放动画"
            },
        )
        .tooltip(if playing { "暂停" } else { "播放" });
        let expand = self.full.clone();
        let full = self.full.get();
        let expand_btn = canvas(move |s: &mut Scene<Handler>, b, _| {
            for i in [-1., 1.] {
                for j in [-1., 1.] {
                    let d = if full { 3. } else { 7. };
                    let offset = if full { 4. } else { -4. };
                    let p = pt(b.cx() + d * i, b.cy() + d * j);
                    s.line(p, pt(p.x + offset * i, p.y), 1.6, white);
                    s.line(p, pt(p.x, p.y + offset * j), 1.6, white);
                }
            }
        })
        .square(38.)
        .radius(19.)
        .hover(white.alpha(0.13))
        .on_click(
            Handler::click("expand", move || expand.toggle()),
            if full { "打开设置" } else { "隐藏设置" },
        )
        .tooltip(if full { "打开设置" } else { "隐藏设置" });
        let compact = cx.below(720.) && !full;
        let overlay = col![
            header,
            spacer(),
            row![
                player,
                text("拖动天空，移动太阳")
                    .text_size(12.3)
                    .ink(white.alpha(0.88)),
                spacer(),
                expand_btn
            ]
            .gap(11.)
        ]
        .padding(if compact {
            [16., 16., 13., 19.]
        } else {
            [32., 23., 22., 28.]
        })
        .fraction(1., 1.);
        stack![scenery, overlay]
            .radius(21.)
            .flex(1.)
            .drag(handle, "移动太阳")
    }
    fn inspector(&self, cx: &mut Scope<'_>) -> Widget {
        let t = cx.theme().colors();
        let title = |msg: &str| text(msg).text_size(13.).medium();
        let desc = |msg: &str| text(msg).caption().secondary();
        let rule = || space().height(1.).background(t.line);
        let swatch = |scheme: Scheme, selected: bool| {
            canvas(move |s: &mut Scene<Handler>, b, hot| {
                let r = b.pad(3., 3.);
                let c = scheme.colors.map(rgb);
                s.fill(
                    r,
                    12.,
                    Fill::Linear(pt(r.x, r.y), pt(r.right(), r.bottom()), c[0], c[1]),
                );
                s.dot(r.cx(), r.cy(), 7., rgb(0xffefd3));
                if selected || hot.hovered {
                    s.outline(
                        b,
                        14.,
                        if selected { 1.9 } else { 1. },
                        if selected { t.accent } else { t.muted },
                    );
                }
            })
            .height(53.)
            .flex(1.)
        };
        let slider = |msg: &str, signal: &Signal<f32>, range, step, suffix: &str| {
            let value = if step < 1. {
                format!("{:.1}{suffix}", signal.get())
            } else {
                format!("{:.0}{suffix}", signal.get())
            };
            col![
                row![
                    title(msg),
                    spacer(),
                    text(value).text_size(12.6).medium().ink(t.accent)
                ],
                cx.slider(msg, signal, range, step)
            ]
        };
        match self.page.get() {
            0 => {
                let schemes =
                    row()
                        .gap(7.)
                        .children(SETS.into_iter().enumerate().map(|(i, set)| {
                            let v = self.clone();
                            let id =
                                Handler::click(("preset", i), move || v.apply(i, v.dark.get()));
                            let active = i == self.idx.get();
                            swatch(set, active)
                                .action(id, Role::Radio(active), set.name)
                                .tooltip(set.name)
                        }));
                let state = self.clone();
                let night = toggle(
                    Handler::click("night", move || {
                        state.apply(state.idx.get(), !state.dark.get())
                    }),
                    self.dark.get(),
                    "深色界面",
                );
                let form = col![
                    col![
                        row![title("配色"), spacer(), desc(scheme(self.idx.get()).name)],
                        schemes
                    ]
                    .gap(9.),
                    col![
                        title("画面标题"),
                        cx.input(scheme(self.idx.get()).name, &self.title)
                    ]
                    .gap(9.),
                    col![
                        title("山峦轮廓"),
                        cx.select(
                            "山峦轮廓",
                            &["远山叠影", "孤岛微光", "山谷回声", "薄雾海岸", "暮云低垂"],
                            &self.seed
                        )
                    ]
                    .gap(9.),
                    rule(),
                    row![title("深色界面"), spacer(), night],
                ]
                .gap(17.);
                cx.scroll(form, &self.scroll)
            }
            1 => {
                let controls = col![
                    row![
                        title("水面动画"),
                        spacer(),
                        cx.toggle("水面动画", &self.play)
                    ],
                    slider("流动速度", &self.speed, 0.1..=3., 0.1, " ×"),
                    slider("波纹强度", &self.wave, 0.0..=100., 1., "%"),
                    rule(),
                    slider("太阳横向位置", &self.sun_x, 8.0..=92., 1., "%"),
                    slider("太阳纵向位置", &self.sun_y, 14.0..=51., 1., "%"),
                    cx.checkbox("显示星光", &self.stars),
                ]
                .gap(13.);
                cx.scroll(controls, &self.scroll)
            }
            _ => {
                let current = self.idx.get();
                let v = self.clone();
                let list = cx.list_at("spectra", &self.offset, COUNT, ROW, move |i| {
                    let palette = scheme(i);
                    let state = v.clone();
                    let choose =
                        Handler::click(("spectrum", i), move || state.apply(i, state.dark.get()));
                    let name = format!("色板 {:06}", i + 1);
                    let hex = format!("#{:06X}", palette.colors[1]);
                    let dot = row().gap(3.).children(
                        palette
                            .colors
                            .map(|k| space().size(12., 23.).radius(4.).background(rgb(k))),
                    );
                    let mut item = row![
                        dot,
                        text(&name).text_size(12.8).medium().flex(1.),
                        text(hex)
                            .font(font(11.5).family("Consolas"))
                            .secondary()
                            .selectable(Handler::new(("hex", i), |_| {}))
                    ]
                    .padding((10., 0.))
                    .gap(14.)
                    .radius(10.)
                    .hover(t.raised)
                    .action(choose, Role::Radio(i == current), name);
                    if i == current {
                        item = item.background(t.raised).ink(t.accent)
                    }
                    item
                });
                let offset = self.offset.clone();
                let last = self.offset.clone();
                col![
                    row![
                        title("100,000 组色板"),
                        spacer(),
                        text("首项").ink(t.accent).medium().on_click(
                            Handler::click("first", move || {
                                offset.set(0.);
                            }),
                            "跳至首项"
                        ),
                        text("末项").ink(t.accent).medium().on_click(
                            Handler::click("last", move || {
                                last.set(COUNT as f32 * ROW);
                            }),
                            "跳至末项"
                        )
                    ]
                    .gap(12.),
                    list,
                ]
                .gap(13.)
                .flex(1.)
            }
        }
    }
    fn view(&self, cx: &mut Scope<'_>) -> Widget {
        let t = cx.theme().colors();
        let hero = self.preview(cx);
        if self.full.get() {
            return row![hero]
                .padding([0., 16., 16., 16.])
                .align(Cross::Stretch);
        }
        let tabs = cx.segments(["外观", "动效", "色板"], &self.page);
        let toggler = self.reset.clone();
        let mut reset = text("恢复默认")
            .text_size(13.)
            .secondary()
            .medium()
            .padding((8., 8.))
            .radius(10.)
            .hover(t.raised)
            .on_click(
                Handler::click("ask-reset", move || {
                    toggler.set(true);
                }),
                "恢复默认",
            );
        if self.reset.get() {
            let state = self.clone();
            let cancel = self.reset.clone();
            let dismiss = Handler::click("dismiss", move || {
                cancel.set(false);
            });
            let actions = row![
                button(dismiss.clone(), "取消")
                    .background(t.raised)
                    .ink(t.text)
                    .flex(1.),
                button(Handler::click("reset", move || state.reset()), "恢复默认").flex(1.)
            ]
            .gap(11.);
            let dialog = card()
                .gap(17.)
                .padding(23.)
                .child(text("恢复默认外观？").text_size(21.).bold())
                .child(
                    text("标题、配色、太阳位置和动效都会恢复到初始设置。")
                        .wrap()
                        .secondary(),
                )
                .child(actions);
            reset = reset.popup(Popup::dialog(dismiss, dialog));
        }
        let random = self.clone();
        let shuffle = cx
            .button("换一组配色", move || {
                let next = (random.idx.get() * 5761 + 16763) % COUNT;
                random.apply(next, random.dark.get());
                random.offset.set((next as f32 - 2.).max(0.) * ROW);
            })
            .flex(1.);
        let compact = cx.below(720.);
        let panel = card()
            .padding(if compact {
                [14., 18., 14., 18.]
            } else {
                [23., 23., 19., 23.]
            })
            .border(t.line, 1.)
            .gap(if compact { 12. } else { 19. })
            .child(row![
                text("调整画面").text_size(21.5).bold(),
                spacer(),
                reset
            ])
            .child(tabs)
            .child(self.inspector(cx))
            .child(row![shuffle]);
        if compact {
            let height = cx.constraints().height.unwrap_or(690.);
            col![hero, panel.height((height * 0.56).clamp(286., 496.))]
                .align(Cross::Stretch)
                .padding([0., 12., 12., 12.])
                .gap(12.)
        } else {
            row![hero, panel.width(354.)]
                .align(Cross::Stretch)
                .padding([2., 17., 17., 17.])
                .gap(16.)
        }
    }
}
pub fn start() -> Result<(), Box<dyn std::error::Error>> {
    let state = State::new();
    let mut args = std::env::args().skip(1);
    let mut app = window("Islet Gallery")
        .size(904., 636.)
        .resizable(408., 580.)
        .radius(23.)
        .bind_theme(&state.theme);
    if let Some(dir) = args.find(|v| v == "--export").and_then(|_| args.next()) {
        if !LAGOON.has_bytecode() {
            win::validate_shader(LAGOON.source)?;
        }
        let folder = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&folder)?;
        for (index, tab, file) in [
            (0, 0, "Gallery"),
            (1, 1, "MotionControls"),
            (2, 2, "Palette"),
            (3, 0, "Confirm"),
            (1, 0, "Narrow"),
        ] {
            state.apply(index, index % 2 == 1);
            state.page.set(tab);
            state.reset.set(file == "Confirm");
            if tab == 2 {
                state.offset.set(56750. * ROW);
            }
            let scene = state.clone();
            let (w, h) = if file == "Narrow" {
                (430., 786.)
            } else {
                (904., 636.)
            };
            window("Islet Gallery")
                .size(w, h)
                .resizable(408., 580.)
                .radius(23.)
                .bind_theme(&state.theme)
                .snapshot(folder.join(format!("{file}.png")), 1.35, move |cx| {
                    scene.view(cx)
                })?;
        }
        return Ok(());
    }
    if let Some(file) = std::env::args().skip_while(|v| v != "--trace").nth(1) {
        use std::io::Write;
        let mut out = std::io::BufWriter::new(std::fs::File::create(file)?);
        writeln!(out,"t,build,submit,regions,pixels,layers,targets,shaders,failures,layouts,layout_hits,uploads,shader_hits,texture_bytes,allocations,surfaces,gpu")?;
        let mut origin = None;
        app = app.on_frame(move |f| {
            let elapsed = f
                .started
                .duration_since(*origin.get_or_insert(f.started))
                .as_secs_f64()
                * 1000.;
            let r = f.resources;
            let _ = writeln!(
                out,
                "{elapsed:.3},{:.3},{:.3},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                f.build.as_secs_f64() * 1000.,
                f.submit.as_secs_f64() * 1000.,
                f.regions,
                f.repainted_pixels,
                f.layers,
                f.targets,
                f.shader_draws,
                f.shader_failures,
                r.text_layouts,
                r.layout_hits,
                r.image_uploads,
                r.shader_hits,
                r.shader_bytes,
                r.shader_allocations,
                r.surfaces,
                f.gpu
            );
        });
    }
    app.run(move |cx| state.view(cx))?;
    Ok(())
}
