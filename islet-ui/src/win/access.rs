//! Bridge the visible scene to Windows UI Automation. AccessKit's action
//! handlers may run on COM threads: only small typed requests cross threads.
//! UI actions (which can contain Rc or closures) never leave the UI thread.
use super::platform::WAKE;
use crate::{pt, Paint, Rect, Role, Scene};
use accesskit::{
    self as ak, Action, ActionHandler, ActionRequest, ActivationHandler, Node, NodeId, TreeId,
    TreeInfo, TreeUpdate,
};
use accesskit_windows::SubclassingAdapter;
use std::sync::mpsc;
use windows_sys::Win32::{
    Foundation::HWND, System::Threading::GetCurrentThreadId,
    UI::WindowsAndMessaging::PostThreadMessageW,
};

const ROOT: NodeId = NodeId(0);
#[derive(Clone)]
struct Sender {
    out: mpsc::Sender<Option<ActionRequest>>,
    thread: u32,
}
impl Sender {
    fn post(&self, v: Option<ActionRequest>) {
        if self.out.send(v).is_ok() {
            unsafe {
                PostThreadMessageW(self.thread, WAKE, 0, 0);
            }
        }
    }
}
impl ActivationHandler for Sender {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.post(None);
        None
    }
}
impl ActionHandler for Sender {
    fn do_action(&mut self, r: ActionRequest) {
        self.post(Some(r))
    }
}
struct Binding<A> {
    id: NodeId,
    action: A,
    slider: Option<crate::Slider>,
}
struct Index<A> {
    next: u64,
    bindings: Vec<Binding<A>>,
}
impl<A> Default for Index<A> {
    fn default() -> Self {
        Self {
            next: 1,
            bindings: vec![],
        }
    }
}
fn bounds(r: Rect, dpi: f32) -> ak::Rect {
    ak::Rect::new(
        (r.x * dpi) as f64,
        (r.y * dpi) as f64,
        (r.right() * dpi) as f64,
        (r.bottom() * dpi) as f64,
    )
}
impl<A: Clone + PartialEq> Index<A> {
    fn tree(&mut self, scene: Option<&Scene<A>>, title: &str, dpi: f32, margin: i32) -> TreeUpdate {
        let bounds = |r: Rect, scale: f32| {
            let mut v = bounds(r, scale);
            v.x0 += margin as f64;
            v.x1 += margin as f64;
            v
        };
        let mut root = Node::new(ak::Role::Window);
        root.set_label(title);
        let mut nodes = Vec::new();
        let mut focused = ROOT;
        let mut bindings = Vec::<Binding<A>>::new();
        let mut order = Vec::new();
        if let Some(scene) = scene {
            root.set_bounds(bounds(scene.bounds, dpi));
            for hit in &scene.hits {
                let r = hit.bounds.clip(hit.clip);
                if r.empty()
                    || matches!(hit.role, Role::Barrier | Role::Resize(_))
                    || bindings.iter().any(|b| b.action == hit.id)
                {
                    continue;
                }
                let id = self
                    .bindings
                    .iter()
                    .find(|b| b.action == hit.id)
                    .map_or_else(
                        || {
                            let v = NodeId(self.next);
                            self.next += 1;
                            v
                        },
                        |b| b.id,
                    );
                let mut n = match &hit.role {
                    Role::Field { .. } => {
                        // Do not mirror field buffers (e.g. invitations) to
                        // automation clients. Actual editing stays in Win32.
                        let mut n = Node::new(ak::Role::TextInput);
                        n.set_placeholder(hit.label.as_str());
                        n
                    }
                    Role::Slider(model) => {
                        let mut n = Node::new(ak::Role::Slider);
                        n.set_min_numeric_value(model.min as f64);
                        n.set_max_numeric_value(model.max as f64);
                        n.set_numeric_value_step(model.step as f64);
                        n.set_numeric_value(model.value as f64);
                        n.add_action(Action::Increment);
                        n.add_action(Action::Decrement);
                        n.add_action(Action::SetValue);
                        n
                    }
                    Role::Toggle(on) | Role::Check(on) | Role::Radio(on) => {
                        let mut n = Node::new(match hit.role {
                            Role::Check(_) => ak::Role::CheckBox,
                            Role::Radio(_) => ak::Role::RadioButton,
                            _ => ak::Role::Switch,
                        });
                        n.set_toggled(if *on {
                            ak::Toggled::True
                        } else {
                            ak::Toggled::False
                        });
                        n
                    }
                    Role::Selectable => {
                        let mut n = Node::new(ak::Role::Label);
                        n.set_value(hit.label.as_str());
                        n
                    }
                    Role::Link => Node::new(ak::Role::Link),
                    _ => Node::new(ak::Role::Button),
                };
                n.set_bounds(bounds(r, dpi));
                if hit.role != Role::Selectable {
                    n.set_label(hit.label.as_str());
                }
                if let Some(help) = &hit.description {
                    n.set_description(help.as_ref());
                }
                n.add_action(Action::Focus);
                if !matches!(
                    hit.role,
                    Role::Field { .. } | Role::Slider(_) | Role::Selectable
                ) {
                    n.add_action(Action::Click)
                }
                if scene.input.focus.as_ref() == Some(&hit.id) {
                    focused = id
                }
                order.push((r.y, r.x, id));
                nodes.push((id, n));
                bindings.push(Binding {
                    id,
                    action: hit.id.clone(),
                    slider: match hit.role {
                        Role::Slider(v) => Some(v),
                        _ => None,
                    },
                });
            }
            // The last modal masks earlier content. Images and text fields
            // never contribute raw pixel data or values to the tree.
            for (i, layer) in scene.semantic_layers().iter().enumerate() {
                let Paint::Text {
                    value, edit: None, ..
                } = &layer.paint
                else {
                    continue;
                };
                let r = layer.transform.bounds(layer.bounds).clip(layer.clip);
                if r.empty() || layer.opacity < 0.1 || value.trim().is_empty() {
                    continue;
                }
                if scene.hits.iter().any(|h| {
                    h.bounds.contains(pt(r.cx(), r.cy()))
                        && match h.role {
                            Role::Barrier => false,
                            Role::Drag => h.label == *value,
                            _ => true,
                        }
                }) {
                    continue;
                }
                let mut n = Node::new(ak::Role::Label);
                n.set_value(value.as_str());
                n.set_bounds(bounds(r, dpi));
                let id = NodeId((1u64 << 63) | i as u64);
                order.push((r.y, r.x, id));
                nodes.push((id, n));
            }
        }
        self.bindings = bindings;
        order.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        root.set_children(order.into_iter().map(|(_, _, id)| id).collect::<Vec<_>>());
        nodes.push((ROOT, root));
        let mut info = TreeInfo::new(ROOT);
        info.toolkit_name = Some("Islet".into());
        info.toolkit_version = Some(env!("CARGO_PKG_VERSION").into());
        TreeUpdate {
            nodes,
            tree: Some(info),
            tree_id: TreeId::ROOT,
            focus: focused,
        }
    }
}
fn same_accessible_content<A: Clone + PartialEq>(a: &Scene<A>, b: &Scene<A>) -> bool {
    if a.bounds != b.bounds || a.input.focus != b.input.focus || a.hits.len() != b.hits.len() {
        return false;
    }
    if !a.hits.iter().zip(&b.hits).all(|(x, y)| {
        x.id == y.id
            && x.bounds == y.bounds
            && x.clip == y.clip
            && x.role == y.role
            && x.label == y.label
            && x.description == y.description
    }) {
        return false;
    }
    fn labels(layers: &[crate::Layer]) -> impl Iterator<Item = (usize, &str, Rect)> {
        layers
            .iter()
            .enumerate()
            .filter_map(|(i, l)| match &l.paint {
                Paint::Text {
                    value, edit: None, ..
                } if l.opacity >= 0.1 => {
                    Some((i, value.as_str(), l.transform.bounds(l.bounds).clip(l.clip)))
                }
                _ => None,
            })
    }
    labels(a.semantic_layers()).eq(labels(b.semantic_layers()))
}
pub(super) enum Request<A> {
    Activate,
    Focus(A),
    Click(A),
    Adjust(A, f32),
}
pub(super) struct Access<A> {
    adapter: SubclassingAdapter,
    rx: mpsc::Receiver<Option<ActionRequest>>,
    index: Index<A>,
    last: Option<(f32, i32)>,
}
impl<A: Clone + PartialEq> Access<A> {
    pub unsafe fn attach(hwnd: HWND) -> Self {
        let (out, rx) = mpsc::channel();
        let handler = Sender {
            out,
            thread: GetCurrentThreadId(),
        };
        let adapter = SubclassingAdapter::new(
            windows::Win32::Foundation::HWND(hwnd),
            handler.clone(),
            handler,
        );
        Self {
            adapter,
            rx,
            index: Index::default(),
            last: None,
        }
    }
    pub fn update(
        &mut self,
        scene: Option<&Scene<A>>,
        previous: Option<&Scene<A>>,
        title: &str,
        dpi: f32,
        margin: i32,
    ) {
        if self.last == Some((dpi, margin))
            && scene
                .zip(previous)
                .is_some_and(|(a, b)| same_accessible_content(a, b))
        {
            return;
        }
        let index = &mut self.index;
        if let Some(events) = self
            .adapter
            .update_if_active(|| index.tree(scene, title, dpi, margin))
        {
            self.last = Some((dpi, margin));
            events.raise()
        } else {
            self.last = None;
        }
    }
    pub fn poll(&mut self) -> Option<Request<A>> {
        while let Ok(request) = self.rx.try_recv() {
            let Some(r) = request else {
                self.last = None;
                return Some(Request::Activate);
            };
            if r.target_tree != TreeId::ROOT {
                continue;
            }
            let Some(b) = self.index.bindings.iter().find(|b| b.id == r.target_node) else {
                continue;
            };
            if let Some(s) = b.slider {
                let target = match r.action {
                    Action::Increment => Some(s.value + s.step),
                    Action::Decrement => Some(s.value - s.step),
                    Action::SetValue => match r.data {
                        Some(ak::ActionData::NumericValue(n)) if n.is_finite() => Some(n as f32),
                        _ => None,
                    },
                    _ => None,
                };
                if let Some(v) = target {
                    return Some(Request::Adjust(b.action.clone(), s.snap(v)));
                }
            }
            match r.action {
                Action::Focus => return Some(Request::Focus(b.action.clone())),
                Action::Click => return Some(Request::Click(b.action.clone())),
                _ => {}
            }
        }
        None
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn masks_modal_background_and_rejects_stale_ids() {
        let mut scene = Scene::new(300., 200., Default::default());
        let mut index = Index::default();
        scene.interact(1, scene.bounds, 0., Role::Button, "home");
        scene.text(scene.bounds, "old label", crate::font(12.), crate::rgb(0));
        index.tree(Some(&scene), "Test", 2., 0);
        let old = index.bindings[0].id;
        scene.block_events();
        scene.interact(2, scene.bounds, 0., Role::Barrier, "dismiss");
        scene.interact(
            3,
            scene.bounds,
            0.,
            Role::Field {
                value: "private".into(),
                font: crate::font(12.),
            },
            "code",
        );
        let tree = index.tree(Some(&scene), "Test", 2., 0);
        assert_eq!(tree.nodes.len(), 2);
        assert!(tree.nodes[0].1.value().is_none());
        assert_eq!(tree.nodes[0].1.bounds().unwrap().x1, 600.);
        assert_eq!(scene.focus_next(false), Some(3));
        assert_ne!(index.bindings[0].id, old);
        let shifted = index.tree(Some(&scene), "Test", 2., 107);
        assert_eq!(shifted.nodes[0].1.bounds().unwrap().x0, 107.);
        index.tree(None, "Test", 2., 0);
        assert!(index.bindings.is_empty());
    }
}
