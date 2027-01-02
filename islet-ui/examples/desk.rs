//! One document model, any number of native proof windows, and one
//! independently closable inspector. Run with --square for sharp corners.
#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)]
fn main() {
    if let Err(e) = desk::start() {
        islet_ui::win::alert("Islet Desk", &e.to_string());
    }
}
#[cfg(not(windows))]
fn main() {}
#[cfg(windows)]
mod desk {
    use islet_ui::{
        win::{window, Window, WindowMode},
        *,
    };
    use std::path::PathBuf;

    #[derive(Clone)]
    struct Document {
        theme: Signal<Theme>,
        title: Signal<String>,
        size: Signal<f32>,
        face: Signal<usize>,
        next: Signal<usize>,
        open: Signal<usize>,
    }
    fn design(square: bool) -> Theme {
        let ink = rgb(0x193326);
        let paper = rgb(0xfffdf7);
        let t = Theme::new(Palette {
            surface: rgb(0xf4f2ea),
            card: paper,
            raised: rgb(0xe3e9df),
            line: rgb(0xd6dbcd),
            text: ink,
            muted: rgb(0x567061),
            accent: rgb(0x1f5a40),
            on_accent: paper,
            focus: rgb(0x298157),
        });
        if square {
            t.corner_radius(0.)
        } else {
            t
        }
    }
    fn caption(msg: &str) -> Widget {
        text(msg)
            .font(font(11.6).family("Segoe UI").bold().letter_spacing(1.7))
            .secondary()
    }
    fn emblem() -> Widget {
        canvas(|s, b, _| {
            let k = s.palette().accent;
            let c = pt(b.cx(), b.cy());
            for i in 0..10 {
                let angle = i as f32 * std::f32::consts::PI / 10.;
                s.transform(Transform::rotate(angle).around(c), |s| {
                    s.fill(b.center(b.w * 0.18, b.h), b.w * 0.1, k)
                })
            }
            s.dot(c.x, c.y, b.w * 0.17, rgb(0xffca54))
        })
        .square(43.)
    }
    impl Document {
        fn new(square: bool) -> Self {
            Self {
                theme: Signal::new(design(square)),
                title: Signal::new("风从海上来".into()),
                size: Signal::new(54.),
                face: Signal::new(0),
                next: Signal::new(0),
                open: Signal::new(0),
            }
        }
        fn window(&self, name: impl Into<String>) -> Window {
            window(name).bind_theme(&self.theme)
        }
        fn paper(&self, cx: &mut Scope<'_>, index: usize, reserved: f32) -> Widget {
            let title = self.title.get();
            let heading = if title.trim().is_empty() {
                "无标题"
            } else {
                title.trim()
            };
            let size = self.size.get();
            let family = ["SimSun", "Microsoft YaHei UI", "KaiTi"][self.face.get()];
            let label = if index == 0 {
                "TYPE   /   01".to_owned()
            } else {
                format!("PROOF   /   {index:02}")
            };
            let mark = caption(&label);
            let fg = cx.theme().colors().text;
            // A proof must show the chosen type size at every width. Only
            // the number of complete lines depends on the available height.
            let face = font(size).family(family).letter_spacing(1.6);
            let room = cx.constraints().height.unwrap_or(520.) - reserved;
            let rows = if room >= 2. * Paragraph::prepare(heading, face).leading() {
                2
            } else {
                1
            };
            card()
                .min_height(0.)
                .padding(23.)
                .border(cx.theme().colors().line, 1.)
                .child(row![mark, spacer(), emblem()])
                .child(spacer())
                .child(
                    cx.selectable("headline", heading)
                        .font(face)
                        .lines(rows)
                        .min_height(0.)
                        .ink(fg),
                )
                .child(spacer())
                .child(row![
                    caption("ISLET     EDITIONS"),
                    spacer(),
                    text(format!("{size:.0} px")).caption().secondary()
                ])
        }
        fn switch(&self, cx: &mut Scope<'_>) -> Widget {
            let square = cx.theme().radius_for("Window", 21.) == 0.;
            let theme = self.theme.clone();
            cx.action(
                "corners",
                if square {
                    "切换圆角"
                } else {
                    "切换直角"
                },
                move || {
                    theme.set(design(!square));
                },
            )
            .background(cx.theme().colors().raised)
            .ink(cx.theme().colors().text)
        }
        fn inspector(&self, cx: &mut Scope<'_>) -> Widget {
            let sample = self.paper(cx, 0, 358.);
            let number = format!("{:.0} px", self.size.get());
            let toggle = self.switch(cx);
            col![
                sample.flex(1.),
                row![
                    text("标题大小").medium(),
                    spacer(),
                    text(number).secondary()
                ],
                cx.slider("标题大小", &self.size, 28.0..=76.0, 1.0),
                cx.segments(["宋体", "黑体", "楷体"], &self.face),
                toggle,
            ]
            .gap(13.)
            .padding([2., 20., 20., 20.])
        }
        fn proof(&self, cx: &mut Scope<'_>, index: usize) -> Widget {
            let preview = self.paper(cx, index, 228.);
            let controls = self.switch(cx);
            let edit = self.edit(cx);
            col![
                preview.flex(1.),
                row![
                    text(format!("校样 {index:02}")).medium(),
                    spacer(),
                    controls,
                    edit
                ]
                .gap(10.)
            ]
            .gap(14.)
            .padding([2., 18., 18., 18.])
        }
        fn edit(&self, cx: &Scope<'_>) -> Widget {
            let windows = cx.window();
            let model = self.clone();
            cx.action("inspector", "字形设置", move || {
                let copy = model.clone();
                windows.open_once(
                    "type",
                    model
                        .window("Islet · 字形设置")
                        .size(418., 525.)
                        .resizable(360., 450.),
                    move |cx| copy.inspector(cx),
                )
            })
        }
        fn main(&self, cx: &mut Scope<'_>) -> Widget {
            let windows = cx.window();
            let model = self.clone();
            let new = cx.action("proof", "新建校样", move || {
                let n = model.next.update(|n| {
                    *n += 1;
                    *n
                });
                let count = model.open.clone();
                count.update(|n| *n += 1);
                let proof = model.clone();
                let spec = model
                    .window(format!("Islet · 校样 {n:02}"))
                    .size(624., 398.)
                    .resizable(410., 300.)
                    .on_closed(move || count.update(|n| *n = n.saturating_sub(1)));
                windows.open(spec, move |cx| proof.proof(cx, n))
            });
            let preview = self.paper(cx, 0, if cx.below(615.) { 319. } else { 291. });
            let edit = self.edit(cx);
            let toggle = self.switch(cx);
            let field = cx.input("输入标题", &self.title);
            let label = if self.open.get() == 0 {
                "校样会跟随当前标题更新".to_owned()
            } else {
                format!("{} 个校样窗口", self.open.get())
            };
            let footer = if cx.below(615.) {
                col![
                    text(label).caption().secondary(),
                    row![toggle, spacer(), edit, new].gap(9.)
                ]
                .gap(10.)
            } else {
                row![text(label).secondary(), spacer(), toggle, edit, new].gap(10.)
            };
            col![preview.flex(1.), field, footer]
                .gap(16.)
                .padding([2., 22., 22., 22.])
        }
    }
    pub fn start() -> Result<(), Box<dyn std::error::Error>> {
        let args = std::env::args_os().skip(1).collect::<Vec<_>>();
        if let Some(path) = args
            .iter()
            .position(|s| s == "--export")
            .and_then(|i| args.get(i + 1))
        {
            let folder = PathBuf::from(path);
            std::fs::create_dir_all(&folder)?;
            for square in [false, true] {
                let data = Document::new(square);
                let label = if square { "Square" } else { "Round" };
                let settings = data.clone();
                data.window("Islet · 字形设置")
                    .size(418., 525.)
                    .resizable(360., 450.)
                    .snapshot(
                        folder.join(format!("Desk-{label}-Settings.png")),
                        1.35,
                        move |cx| settings.inspector(cx),
                    )?;
                data.window("Islet Desk")
                    .size(768., 500.)
                    .resizable(414., 435.)
                    .snapshot(folder.join(format!("Desk-{label}.png")), 1.35, move |cx| {
                        data.main(cx)
                    })?;
            }
            let data = Document::new(false);
            data.size.set(76.);
            let settings = data.clone();
            data.window("Islet · 字形设置")
                .size(360., 450.)
                .resizable(360., 450.)
                .snapshot(folder.join("Desk-Minimum.png"), 1.5, move |cx| {
                    settings.inspector(cx)
                })?;
            data.window("Islet · 校样 01")
                .size(410., 300.)
                .resizable(410., 300.)
                .snapshot(folder.join("Desk-Proof.png"), 1.5, move |cx| {
                    data.proof(cx, 1)
                })?;
            return Ok(());
        }
        let data = Document::new(args.iter().any(|s| s == "--square"));
        // 旧的指针对齐探针直接注入客户区拖动，仅在自管模式下有意义。
        let mode = if args.iter().any(|s| s == "--custom") {
            WindowMode::Custom
        } else {
            WindowMode::Native
        };
        data.window("Islet Desk")
            .mode(mode)
            .size(768., 500.)
            .resizable(414., 435.)
            .run(move |cx| data.main(cx))?;
        Ok(())
    }
}
