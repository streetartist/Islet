//! Deferred drawing keeps menus and hints above clipped lists. The anchor
//! uses the same local-to-window transform as hit testing.
use crate::*;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Menu,
    Dialog,
    Hint,
}
#[derive(Clone)]
pub struct Popup<A> {
    kind: Kind,
    width: Option<f32>,
    gap: f32,
    close: Option<A>,
    view: Element<'static, A>,
    pub(crate) help: Option<Rc<str>>,
}
impl<A> Popup<A> {
    pub fn menu(close: A, content: Element<'static, A>) -> Self {
        Self {
            kind: Kind::Menu,
            width: None,
            gap: 6.,
            close: Some(close),
            view: content,
            help: None,
        }
    }
    pub fn dialog(close: A, content: Element<'static, A>) -> Self {
        Self {
            kind: Kind::Dialog,
            width: Some(368.),
            gap: 0.,
            close: Some(close),
            view: content,
            help: None,
        }
    }
    pub fn hint(label: impl Into<String>) -> Self {
        let label = label.into();
        Self {
            kind: Kind::Hint,
            width: None,
            gap: 7.,
            close: None,
            help: Some(Rc::from(label.as_str())),
            view: text(label)
                .caption()
                .wrap()
                .max_width(260.)
                .padding((12., 7.))
                .default_radius(10.)
                .named("Tooltip"),
        }
    }
    pub fn width(mut self, v: f32) -> Self {
        self.width = Some(v);
        self
    }
    pub fn gap(mut self, v: f32) -> Self {
        self.gap = v;
        self
    }
    pub(crate) fn is_hint(&self) -> bool {
        self.kind == Kind::Hint
    }
    pub(crate) fn visible(&self, hot: Response, keyboard: bool) -> bool {
        self.kind != Kind::Hint || hot.hovered || hot.focused && keyboard
    }
}
#[derive(Clone)]
pub(crate) struct Pending<A> {
    popup: Rc<Popup<A>>,
    anchor: Rect,
    scale: f32,
    theme: Theme,
    token: u64,
}
impl<A> std::fmt::Debug for Pending<A> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Popup")
    }
}
#[derive(Clone)]
pub(crate) struct Overlay<A> {
    pending: Vec<Pending<A>>,
    pub area: Option<Rect>,
    hint_start: Option<usize>,
    dismiss: Option<A>,
    levels: Vec<(u64, Rc<LayoutTree>)>,
    depth: usize,
    menu: bool,
}
impl<A> Default for Overlay<A> {
    fn default() -> Self {
        Self {
            pending: vec![],
            area: None,
            hint_start: None,
            dismiss: None,
            levels: vec![],
            depth: 0,
            menu: false,
        }
    }
}
impl<A> std::fmt::Debug for Overlay<A> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Overlay")
    }
}
impl<A: Clone + PartialEq> Scene<A> {
    /// The innermost modal action, suitable for Escape or a back gesture.
    pub fn dismiss_action(&self) -> Option<&A> {
        self.overlay.as_ref()?.dismiss.as_ref()
    }
    pub(crate) fn semantic_layers(&self) -> &[Layer] {
        let end = self
            .overlay
            .as_ref()
            .and_then(|o| o.hint_start)
            .unwrap_or(self.layers.len());
        &self.layers[self.semantic_start.min(end)..end]
    }
    pub fn is_menu(&self) -> bool {
        self.overlay.as_ref().is_some_and(|o| o.menu)
    }
    pub(crate) fn modal_depth(&self) -> usize {
        self.overlay.as_ref().map_or(0, |o| o.depth)
    }
    /// Optional retention for custom hosts. Call before finish().
    pub fn retain_popups(&mut self, previous: &Self) {
        if let (Some(current), Some(old)) = (&mut self.overlay, &previous.overlay) {
            current.levels.clone_from(&old.levels);
        }
    }
    pub(crate) fn defer(
        &mut self,
        popup: Rc<Popup<A>>,
        r: Rect,
        transform: Transform,
        theme: &Theme,
        token: u64,
    ) {
        self.overlay
            .get_or_insert_with(Default::default)
            .pending
            .push(Pending {
                popup,
                anchor: transform.bounds(r),
                scale: transform.xx.hypot(transform.xy).max(0.1),
                theme: theme.clone(),
                token,
            })
    }
    pub(crate) fn render_popups(&mut self) {
        // The front-most modal owns focus and pointer capture. A tooltip
        // behind it must never disclose content from a hidden subtree.
        if self.overlay.as_ref().is_none_or(|o| o.pending.is_empty()) {
            return;
        }
        let mut count = 0;
        for i in 0..8 {
            let host = self.overlay.as_mut().unwrap();
            let Some(p) = host
                .pending
                .iter()
                .rev()
                .find(|p| p.popup.kind != Kind::Hint)
                .cloned()
                .or_else(|| host.pending.last().cloned())
            else {
                break;
            };
            host.pending.clear();
            if host
                .levels
                .get(i)
                .is_none_or(|(token, _)| *token != p.token)
            {
                host.levels.truncate(i);
                host.levels.push((p.token, Rc::new(LayoutTree::new())));
            }
            let engine = host.levels[i].1.clone();
            count = i + 1;
            let Pending {
                popup,
                anchor,
                scale,
                theme,
                token,
            } = p;
            let t = theme.colors();
            let safe = self
                .bounds
                .inset((9. * scale).min(self.bounds.w.min(self.bounds.h) * 0.25));
            let width = popup
                .width
                .or_else(|| (popup.kind == Kind::Menu).then_some(anchor.w / scale))
                .map(|v| v.min(safe.w / scale).max(1.));
            let mut view = popup.view.clone().theme(theme).key(("popup", token));
            if popup.kind == Kind::Hint {
                host.hint_start = Some(self.layers.len());
                view = view
                    .background(t.text)
                    .ink(t.surface)
                    .max_width((safe.w / scale).min(260.))
            } else {
                view = view.shadow(rgb(0).alpha(0.18), 14., 4.).border(t.line, 1.);
            }
            view = view.max_height(safe.h / scale).clip();
            let layer = engine.layout(view, width, None);
            let size = layer.bounds();
            let (w, h) = (size.w * scale, size.h * scale);
            let below = anchor.bottom() + popup.gap * scale;
            let above = anchor.y - popup.gap * scale - h;
            let x = match popup.kind {
                Kind::Dialog => self.bounds.cx() - w * 0.5,
                Kind::Hint => anchor.cx() - w * 0.5,
                Kind::Menu => anchor.x,
            }
            .clamp(safe.x, (safe.right() - w).max(safe.x));
            let y = match popup.kind {
                Kind::Dialog => self.bounds.cy() - h * 0.5,
                _ if below + h <= safe.bottom() || above < safe.y => below,
                _ => above,
            }
            .clamp(safe.y, (safe.bottom() - h).max(safe.y));
            if let Some(id) = &popup.close {
                self.block_events();
                let host = self.overlay.as_mut().unwrap();
                host.dismiss = Some(id.clone());
                host.menu = popup.kind == Kind::Menu;
                host.depth += 1;
                host.area = Some(rect(x, y, w, h));
                if popup.kind == Kind::Dialog {
                    self.fill(self.bounds, 0., rgb(0x080c1b).alpha(0.42))
                }
                self.interact(id.clone(), self.bounds, 0., Role::Barrier, "关闭");
            }
            let to_window = Transform::translate(x, y).child(Transform::scale(scale, scale));
            self.transform(to_window, |s| layer.draw(s, pt(0., 0.)));
        }
        let host = self.overlay.as_mut().unwrap();
        host.pending.clear();
        host.levels.truncate(count);
    }
}
impl Scope<'_> {
    /// A keyboard-accessible selector backed by the same signal as its options.
    pub fn select<L: AsRef<str>>(
        &mut self,
        label: &str,
        items: &[L],
        selected: &Signal<usize>,
    ) -> Widget {
        let id = (self.id(), "select", selected.identity());
        let open = self.state((id, "open"), || false);
        let active = selected.get();
        let name = items.get(active).map(|x| x.as_ref()).unwrap_or(label);
        let toggle = open.clone();
        let mut button = row![text(name).medium().flex(1.), text("⌄").secondary()]
            .gap(10.)
            .padding((14., 10.))
            .default_radius(13.)
            .named("Select")
            .background(self.theme().colors().raised)
            .on_click(
                Handler::click((id, "button"), move || toggle.toggle()),
                format!("{label}，{name}"),
            )
            .enabled(!items.is_empty());
        if open.get() && !items.is_empty() {
            let c = self.theme().colors();
            let offset = self.state((id, "scroll"), || 0.);
            let cur = offset.get();
            let wheel = Handler::new((id, "scroll"), move |e| {
                if let Interaction::Scroll(y) = e {
                    offset.set(y);
                }
            });
            let panel = card()
                .padding(6.)
                .default_radius(15.)
                .named("Menu")
                .gap(2.)
                .scroll(wheel, cur)
                .children(items.iter().enumerate().map(|(i, label)| {
                    let (v, o) = (selected.clone(), open.clone());
                    let item = Handler::click((id, i), move || {
                        v.set(i);
                        o.set(false);
                    });
                    row![
                        text(label.as_ref()).flex(1.),
                        text(if active == i { "✓" } else { "" }).medium()
                    ]
                    .min_height(35.)
                    .default_radius(10.)
                    .named("MenuItem")
                    .hover(c.raised)
                    .padding((9., 4.))
                    .when(active == i, |e| e.ink(c.accent))
                    .action(item, Role::Radio(active == i), label.as_ref())
                }));
            let cancel = Handler::click((id, "dismiss"), move || {
                open.set(false);
            });
            button = button.popup(Popup::menu(cancel, panel))
        }
        button
    }
}
