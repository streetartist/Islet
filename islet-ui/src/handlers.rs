//! Local actions for small applications. The very same Element, Scene and
//! layout objects can instead use your own enum with Application.
use crate::{button, input, timeline::hash, toggle, Element, Point, Scope, Signal};
use std::{hash::Hash, rc::Rc};

#[derive(Clone, Debug, PartialEq)]
pub enum Interaction {
    Adjust(f32),
    Click,
    Edit(String),
    Submit(String),
    Scroll(f32),
    Context,
    Drag {
        delta: Point,
        point: Point,
        finished: bool,
    },
}
/// Compares by stable identity only. Host dispatch always uses the most
/// recent view's closure, even when focus survives a view update.
#[derive(Clone)]
pub struct Handler {
    id: u64,
    callback: Rc<dyn Fn(Interaction)>,
}
impl Handler {
    pub fn new(id: impl Hash, callback: impl Fn(Interaction) + 'static) -> Self {
        Self {
            id: hash(id),
            callback: Rc::new(callback),
        }
    }
    pub fn click(id: impl Hash, f: impl Fn() + 'static) -> Self {
        Self::new(id, move |e| {
            if e == Interaction::Click {
                f()
            }
        })
    }
    pub fn dispatch(&self, event: Interaction) {
        (self.callback)(event)
    }
}
impl PartialEq for Handler {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
impl Eq for Handler {}
impl std::fmt::Debug for Handler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Handler").field(&self.id).finish()
    }
}
pub type Widget = Element<'static, Handler>;
impl Scope<'_> {
    pub fn handler(&self, key: impl Hash, callback: impl Fn(Interaction) + 'static) -> Handler {
        Handler::new((self.id(), key), callback)
    }
    #[track_caller]
    pub fn button(&self, label: impl Into<String>, click: impl Fn() + 'static) -> Widget {
        let site = std::panic::Location::caller();
        self.action((site.file(), site.line(), site.column()), label, click)
    }
    pub fn action(
        &self,
        key: impl Hash,
        label: impl Into<String>,
        click: impl Fn() + 'static,
    ) -> Widget {
        button(Handler::click((self.id(), "action", key), click), label)
    }
    /// Selectable and copyable text with a persistent local identity.
    pub fn selectable(&self, key: impl Hash, value: impl Into<String>) -> Widget {
        crate::text(value)
            .wrap()
            .selectable(self.handler(("selectable", key), |_| {}))
    }
    pub fn input(&self, hint: impl Into<String>, value: &Signal<String>) -> Widget {
        self.entry(hint, value, |_| {})
    }
    pub fn entry(
        &self,
        hint: impl Into<String>,
        value: &Signal<String>,
        submit: impl Fn(String) + 'static,
    ) -> Widget {
        let v = value.clone();
        let h = self.handler(("input", v.identity()), move |e| match e {
            Interaction::Edit(s) => {
                v.set(s);
            }
            Interaction::Submit(s) => submit(s),
            _ => {}
        });
        input(h, value.get(), hint)
    }
    pub fn toggle(&self, label: impl Into<String>, state: &Signal<bool>) -> Widget {
        let v = state.clone();
        toggle(
            Handler::click((self.id(), "toggle", v.identity()), move || v.toggle()),
            state.get(),
            label,
        )
    }
    /// A virtual list with a retained scroll position, no external controller required.
    pub fn list(
        &mut self,
        key: impl Hash + Copy,
        count: usize,
        row_height: f32,
        build: impl Fn(usize) -> Widget + 'static,
    ) -> Widget {
        let offset = self.state(("list.offset", key), || 0.);
        self.list_at(key, &offset, count, row_height, build)
    }
    pub fn list_at(
        &mut self,
        key: impl Hash,
        offset: &Signal<f32>,
        count: usize,
        row_height: f32,
        build: impl Fn(usize) -> Widget + 'static,
    ) -> Widget {
        let list = self.remember(("list.view", key), || crate::VirtualList::new().overscan(2));
        let content = list.fixed(count, row_height, build);
        self.scroll(content, offset)
    }
    pub fn scroll(&self, content: Widget, value: &Signal<f32>) -> Widget {
        let n = value.clone();
        let h = self.handler(("scroll", n.identity()), move |e| {
            if let Interaction::Scroll(y) = e {
                n.set(y);
            }
        });
        crate::column()
            .child(content)
            .scroll(h, value.get())
            .scroll_gutter(12.)
            .flex(1.)
    }
}
