use islet_ui::{win::*, *};
use std::{path::PathBuf, time::Instant};
mod flow;
mod specimen;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Flow,
    Reel,
    Specimen,
}
mod export;
mod reel;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Move,
    Close,
    Flow,
    Reel,
    Contour,
    Specimen,
    Recenter,
    Island,
    Peak,
    Play,
    Reset,
    Scrub,
}
type Art = Scene<Action>;
const W: f32 = 1280.;
const H: f32 = 720.;
const LENGTH: f32 = 9.;
type AnyResult<T> = Result<T, Box<dyn std::error::Error>>;
struct Studio {
    page: Signal<Page>,
    specimen: specimen::Specimen,
    pin: [Signal<bool>; 2],
    text: flow::Article,
    clock: Playhead,
    frame: Instant,
    fit: f32,
    drag_time: f32,
    resume: bool,
    quality: f32,
    profile: Option<PathBuf>,
    frames: Vec<FrameInfo>,
    gpu: bool,
}
impl Studio {
    fn new() -> Self {
        Self {
            page: Signal::new(Page::Flow),
            specimen: specimen::Specimen::new(),
            pin: Default::default(),
            text: flow::Article::new(),
            clock: Playhead::new(LENGTH),
            frame: Instant::now(),
            fit: 1.,
            drag_time: 0.,
            resume: false,
            quality: 1.,
            profile: None,
            frames: vec![],
            gpu: false,
        }
    }
    fn select(&mut self, page: Page) {
        self.page.set(page);
        self.clock.pause(self.frame);
        self.clock.seek(self.frame, 0.);
        if page == Page::Reel {
            self.clock.play(self.frame)
        }
    }
    fn draw(&self, s: &mut Art, time: f32, demo: Option<f32>) {
        let current = self.page.get();
        let on = current == Page::Reel;
        let specimen = current == Page::Specimen;
        let b = rect(0., 0., W, H);
        let fg = rgb(if on {
            0xffffff
        } else if specimen {
            0x152643
        } else {
            0x16160d
        });
        let base = if specimen {
            specimen::PAPER
        } else {
            rgb(if on { 0x070811 } else { 0xffe622 })
        };
        s.fill(b, 0., base);
        if on {
            reel::paint(s, time, self.quality);
        } else if specimen {
            self.specimen.paint(s, demo)
        } else {
            self.text.paint(s, [self.pin[0].get(), self.pin[1].get()]);
        }
        s.interact(
            Action::Move,
            rect(0., 0., W, 79.),
            0.,
            Role::Drag,
            "移动窗口",
        );
        s.line(pt(42., 78.), pt(W - 42., 78.), 1., fg.alpha(0.28));
        s.text(
            rect(46., 16., 260., 45.),
            "Islet",
            font(29.).family("Segoe UI").bold().letter_spacing(-1.2),
            fg,
        );
        s.text(
            rect(124., 21., 230., 40.),
            "STUDIO    /    03",
            font(12.).family("Segoe UI").bold().letter_spacing(1.8),
            fg,
        );
        for (i, (id, label)) in [
            (Action::Flow, "01    排版"),
            (Action::Reel, "02    动画"),
            (Action::Contour, "03    轮廓"),
        ]
        .into_iter()
        .enumerate()
        {
            let r = rect(828. + i as f32 * 111., 21., 102., 36.);
            let hot = s.interact(id, r, 20., Role::Button, label);
            let selected = current == [Page::Flow, Page::Reel, Page::Specimen][i];
            if selected || hot.hovered {
                s.fill(r, 20., if selected { fg } else { fg.alpha(0.12) })
            }
            s.text(
                r,
                label,
                font(14.).medium().center(),
                if selected { base } else { fg },
            );
        }
        let close = rect(W - 81., 21., 36., 36.);
        let hot = s.interact(Action::Close, close, 18., Role::Button, "关闭");
        if hot.hovered {
            s.fill(close, 18., fg.alpha(0.15))
        }
        for i in [-1., 1.] {
            s.line(
                pt(close.cx() - 6., close.cy() - 6. * i),
                pt(close.cx() + 6., close.cy() + 6. * i),
                1.9,
                fg,
            )
        }
        if on {
            if demo.is_none() {
                self.transport(s, time)
            }
        } else if let Some(time) = demo.filter(|_| !specimen) {
            flow::cursor(s, time)
        }
    }
    fn transport(&self, s: &mut Art, time: f32) {
        let fg = rgb(0xffffff);
        let label = if self.clock.playing(self.frame) {
            "暂停"
        } else if time >= LENGTH {
            "重播"
        } else {
            "播放"
        };
        s.button(
            Action::Play,
            rect(44., 648., 85., 36.),
            label,
            ButtonStyle::pill(fg, rgb(0x12131c)),
        );
        s.button(
            Action::Reset,
            rect(140., 648., 78., 36.),
            "重置",
            ButtonStyle::pill(rgb(0x232431), fg),
        );
        let track = rect(244., 647., 883., 38.);
        s.interact(Action::Scrub, track, 0., Role::Drag, "时间轴");
        let bar = track.center(track.w, 3.);
        let amount = bar.w * time / LENGTH;
        s.fill(bar, 2., fg.alpha(0.22));
        s.fill(rect(bar.x, bar.y, amount, 3.), 2., fg);
        s.dot(bar.x + amount, bar.cy(), 6., fg);
        s.text(
            rect(1137., 645., 100., 42.),
            format!("{time:04.1} / {LENGTH:.1}"),
            font(14.).family("Consolas").end(),
            fg,
        );
    }
}
impl Application for Studio {
    type Action = Action;
    type Message = ();
    fn preload_materials(&self) -> &'static [Shader] {
        &[reel::SILK]
    }
    fn started(&mut self, _: Proxy<()>, gpu: bool) {
        self.gpu = gpu;
        self.frame = Instant::now();
        if self.page.get() == Page::Reel {
            self.select(Page::Reel)
        }
        if self.profile.is_some() && self.page.get() == Page::Specimen {
            self.clock = Playhead::new(7.5);
            self.clock.play(self.frame)
        }
    }
    fn presented(&mut self, stats: FrameInfo) {
        if self.profile.is_some() {
            self.frames.push(stats)
        }
    }
    fn closing(&mut self) {
        let Some(path) = &self.profile else { return };
        // 记录管线累计计数，比较首帧与首次材质帧即可判断预加载是否命中。
        let mut log = String::from(concat!(
            "time_ms,build_us,submit_us,layers,gpu,shaders,failures,geometries,geometry_hits,",
            "text_layouts,text_hits,regions,pixels,acquire_us,draw_us,release_us,commit_us,",
            "runtime_compilations,baked_shaders,program_address_hits,program_content_hits\n"
        ));
        if let Some(first) = self.frames.first() {
            for v in &self.frames {
                log.push_str(&format!(
                    "{:.3},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
                    v.started.duration_since(first.started).as_secs_f64() * 1000.,
                    v.build.as_micros(),
                    v.submit.as_micros(),
                    v.layers,
                    v.gpu,
                    v.shader_draws,
                    v.shader_failures,
                    v.resources.geometries,
                    v.resources.geometry_hits,
                    v.resources.text_layouts,
                    v.resources.layout_hits,
                    v.regions,
                    v.repainted_pixels,
                    v.stages.acquire.as_micros(),
                    v.stages.draw.as_micros(),
                    v.stages.release.as_micros(),
                    v.stages.commit.as_micros(),
                    v.resources.runtime_compilations,
                    v.resources.baked_shaders,
                    v.resources.program_address_hits,
                    v.resources.program_content_hits
                ));
            }
        }
        let _ = std::fs::write(path, log);
    }
    fn event(&mut self, event: Event<Action, ()>, cmd: &mut Commands<Action>) {
        self.frame = Instant::now();
        cmd.tracked();
        match event {
            Event::Key(_, Key::Escape) | Event::Click(_, Action::Close) | Event::Close(_) => {
                cmd.quit()
            }
            Event::Click(_, Action::Contour) => self.select(Page::Specimen),
            Event::Click(_, Action::Recenter) => self.specimen.reset(),
            Event::Drag {
                action: Action::Specimen,
                delta,
                ..
            } => self
                .specimen
                .nudge(pt(delta.x / self.fit, delta.y / self.fit)),
            Event::Key(_, k) if self.page.get() == Page::Specimen => match k {
                Key::Left => self.specimen.nudge(pt(-12., 0.)),
                Key::Right => self.specimen.nudge(pt(12., 0.)),
                Key::Up => self.specimen.nudge(pt(0., -12.)),
                Key::Down => self.specimen.nudge(pt(0., 12.)),
                Key::Home => self.specimen.reset(),
                _ => {}
            },
            Event::Click(_, Action::Flow) | Event::Key(_, Key::Left) => self.select(Page::Flow),
            Event::Click(_, Action::Reel) | Event::Key(_, Key::Right) => {
                self.select(Page::Reel);
                cmd.invalidate(0)
            }
            Event::Click(_, Action::Island) => self.pin[0].toggle(),
            Event::Click(_, Action::Peak) => self.pin[1].toggle(),
            Event::Click(_, Action::Play) | Event::Key(_, Key::Space)
                if self.page.get() == Page::Reel =>
            {
                if self.clock.playing(self.frame) {
                    self.clock.pause(self.frame)
                } else {
                    self.clock.play(self.frame)
                }
                cmd.invalidate(0)
            }
            Event::Click(_, Action::Reset) => {
                self.select(Page::Reel);
                cmd.invalidate(0)
            }
            Event::Drag {
                action: Action::Move,
                delta,
                ..
            } => cmd.move_by(0, delta),
            Event::Click(_, Action::Scrub) => {
                if let Some(point) = cmd.pointer() {
                    self.clock
                        .seek(self.frame, (point.x / self.fit - 244.) / 883. * LENGTH);
                    cmd.invalidate(0)
                }
            }
            Event::Drag {
                action: Action::Scrub,
                point,
                finished,
                ..
            } => {
                if self.drag_time == 0. {
                    self.resume = self.clock.playing(self.frame);
                    self.clock.pause(self.frame)
                }
                self.drag_time = 1.;
                self.clock
                    .seek(self.frame, (point.x / self.fit - 244.) / 883. * LENGTH);
                if finished {
                    self.drag_time = 0.;
                    if self.resume {
                        self.clock.play(self.frame)
                    }
                }
                cmd.invalidate(0)
            }
            Event::Tick(_) if self.profile.is_some() && !self.clock.playing(self.frame) => {
                cmd.quit()
            }
            Event::Tick(_) => cmd.invalidate(0),
            _ => {}
        }
    }
    fn next_wakeup(&self) -> Option<Instant> {
        if self.profile.is_some() && !self.clock.playing(self.frame) {
            return Some(self.frame);
        }
        self.clock
            .next_frame(self.frame, if self.gpu { 60 } else { 30 })
    }
    fn view(&mut self, _: usize, d: Display, input: Input<Action>) -> Option<View<Action>> {
        let scale = ((d.work.w - 38.) / W)
            .min((d.work.h - 42.) / H)
            .clamp(0.28, 1.);
        self.fit = scale;
        // Keep text and edges at native display resolution. The ray-marched
        // material has a separate pixel budget on Retina and WARP devices.
        self.quality = ((if self.gpu { 1.125 } else { 0.40 }) / (scale * d.scale)).min(1.);
        let mut s = Scene::new(W * scale, H * scale, input);
        let b = s.bounds;
        let time = self.clock.time(self.frame);
        let demo = (self.profile.is_some() && self.page.get() == Page::Specimen).then_some(time);
        s.transform(Transform::scale(scale, scale), |s| self.draw(s, time, demo));
        Some(View::new(s, Anchor::Center).rounded(b, 18.))
    }
}
pub fn start() -> AnyResult<()> {
    let mut state = Studio::new();
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.iter().any(|v| v == "--contour") {
        state.select(Page::Specimen)
    }
    if args.iter().any(|v| v == "--reel") {
        state.select(Page::Reel)
    }
    if let Some(path) = args
        .iter()
        .position(|i| i == "--profile")
        .and_then(|i| args.get(i + 1))
    {
        state.profile = Some(PathBuf::from(path));
        if state.page.get() != Page::Specimen {
            state.select(Page::Reel)
        }
    }
    if let Some(name) = args
        .iter()
        .position(|i| i == "--export")
        .and_then(|i| args.get(i + 1))
    {
        return export::render(
            &mut state,
            PathBuf::from(name),
            args.iter().any(|v| v == "--movie"),
        );
    }
    let mut options = Options::new("IsletStudio", vec![WindowSpec::normal("Islet Studio")]);
    options.hardware = !args.iter().any(|v| v == "--software");
    run(&mut state, options)?;
    Ok(())
}
