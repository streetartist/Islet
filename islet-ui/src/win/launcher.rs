//! Window builder shared by the launcher and multi-window workspaces.
use super::{run, windows::Workspace, Anchor, Commands, Display, Event, Options, View, WindowSpec};
use crate::{
    column, component, row, text, Handler, Input, Interaction, Retained, Role, Scene, Scope,
    Signal, Theme, Widget,
};
use std::rc::Rc;

pub struct Window {
    topmost: bool,
    anchor: Anchor,
    escape: bool,
    close_guard: Option<Box<dyn FnMut() -> bool>>,
    resize: Option<crate::Point>,
    on_closed: Option<Box<dyn FnOnce()>>,
    inspector: Option<Box<dyn FnMut(super::FrameInfo)>>,
    title: String,
    width: f32,
    height: f32,
    theme: Signal<Theme>,
    chrome: bool,
    hardware: bool,
    radius: Option<f32>,
}
pub fn window(title: impl Into<String>) -> Window {
    Window {
        topmost: false,
        anchor: Anchor::Center,
        escape: true,
        close_guard: None,
        resize: None,
        on_closed: None,
        inspector: None,
        title: title.into(),
        width: 560.,
        height: 420.,
        theme: Signal::default(),
        chrome: true,
        hardware: true,
        radius: None,
    }
}
impl Window {
    /// Observe actual native frame submissions without installing an extra timer.
    pub fn on_frame(mut self, callback: impl FnMut(super::FrameInfo) + 'static) -> Self {
        self.inspector = Some(Box::new(callback));
        self
    }
    /// Return false to defer the close, for example until the user has
    /// confirmed a save dialog. Explicit application exit still calls on_closed.
    pub fn on_close_requested(mut self, check: impl FnMut() -> bool + 'static) -> Self {
        self.close_guard = Some(Box::new(check));
        self
    }
    /// Menus, dialogs and text editing consume Escape first.
    pub fn close_on_escape(mut self, enabled: bool) -> Self {
        self.escape = enabled;
        self
    }
    pub fn always_on_top(mut self, enabled: bool) -> Self {
        self.topmost = enabled;
        self
    }
    pub fn anchor(mut self, anchor: Anchor) -> Self {
        self.anchor = anchor;
        self
    }
    pub(super) fn native_spec(&self) -> WindowSpec {
        WindowSpec {
            topmost: self.topmost,
            ..WindowSpec::normal("Islet")
        }
    }
    pub fn on_closed(mut self, callback: impl FnOnce() + 'static) -> Self {
        self.on_closed = Some(Box::new(callback));
        self
    }
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.width = width;
        self.height = height;
        self
    }
    /// Opt into native pointer resizing from all edges. Fixed-size
    /// windows, HUDs and popovers keep their existing behaviour.
    pub fn resizable(mut self, min_width: f32, min_height: f32) -> Self {
        self.resize = Some(crate::pt(min_width.max(120.), min_height.max(80.)));
        self
    }
    pub fn theme(mut self, t: impl Into<Theme>) -> Self {
        self.theme = Signal::new(t.into());
        self
    }
    pub fn bind_theme(mut self, t: &Signal<Theme>) -> Self {
        self.theme = t.clone();
        self
    }
    pub fn radius(mut self, v: f32) -> Self {
        self.radius = Some(v.max(0.));
        self
    }
    pub fn title_bar(mut self, on: bool) -> Self {
        self.chrome = on;
        self
    }
    pub fn hardware(mut self, on: bool) -> Self {
        self.hardware = on;
        self
    }
    pub(super) fn pane(self, view: impl Fn(&mut Scope<'_>) -> Widget + 'static) -> Pane {
        Pane {
            spec: self,
            maximized: false,
            last_click: None,
            viewport: crate::Rect::default(),
            available: crate::Point::default(),
            jobs: None,
            tree: Retained::new(),
            body: Rc::new(view),
        }
    }
    /// Render the same chrome, components, font metrics, materials and bounds
    /// as a native window. Intended for visual tests and design previews.
    pub fn snapshot(
        self,
        file: impl AsRef<std::path::Path>,
        scale: f32,
        view: impl Fn(&mut Scope<'_>) -> Widget + 'static,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let d = Display {
            work: crate::rect(0., 0., self.width, self.height),
            origin: (0, 0),
            scale,
            reduced_motion: true,
        };
        let mut renderer = super::Renderer::new(self.hardware)?;
        let mut app = self.pane(view);
        let mut scene = app.view(d, Input::default()).unwrap().scene;
        scene.finish();
        renderer.save_png(&scene, scale, file)?;
        if renderer.shader_stats().1 > 0 {
            return Err("shader compilation or rendering failed".into());
        }
        Ok(())
    }
    pub fn run(
        self,
        view: impl Fn(&mut Scope<'_>) -> Widget + 'static,
    ) -> windows::core::Result<()> {
        let mut options = Options::new("IsletWindow", vec![self.native_spec()]);
        options.hardware = self.hardware;
        let mut host = Workspace::new(self.pane(view));
        run(&mut host, options)
    }
}
pub(super) fn native(key: u8) -> Handler {
    thread_local! {static NATIVE:[Handler;16]=std::array::from_fn(|i|Handler::new(("islet-host",i as u8),|_|{}));}
    NATIVE.with(|ids| ids[key as usize].clone())
}
fn handle(edge: crate::ResizeEdge) -> Handler {
    native(8 + edge as u8)
}
pub(super) struct Pane {
    spec: Window,
    pub(super) maximized: bool,
    last_click: Option<(std::time::Instant, crate::Point)>,
    viewport: crate::Rect,
    available: crate::Point,
    pub(super) jobs: Option<crate::TaskHub>,
    tree: Retained<Handler>,
    body: Rc<dyn Fn(&mut Scope<'_>) -> Widget>,
}
impl Pane {
    pub(super) fn title(&self) -> &str {
        &self.spec.title
    }
    pub(super) fn rename(&mut self, title: String) {
        self.spec.title = title;
        self.tree.invalidate();
    }
    pub(super) fn can_close(&mut self) -> bool {
        self.spec.close_guard.as_mut().is_none_or(|check| check())
    }
    pub(super) fn escape(&self) -> bool {
        self.spec.escape
    }
    pub(super) fn native_spec(&self) -> WindowSpec {
        self.spec.native_spec()
    }
    pub(super) fn maximize(&mut self, on: bool) {
        if self.spec.resize.is_some() && self.maximized != on {
            self.maximized = on;
            self.tree.invalidate();
        }
    }
    fn title_click(&mut self, id: usize, cmd: &mut Commands<Handler>) {
        let Some(point) = cmd.pointer() else { return };
        let now = std::time::Instant::now();
        let within = std::time::Duration::from_millis(unsafe {
            windows_sys::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime()
        } as u64);
        if self.last_click.take().is_some_and(|(then, p)| {
            now.duration_since(then) <= within
                && (point.x - p.x).abs() < 5.
                && (point.y - p.y).abs() < 5.
        }) {
            self.maximize(!self.maximized);
            cmd.invalidate(id)
        } else {
            self.last_click = Some((now, point))
        }
    }
    pub(super) fn closed(&mut self) {
        self.tree.clear();
        if let Some(done) = self.spec.on_closed.take() {
            done()
        }
    }
    pub(super) fn presented(&mut self, info: super::FrameInfo) {
        if let Some(f) = &mut self.spec.inspector {
            f(info)
        }
    }
    pub(super) fn dispatch(
        &mut self,
        id: usize,
        event: Event<Handler, ()>,
        cmd: &mut Commands<Handler>,
    ) {
        match event {
            Event::Click(_, h) if h == native(2) => cmd.minimize(id),
            Event::Click(_, h) if h == native(3) => {
                self.maximize(!self.maximized);
                cmd.invalidate(id)
            }
            Event::Click(_, h) if h == native(0) && self.spec.resize.is_some() => {
                self.title_click(id, cmd)
            }
            Event::Drag { action, delta, .. } if action == native(0) => {
                self.last_click = None;
                if !self.maximized {
                    cmd.move_by(id, delta)
                }
            }
            Event::Drag {
                action,
                delta,
                point,
                resize,
                finished,
                ..
            } => {
                if let Some((min, edge)) = self.spec.resize.and_then(|m| {
                    crate::ResizeEdge::ALL
                        .into_iter()
                        .find(|&e| handle(e) == action)
                        .map(|e| (m, e))
                }) {
                    let next = if let Some(gesture) = resize.filter(|g| g.edge == edge) {
                        gesture.apply(self.viewport, min, self.available)
                    } else {
                        edge.apply(self.viewport, delta, min, self.available)
                    };
                    if next != self.viewport {
                        if next.x != 0. || next.y != 0. {
                            cmd.move_by(id, crate::pt(next.x, next.y));
                        }
                        self.spec.width = next.w;
                        self.spec.height = next.h;
                        self.viewport = crate::rect(0., 0., next.w, next.h);
                        cmd.invalidate(id)
                    }
                } else {
                    action.dispatch(Interaction::Drag {
                        delta,
                        point,
                        finished,
                    })
                }
            }
            Event::Click(_, h) => h.dispatch(Interaction::Click),
            Event::Adjust(_, h, v) => h.dispatch(Interaction::Adjust(v)),
            Event::Context(_, Some(h)) => h.dispatch(Interaction::Context),
            Event::Scroll(_, h, x) => h.dispatch(Interaction::Scroll(x)),
            Event::Change(_, h, s) => h.dispatch(Interaction::Edit(s)),
            Event::Submit(_, h, s) => h.dispatch(Interaction::Submit(s)),
            _ => {}
        }
    }
    pub(super) fn view(&mut self, d: Display, input: Input<Handler>) -> Option<View<Handler>> {
        let min = self.spec.resize.unwrap_or(crate::pt(120., 80.));
        let (w, h) = if self.maximized {
            (d.work.w, d.work.h)
        } else {
            (
                self.spec.width.max(min.x).min(d.work.w),
                self.spec.height.max(min.y).min(d.work.h),
            )
        };
        self.viewport = crate::rect(0., 0., w, h);
        self.available = crate::pt(d.work.w, d.work.h);
        let mut scene = Scene::new(w, h, input);
        let area = scene.bounds;
        let radius = if self.maximized {
            0.
        } else {
            self.spec
                .radius
                .unwrap_or_else(|| self.spec.theme.with(|t| t.radius_for("Window", 21.)))
        };
        let mut mount = || {
            self.tree.mount(&mut scene, area, || {
                let theme = self.spec.theme.get();
                let palette = theme.colors();
                let mut root = column()
                    .surface()
                    .radius(radius)
                    .theme(theme)
                    .border(palette.line, 1.);
                if self.spec.chrome {
                    let tool = |k, glyph: &str, label: &str| {
                        text(glyph)
                            .font(crate::font(17.).center())
                            .square(31.)
                            .hover(palette.raised)
                            .default_radius(12.)
                            .named("WindowButton")
                            .secondary()
                            .action(native(k), Role::Button, label)
                    };
                    let zoom = self.spec.resize.map(|_| {
                        if self.maximized {
                            tool(3, "❐", "还原")
                        } else {
                            tool(3, "□", "最大化")
                        }
                    });
                    root = root.child(
                        row![
                            text(&self.spec.title).medium().flex(1.),
                            tool(2, "−", "最小化")
                        ]
                        .maybe(zoom)
                        .child(tool(1, "×", "关闭"))
                        .padding([10., 12., 7., 20.])
                        .gap(4.)
                        .drag(native(0), "移动窗口"),
                    );
                }
                let body = self.body.clone();
                root.child(component(move |cx| body(cx).flex(1.)).flex(1.))
            })
        };
        if let Some(jobs) = &self.jobs {
            jobs.enter(mount)
        } else {
            mount()
        }
        if self.spec.resize.is_some() && !self.maximized {
            scene.resize_edges(handle, 6.);
        }
        let mut view = View::new(scene, self.spec.anchor).rounded(area, radius);
        view.maximized = self.maximized;
        Some(view)
    }
}
