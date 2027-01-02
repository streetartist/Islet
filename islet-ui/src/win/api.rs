use super::platform::WAKE;
use crate::{Input, Point, Rect, Scene};
use std::{sync::mpsc, time::Instant};
use windows_sys::Win32::UI::WindowsAndMessaging::PostThreadMessageW;
pub type WindowId = usize;

/// 每个窗口独立选择几何管理策略，标题栏外观和置顶策略与此选择无关。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowMode {
    /// 首次按场景定位，此后由 Windows 管理移动、贴靠、最大化和还原。
    #[default]
    Native,
    /// 逐帧按场景和锚点确定位置、尺寸，适合灵动岛和悬浮面板。
    Custom,
}

/// 系统已应用的客户区几何信息。尺寸使用逻辑像素，原点始终为零。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NativeBounds {
    pub client: Rect,
    pub maximized: bool,
}

/// 自绘标题栏的逻辑坐标，供窗口过程同步判断鼠标所在的系统区域。
#[derive(Clone, Copy, Debug, Default)]
pub struct Caption {
    /// 可拖动区域，可覆盖下方的按钮矩形，按钮优先。
    pub drag: Option<Rect>,
    /// 最大化或还原按钮，Windows 11 用它触发贴靠布局。
    pub maximize: Option<Rect>,
    /// 仍交由应用处理的最小化、关闭按钮。
    pub minimize: Option<Rect>,
    pub close: Option<Rect>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Anchor {
    Top,
    Left(f32),
    Right(f32),
    Center,
    Pointer,
    Physical(i32, i32),
}
#[derive(Clone, Copy, Debug)]
pub struct Display {
    /// 原生窗口首次显示后，应用应按此客户区构建场景。自管窗口始终为 None。
    pub native: Option<NativeBounds>,
    /// Available logical space of the work area, relative to its origin.
    pub work: Rect,
    pub origin: (i32, i32),
    pub scale: f32,
    pub reduced_motion: bool,
}
impl Display {
    pub fn place(&self, anchor: Anchor, area: Rect, cursor: (i32, i32)) -> (i32, i32) {
        if let Anchor::Physical(x, y) = anchor {
            return (x, y);
        }
        let dx = ((self.work.w - area.w) * self.scale).round().max(0.) as i32;
        let dy = ((self.work.h - area.h) * self.scale).round().max(0.) as i32;
        let (left, top) = self.origin;
        let (x, y) = match anchor {
            Anchor::Top => (dx / 2, 0),
            Anchor::Left(offset) => (0, (offset.clamp(0., 1.) * dy as f32).round() as i32),
            Anchor::Right(offset) => (dx, (offset.clamp(0., 1.) * dy as f32).round() as i32),
            Anchor::Center => (dx / 2, dy / 2),
            Anchor::Pointer => (
                (cursor.0 - left - 6).clamp(0, dx),
                (cursor.1 - top - 6).clamp(0, dy),
            ),
            Anchor::Physical(..) => unreachable!(),
        };
        (left + x, top + y)
    }
}
pub struct View<A> {
    /// 仅原生模式使用；不指定时整个内容区域都由应用处理。
    pub caption: Caption,
    pub scene: Scene<A>,
    pub anchor: Anchor,
    pub no_activate: bool,
    /// Logical bounds and corner radius for a shaped popup.
    pub mask: Option<(Rect, f32)>,
    pub(super) maximized: bool,
    pub(super) top_stage: Option<(f32, f32)>,
}
impl<A> View<A> {
    pub fn new(scene: Scene<A>, anchor: Anchor) -> Self {
        Self {
            caption: Caption::default(),
            scene,
            anchor,
            no_activate: false,
            mask: None,
            top_stage: None,
            maximized: false,
        }
    }
    /// Keep the center of an animated top popup stationary on the desktop.
    /// Supply its widest layout and the height it is animating towards.
    /// The host translates the visual, hit mask, IME and accessibility tree
    /// together. Other anchors and atomic layered windows need no staging.
    pub fn stable_top(mut self, max_width: f32, target_height: f32) -> Self {
        if self.anchor == Anchor::Top && max_width.is_finite() && target_height.is_finite() {
            self.top_stage = Some((max_width.max(self.scene.bounds.w), target_height.max(1.)));
        }
        self
    }
    pub fn passive(mut self) -> Self {
        self.no_activate = true;
        self
    }
    pub fn rounded(mut self, outer: Rect, radius: f32) -> Self {
        self.mask = Some((outer, radius));
        self
    }
}
#[derive(Clone, Copy)]
pub struct WindowSpec {
    /// 决定窗口矩形由系统还是场景维护。
    pub mode: WindowMode,
    /// 原生模式下，指定最小逻辑尺寸即允许系统缩放和最大化。
    pub min_size: Option<Point>,
    pub title: &'static str,
    pub taskbar: bool,
    pub topmost: bool,
    pub through: bool,
}
impl WindowSpec {
    pub const fn popup(title: &'static str) -> Self {
        Self {
            mode: WindowMode::Custom,
            min_size: None,
            title,
            taskbar: false,
            topmost: true,
            through: false,
        }
    }
    pub const fn normal(title: &'static str) -> Self {
        Self {
            mode: WindowMode::Native,
            min_size: None,
            title,
            taskbar: true,
            topmost: false,
            through: false,
        }
    }
}
pub struct Options {
    /// Allow foreground activation requests. Disable for passive previews.
    pub foreground: bool,
    pub class: &'static str,
    pub windows: Vec<WindowSpec>,
    pub tray: Option<&'static str>,
    pub hotkey: Option<(u32, u32)>,
    pub hardware: bool,
}
impl Options {
    pub fn new(class: &'static str, windows: Vec<WindowSpec>) -> Self {
        Self {
            foreground: true,
            class,
            windows,
            tray: None,
            hotkey: None,
            hardware: true,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Escape,
    Enter,
    Space,
    Up,
    Down,
    Left,
    Right,
    Delete,
    Home,
    End,
    Other(u16),
}
#[derive(Debug)]
pub enum Event<A, M> {
    Adjust(WindowId, A, f32),
    Click(WindowId, A),
    Context(WindowId, Option<A>),
    Drag {
        window: WindowId,
        action: A,
        delta: Point,
        point: Point,
        over: Option<A>,
        /// Present only for a pointer drag on a resize handle.
        resize: Option<crate::ResizeDrag>,
        finished: bool,
    },
    Scroll(WindowId, A, f32),
    Change(WindowId, A, String),
    Submit(WindowId, A, String),
    Key(WindowId, Key),
    Close(WindowId),
    Blur(WindowId),
    Activated(WindowId),
    Hotkey,
    Tray {
        right: bool,
    },
    Tick(Instant),
    Message(M),
}
impl<A, M> Event<A, M> {
    /// Stable identity of the owning native window for targeted events.
    pub fn window(&self) -> Option<WindowId> {
        match self {
            Self::Adjust(id, ..)
            | Self::Click(id, ..)
            | Self::Context(id, ..)
            | Self::Drag { window: id, .. }
            | Self::Scroll(id, ..)
            | Self::Change(id, ..)
            | Self::Submit(id, ..)
            | Self::Key(id, ..)
            | Self::Close(id)
            | Self::Blur(id)
            | Self::Activated(id) => Some(*id),
            _ => None,
        }
    }
}
pub struct Commands<A> {
    pub(super) next_id: WindowId,
    pub(super) opened: Vec<(WindowId, WindowSpec)>,
    pub(super) closed: Vec<WindowId>,
    pub(super) pointer: Option<Point>,
    pub(super) selective: bool,
    pub(super) redraw: Vec<WindowId>,
    pub(super) activate: Option<WindowId>,
    pub(super) minimize: Option<WindowId>,
    // 同一轮消息可能同时操作多个窗口，按请求顺序执行。
    pub(super) zoom: Vec<(WindowId, Option<bool>)>,
    pub(super) focus: Option<(WindowId, Option<A>)>,
    pub(super) quit: bool,
    pub(super) move_window: Option<(WindowId, Point)>,
    pub(super) refresh: Option<WindowId>,
}
impl<A> Default for Commands<A> {
    fn default() -> Self {
        Self {
            pointer: None,
            next_id: 0,
            opened: Vec::new(),
            closed: Vec::new(),
            activate: None,
            selective: false,
            redraw: vec![],
            minimize: None,
            zoom: Vec::new(),
            focus: None,
            quit: false,
            move_window: None,
            refresh: None,
        }
    }
}
impl<A> Commands<A> {
    /// Window-local pointer for a click. None for keyboard and assistive input.
    pub fn pointer(&self) -> Option<Point> {
        self.pointer
    }
    /// Redraw only subscribers to changed signals, explicitly requested
    /// windows, and surfaces with new input, size or animation state.
    pub fn tracked(&mut self) {
        self.selective = true
    }
    pub fn invalidate(&mut self, id: WindowId) {
        self.tracked();
        if !self.redraw.contains(&id) {
            self.redraw.push(id)
        }
    }
    /// Reserve an identity now, mount after this event. IDs are never
    /// recycled, so a late background response cannot target another window.
    pub fn open_window(&mut self, spec: WindowSpec) -> WindowId {
        let id = self.next_id;
        self.next_id = self
            .next_id
            .checked_add(1)
            .expect("window ID space exhausted");
        self.opened.push((id, spec));
        id
    }
    /// Destroy the native window and all of its host-side interaction state.
    /// Closing the final window ends the event loop. Returning None from
    /// view instead hides the window for reuse.
    pub fn close_window(&mut self, id: WindowId) {
        if !self.closed.contains(&id) {
            self.closed.push(id)
        }
    }
    pub fn activate(&mut self, id: WindowId) {
        self.activate = Some(id)
    }
    pub fn minimize(&mut self, id: WindowId) {
        self.minimize = Some(id)
    }
    /// 请求原生窗口最大化或还原，传入 None 时根据系统实时状态切换。
    pub fn zoom(&mut self, id: WindowId, maximized: Option<bool>) {
        self.zoom.push((id, maximized));
    }
    pub fn focus(&mut self, id: WindowId, action: A) {
        self.focus = Some((id, Some(action)))
    }
    pub fn end_edit(&mut self, id: WindowId) {
        self.focus = Some((id, None))
    }
    pub fn reposition(&mut self, id: WindowId) {
        self.refresh = Some(id)
    }
    pub fn move_by(&mut self, id: WindowId, delta: Point) {
        self.move_window = Some((id, delta))
    }
    pub fn quit(&mut self) {
        self.quit = true
    }
}
/// Typed worker-to-UI mailbox. Nothing dereferences data from a window message.
pub struct Proxy<M> {
    pub(super) tx: mpsc::Sender<M>,
    pub(super) thread: u32,
}
impl<M> Clone for Proxy<M> {
    fn clone(&self) -> Self {
        Self {
            tx: self.tx.clone(),
            thread: self.thread,
        }
    }
}
impl<M> Proxy<M> {
    /// An offscreen runner can drain this channel without a Windows message pump.
    pub fn channel() -> (Self, mpsc::Receiver<M>) {
        let (tx, rx) = mpsc::channel();
        (Self { tx, thread: 0 }, rx)
    }
    pub fn send(&self, message: M) -> bool {
        if self.tx.send(message).is_err() {
            return false;
        }
        if self.thread != 0 {
            unsafe {
                PostThreadMessageW(self.thread, WAKE, 0, 0);
            }
        }
        true
    }
}
/// CPU wall time spent inside the graphics calls for one frame.
/// A stalled driver or scheduler is visible here even when scene creation
/// remains cheap. These durations do not measure physical scanout.
#[derive(Debug, Clone, Copy, Default)]
pub struct SubmitTimings {
    pub acquire: std::time::Duration,
    pub draw: std::time::Duration,
    pub release: std::time::Duration,
    pub commit: std::time::Duration,
}
/// CPU timings stop when the presentation API returns, not when a physical
/// display scans the frame. 'damage' is in logical pixels.
#[derive(Debug, Clone, Copy)]
pub struct FrameInfo {
    pub window: WindowId,
    pub started: Instant,
    pub build: std::time::Duration,
    pub submit: std::time::Duration,
    pub stages: SubmitTimings,
    pub layers: usize,
    pub targets: usize,
    pub damage: Option<Rect>,
    pub regions: usize,
    pub repainted_pixels: u64,
    /// Cumulative counters for resources shared on this UI thread.
    pub resources: super::ResourceStats,
    pub gpu: bool,
    pub shader_draws: usize,
    pub shader_failures: usize,
}
pub trait Application {
    type Action: PartialEq + Clone;
    type Message: Send + 'static;
    /// Compile expensive, trusted materials before starting the animation clock.
    fn preload_shaders(&self) -> &'static [&'static str] {
        &[]
    }
    fn preload_materials(&self) -> &'static [crate::Shader] {
        &[]
    }
    /// Optional owned caption, consulted when creating a new window.
    fn window_title(&self, _id: WindowId) -> Option<&str> {
        None
    }
    fn started(&mut self, _proxy: Proxy<Self::Message>, _gpu: bool) {}
    fn presented(&mut self, _frame: FrameInfo) {}
    fn event(
        &mut self,
        event: Event<Self::Action, Self::Message>,
        commands: &mut Commands<Self::Action>,
    );
    fn view(
        &mut self,
        window: WindowId,
        display: Display,
        input: Input<Self::Action>,
    ) -> Option<View<Self::Action>>;
    /// Resolve deferred popups and keyboard focus after the host has
    /// restored the previous overlay state. Override to supply context to
    /// modal components. The implementation must call Scene::finish once.
    fn finish_view(&mut self, _id: WindowId, scene: &mut Scene<Self::Action>) {
        scene.finish()
    }
    /// No deadline means no polling or animation loop.
    fn next_wakeup(&self) -> Option<Instant> {
        None
    }
    fn closing(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rect;
    #[test]
    fn docking_stays_on_the_same_edge_on_secondary_monitors() {
        let d = Display {
            native: None,
            work: rect(0., 0., 1280., 692.),
            origin: (-1920, 42),
            scale: 1.5,
            reduced_motion: false,
        };
        let place = |a, r| d.place(a, r, (20, -20));
        assert_eq!(
            place(Anchor::Right(0.5), rect(0., 0., 24., 44.)),
            (-36, 528)
        );
        assert_eq!(
            place(Anchor::Right(0.5), rect(0., 0., 600., 400.)),
            (-900, 261)
        );
        assert_eq!(place(Anchor::Top, rect(0., 0., 400., 34.)), (-1260, 42));
        assert_eq!(place(Anchor::Pointer, rect(0., 0., 200., 150.)), (-300, 42));
    }
}
