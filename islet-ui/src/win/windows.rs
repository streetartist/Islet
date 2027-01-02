//! Same-thread window orchestration. A handle retains neither the window
//! nor its component tree. Closing and reopening creates a new identity.
use super::launcher::{native, Pane, Window};
use super::{Application, Commands, Display, Event, FrameInfo, Key, Proxy, View, WindowId};
use crate::{Handler, Input, Scope, TaskHub, Widget};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    rc::{Rc, Weak},
};

enum Request {
    Open(Option<String>, Box<Pane>),
    Close(WindowId),
    Focus(WindowId),
    Minimize(WindowId),
    Zoom(WindowId, Option<bool>),
    Rename(WindowId, String),
    Exit,
}
#[derive(Default)]
struct Queue {
    items: RefCell<Vec<Request>>,
    wake: RefCell<Option<Proxy<()>>>,
}
/// Local window operations. Obtain a handle in a component via cx.window()
/// and capture it in buttons or event handlers. Outside a live window
/// (for example during a snapshot), requests are inert.
#[derive(Clone, Default)]
pub struct WindowHandle {
    queue: Weak<Queue>,
    id: WindowId,
}
thread_local! {static CURRENT:RefCell<Vec<WindowHandle>>=const{RefCell::new(Vec::new())};}
impl Scope<'_> {
    pub fn window(&self) -> WindowHandle {
        CURRENT.with(|s| s.borrow().last().cloned().unwrap_or_default())
    }
}
impl WindowHandle {
    fn bind<R>(&self, build: impl FnOnce() -> R) -> R {
        struct End;
        impl Drop for End {
            fn drop(&mut self) {
                CURRENT.with(|s| {
                    s.borrow_mut().pop();
                });
            }
        }
        CURRENT.with(|s| s.borrow_mut().push(self.clone()));
        let _end = End;
        build()
    }
    fn push(&self, req: Request) {
        if let Some(q) = self.queue.upgrade() {
            let first = q.items.borrow().is_empty();
            q.items.borrow_mut().push(req);
            if first {
                if let Some(w) = q.wake.borrow().as_ref() {
                    w.send(());
                }
            }
        }
    }
    pub fn id(&self) -> WindowId {
        self.id
    }
    pub fn open(&self, window: Window, view: impl Fn(&mut Scope<'_>) -> Widget + 'static) {
        self.push(Request::Open(None, Box::new(window.pane(view))))
    }
    /// Repeated requests for a key bring the current window to the front.
    /// Closing it releases the key, so the next open starts with fresh state.
    pub fn open_once(
        &self,
        key: impl Into<String>,
        window: Window,
        view: impl Fn(&mut Scope<'_>) -> Widget + 'static,
    ) {
        self.push(Request::Open(Some(key.into()), Box::new(window.pane(view))))
    }
    /// Also updates the taskbar caption and the accessible window name.
    pub fn set_title(&self, title: impl Into<String>) {
        self.push(Request::Rename(self.id, title.into()))
    }
    /// Resizable windows fill the current monitor work area, keeping the
    /// previous size and position for restore.
    pub fn maximize(&self) {
        self.push(Request::Zoom(self.id, Some(true)))
    }
    pub fn restore(&self) {
        self.push(Request::Zoom(self.id, Some(false)))
    }
    pub fn toggle_maximize(&self) {
        self.push(Request::Zoom(self.id, None))
    }
    pub fn close(&self) {
        self.push(Request::Close(self.id))
    }
    pub fn focus(&self) {
        self.push(Request::Focus(self.id))
    }
    pub fn minimize(&self) {
        self.push(Request::Minimize(self.id))
    }
    pub fn quit(&self) {
        self.push(Request::Exit)
    }
}
pub(super) struct Workspace {
    panes: BTreeMap<WindowId, Pane>,
    named: BTreeMap<String, WindowId>,
    queue: Rc<Queue>,
    jobs: Option<TaskHub>,
}
impl Workspace {
    pub fn new(main: Pane) -> Self {
        Self {
            panes: BTreeMap::from([(0, main)]),
            named: BTreeMap::new(),
            queue: Rc::default(),
            jobs: None,
        }
    }
    fn close(&mut self, id: WindowId, cmd: &mut Commands<Handler>) {
        if !self.panes.get_mut(&id).is_some_and(Pane::can_close) {
            return;
        }
        if let Some(mut pane) = self.panes.remove(&id) {
            self.named.retain(|_, v| *v != id);
            pane.closed();
            cmd.close_window(id);
        }
    }
    fn drain(&mut self, cmd: &mut Commands<Handler>) {
        let requests = self.queue.items.take();
        for req in requests {
            match req {
                Request::Open(key, mut pane) => {
                    if let Some(id) = key.as_ref().and_then(|k| self.named.get(k)) {
                        cmd.activate(*id);
                        continue;
                    }
                    let id = cmd.open_window(pane.native_spec());
                    if let Some(key) = key {
                        self.named.insert(key, id);
                    }
                    pane.jobs = self.jobs.clone();
                    self.panes.insert(id, *pane);
                    cmd.activate(id);
                }
                Request::Zoom(id, on) => {
                    if let Some(pane) = self.panes.get_mut(&id) {
                        pane.request_zoom(id, on, cmd);
                    }
                }
                Request::Rename(id, title) => {
                    if let Some(pane) = self.panes.get_mut(&id) {
                        pane.rename(title);
                        cmd.invalidate(id);
                    }
                }
                Request::Close(id) => self.close(id, cmd),
                Request::Focus(id) => {
                    if self.panes.contains_key(&id) {
                        cmd.activate(id)
                    }
                }
                Request::Minimize(id) => {
                    if self.panes.contains_key(&id) {
                        cmd.minimize(id)
                    }
                }
                Request::Exit => {
                    cmd.quit();
                    break;
                }
            }
        }
    }
}
impl Application for Workspace {
    type Message = ();
    type Action = Handler;
    fn window_title(&self, id: WindowId) -> Option<&str> {
        self.panes.get(&id).map(Pane::title)
    }
    fn started(&mut self, proxy: Proxy<()>, _: bool) {
        *self.queue.wake.borrow_mut() = Some(proxy.clone());
        self.jobs = Some(TaskHub::new(move || {
            proxy.send(());
        }));
        for pane in self.panes.values_mut() {
            pane.jobs = self.jobs.clone();
        }
    }
    fn presented(&mut self, info: FrameInfo) {
        if let Some(pane) = self.panes.get_mut(&info.window) {
            pane.presented(info)
        }
    }
    fn event(&mut self, event: Event<Handler, ()>, cmd: &mut Commands<Handler>) {
        cmd.tracked();
        if let Some(id) = event.window() {
            if matches!(&event, Event::Close(_))
                || (matches!(&event, Event::Key(_, Key::Escape))
                    && self.panes.get(&id).is_some_and(Pane::escape))
                || matches!(&event,Event::Click(_,h) if *h==native(1))
            {
                self.close(id, cmd);
            } else if let Some(pane) = self.panes.get_mut(&id) {
                pane.dispatch(id, event, cmd)
            }
        } else if let (Event::Message(()), Some(jobs)) = (event, &self.jobs) {
            jobs.drain();
        }
        self.drain(cmd)
    }
    fn closing(&mut self) {
        self.queue.wake.borrow_mut().take();
        for pane in self.panes.values_mut() {
            pane.closed();
        }
        self.panes.clear();
    }
    fn finish_view(&mut self, id: WindowId, scene: &mut crate::Scene<Handler>) {
        if scene.overlay.is_none() {
            scene.finish();
            return;
        }
        let current = WindowHandle {
            queue: Rc::downgrade(&self.queue),
            id,
        };
        current.bind(|| {
            if let Some(jobs) = &self.jobs {
                jobs.enter(|| scene.finish())
            } else {
                scene.finish()
            }
        });
    }
    fn view(&mut self, id: WindowId, d: Display, input: Input<Handler>) -> Option<View<Handler>> {
        let current = WindowHandle {
            queue: Rc::downgrade(&self.queue),
            id,
        };
        current.bind(|| self.panes.get_mut(&id)?.view(d, input))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{text, win::window};
    use std::cell::Cell;
    #[test]
    fn named_windows_have_stable_identity_and_exactly_one_close_callback() {
        let mut app = Workspace::new(window("home").pane(|_| text("home")));
        let handle = WindowHandle {
            id: 0,
            queue: Rc::downgrade(&app.queue),
        };
        let mut cmd = Commands {
            next_id: 1,
            ..Default::default()
        };
        let calls = Rc::new(Cell::new(0));
        let closed = calls.clone();
        handle.open_once(
            "settings",
            window("设置").on_closed(move || closed.set(closed.get() + 1)),
            |_| text("A"),
        );
        handle.open_once("settings", window("ignored"), |_| text("B"));
        handle.open(window("proof"), |_| text("C"));
        app.drain(&mut cmd);
        assert_eq!(cmd.opened.len(), 2);
        assert_eq!(app.window_title(1), Some("设置"));
        assert_eq!(app.window_title(2), Some("proof"));
        let child = WindowHandle {
            id: 1,
            ..handle.clone()
        };
        child.close();
        child.close();
        app.drain(&mut cmd);
        assert_eq!(calls.get(), 1);
        assert_eq!(cmd.closed, [1]);
        handle.open_once("settings", window("new settings"), |_| text("new"));
        child.focus();
        child.close();
        app.drain(&mut cmd);
        assert_eq!(cmd.activate, Some(3));
        assert_eq!(app.window_title(3), Some("new settings"));
        assert_eq!(app.window_title(2), Some("proof"));
        assert_eq!(app.window_title(1), None);
        app.closing();
        assert_eq!(calls.get(), 1);
        drop(app);
        assert!(handle.queue.upgrade().is_none());
        handle.focus();
        handle.close();
    }
    #[test]
    fn nested_bindings_restore_the_right_owner() {
        let outer = WindowHandle {
            id: 2,
            ..Default::default()
        };
        let inner = WindowHandle {
            id: 8,
            ..Default::default()
        };
        let id = || CURRENT.with(|s| s.borrow().last().map(WindowHandle::id));
        outer.bind(|| {
            assert_eq!(id(), Some(2));
            inner.bind(|| assert_eq!(id(), Some(8)));
            assert_eq!(id(), Some(2));
        });
        assert_eq!(id(), None);
    }
}

#[cfg(test)]
mod transitions {
    use super::*;
    use crate::{rect, text, win::window};
    use std::cell::Cell;
    #[test]
    fn editor_can_defer_close_and_restore_its_size() {
        let allow = Rc::new(Cell::new(false));
        let enabled = allow.clone();
        let main = window("draft")
            .mode(crate::win::WindowMode::Custom)
            .size(368., 270.)
            .resizable(200., 200.)
            .close_on_escape(false)
            .on_close_requested(move || enabled.get())
            .pane(|_| text("sample"));
        let mut app = Workspace::new(main);
        let mut cmd = Commands {
            next_id: 1,
            ..Default::default()
        };
        let handle = WindowHandle {
            id: 0,
            queue: Rc::downgrade(&app.queue),
        };
        let d = Display {
            native: None,
            work: rect(0., 0., 1080., 740.),
            origin: (-1080, 0),
            scale: 1.,
            reduced_motion: true,
        };
        let view = |app: &mut Workspace| app.view(0, d, Input::default()).unwrap();
        handle.set_title("校样 · 01");
        handle.maximize();
        app.drain(&mut cmd);
        assert_eq!(app.window_title(0), Some("校样 · 01"));
        let max = view(&mut app);
        assert!(max.maximized);
        assert_eq!(max.scene.bounds, d.work);
        assert_eq!(max.mask.unwrap().1, 0.);
        handle.restore();
        app.drain(&mut cmd);
        let restored = view(&mut app);
        assert_eq!(restored.scene.bounds, rect(0., 0., 368., 270.));
        assert!(!restored.maximized);
        handle.close();
        app.drain(&mut cmd);
        assert!(cmd.closed.is_empty());
        allow.set(true);
        app.event(Event::Key(0, Key::Escape), &mut cmd);
        assert!(cmd.closed.is_empty());
        app.event(Event::Close(0), &mut cmd);
        assert_eq!(cmd.closed, [0]);
    }
}
