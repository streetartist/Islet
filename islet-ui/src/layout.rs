//! Incremental constraint graph, independent of the drawing backend.
use crate::{
    element::{Content, Element, Insets},
    pt, rect,
    timeline::hash,
    Paragraph, Rect, Scene,
};
use std::{cell::RefCell, collections::HashMap};
use taffy::prelude as tf;

/// Stats for one update. 'measured' counts solver leaf callbacks, not OS
/// shaping, which is counted separately by text_cache_stats.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayoutStats {
    pub nodes: usize,
    pub created: usize,
    pub removed: usize,
    pub changed: usize,
    pub measured: usize,
    pub duplicate_keys: usize,
}
struct Slot {
    id: tf::NodeId,
    children: Vec<tf::NodeId>,
    frame: u64,
    state: Option<Box<crate::component::Store>>,
}
#[derive(Clone, PartialEq)]
enum Leaf {
    Plain(Paragraph),
    Rich(crate::InlineLayout),
}
impl Leaf {
    fn min_width(&self) -> f32 {
        match self {
            Self::Plain(p) => p.min_width(),
            Self::Rich(p) => p.min_width(),
        }
    }
    fn natural_width(&self) -> f32 {
        match self {
            Self::Plain(p) => p.natural_width(),
            Self::Rich(p) => p.natural_width(),
        }
    }
    fn measure(&self, width: f32) -> crate::TextMetrics {
        match self {
            Self::Plain(p) => p.measure(width),
            Self::Rich(p) => p.measure(width),
        }
    }
}
struct Engine {
    tree: tf::TaffyTree<Leaf>,
    slots: HashMap<u64, Slot>,
    frame: u64,
    stats: LayoutStats,
    constraints: crate::Constraints,
}
impl Default for Engine {
    fn default() -> Self {
        let mut tree = tf::TaffyTree::new();
        // DirectWrite and Direct2D operate in logical sub-pixels. Rounding
        // here would change wrap decisions at 125% and 150% display scales.
        tree.disable_rounding();
        Self {
            tree,
            slots: HashMap::new(),
            frame: 0,
            stats: LayoutStats::default(),
            constraints: Default::default(),
        }
    }
}
impl Engine {
    fn sync<A>(
        &mut self,
        e: &mut Element<'_, A>,
        parent: u64,
        index: usize,
        inherited: &crate::Theme,
    ) -> tf::NodeId {
        let mut design = e.design.as_ref().unwrap_or(inherited).clone();
        if let Some(p) = e.palette_override {
            design = design.palette(p)
        }
        let authored = (e.style.padding, e.style.min_size.height);
        e.resolve_layout(&design);
        self.stats.nodes += 1;
        let mut key = hash((parent, e.kind, e.key, index * (e.key.is_none() as usize)));
        while self.slots.get(&key).is_some_and(|s| s.frame == self.frame) {
            self.stats.duplicate_keys += 1;
            key = hash((key, index, self.stats.duplicate_keys));
        }
        e.identity = key;
        let label = match &mut e.content {
            Content::Label(t) => Some(Leaf::Plain(t.prepare(&design).clone())),
            Content::Rich(p) => Some(Leaf::Rich(p.layout().clone())),
            _ => None,
        };
        let (id, mut old) = if let Some(slot) = self.slots.get_mut(&key) {
            slot.frame = self.frame;
            let mut changed = false;
            if self.tree.style(slot.id).unwrap() != &e.style {
                self.tree.set_style(slot.id, e.style.clone()).unwrap();
                changed = true;
            }
            if self.tree.get_node_context(slot.id) != label.as_ref() {
                self.tree.set_node_context(slot.id, label).unwrap();
                changed = true;
            }
            if changed {
                self.stats.changed += 1
            }
            (slot.id, std::mem::take(&mut slot.children))
        } else {
            let id = if let Some(label) = label {
                self.tree.new_leaf_with_context(e.style.clone(), label)
            } else {
                self.tree.new_leaf(e.style.clone())
            }
            .unwrap();
            self.slots.insert(
                key,
                Slot {
                    id,
                    children: vec![],
                    frame: self.frame,
                    state: None,
                },
            );
            self.stats.created += 1;
            (id, vec![])
        };
        (e.style.padding, e.style.min_size.height) = authored;
        if let Content::Component(build) = &e.content {
            let state = self
                .slots
                .get_mut(&key)
                .unwrap()
                .state
                .get_or_insert_with(Default::default);
            let child = build(&mut state.enter(key, &design, self.constraints));
            state.end();
            e.children.clear();
            e.children.push(child);
        }
        let mut reorder = old.len() != e.children.len();
        for (i, c) in e.children.iter_mut().enumerate() {
            let child = self.sync(c, key, i, &design);
            if let Some(prev) = old.get_mut(i) {
                reorder |= *prev != child;
                *prev = child
            } else {
                old.push(child)
            }
        }
        old.truncate(e.children.len());
        if reorder {
            self.tree.set_children(id, &old).unwrap();
            self.stats.changed += 1;
        }
        if !old.is_empty() {
            self.slots.get_mut(&key).unwrap().children = old
        }
        id
    }
    fn assign<A>(&mut self, e: &mut Element<'_, A>, x: f32, y: f32) {
        let v = self.tree.layout(self.slots[&e.identity].id).unwrap();
        let left = x + v.location.x;
        let top = y + v.location.y;
        e.bounds = rect(left, top, v.size.width, v.size.height);
        if let Some(store) = &mut self.slots.get_mut(&e.identity).unwrap().state {
            store.arranged(e.bounds)
        }
        e.padding = Insets {
            left: v.padding.left,
            right: v.padding.right,
            bottom: v.padding.bottom,
            top: v.padding.top,
        };
        let (h, bottom) = (v.size.height, v.padding.bottom);
        let mut extent = top;
        for c in &mut e.children {
            self.assign(c, left, top);
            extent = extent.max(c.bounds.bottom());
        }
        e.content_height = (extent - top + bottom).max(h);
    }
    fn solve<A>(&mut self, e: &mut Element<'_, A>, width: Option<f32>, height: Option<f32>) {
        self.frame = self.frame.wrapping_add(1);
        self.stats = LayoutStats::default();
        self.constraints = crate::Constraints { width, height };
        let requested = e.style.size;
        if let Some(w) = width {
            e.style.size.width = tf::length(w.max(0.))
        }
        if let Some(h) = height {
            e.style.size.height = tf::length(h.max(0.))
        }
        let root = self.sync(e, 0, 0, &crate::Theme::default());
        e.style.size = requested;
        if self.slots.len() > self.stats.nodes {
            self.slots.retain(|_, s| {
                if s.frame == self.frame {
                    return true;
                }
                self.tree.remove(s.id).unwrap();
                self.stats.removed += 1;
                false
            })
        }
        let available = |v: Option<f32>| {
            v.map_or(tf::AvailableSpace::MaxContent, |n| {
                tf::AvailableSpace::Definite(n.max(0.))
            })
        };
        let space = tf::Size {
            width: available(width),
            height: available(height),
        };
        self.tree
            .compute_layout_with_measure(root, space, |inputs, _, context, style| {
                taffy::compute_leaf_layout(
                    inputs,
                    style,
                    |_, _| 0.,
                    |known, available| {
                        let Some(p) = context else {
                            return tf::Size {
                                width: known.width.unwrap_or(0.),
                                height: known.height.unwrap_or(0.),
                            };
                        };
                        self.stats.measured += 1;
                        let limit = known.width.unwrap_or(match available.width {
                            tf::AvailableSpace::MinContent => p.min_width(),
                            tf::AvailableSpace::MaxContent => p.natural_width().ceil(),
                            tf::AvailableSpace::Definite(w) => w.max(0.),
                        });
                        let m = p.measure(limit);
                        tf::Size {
                            width: known.width.unwrap_or(m.width.ceil().min(limit)),
                            height: known.height.unwrap_or(m.height),
                        }
                    },
                )
            })
            .expect("Islet owns the root of the constraint tree");
        self.assign(e, 0., 0.);
    }
}

/// Keep one tree per independently sized surface. The graph retains only
/// layout data. Changing a background, hover state or a callback is free of
/// text measurement and does not dirty the solver.
#[derive(Default)]
pub struct LayoutTree(RefCell<Engine>);
impl LayoutTree {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn stats(&self) -> LayoutStats {
        self.0.borrow().stats
    }
    pub fn clear(&self) {
        *self.0.borrow_mut() = Engine::default()
    }
    pub fn layout<'a, A>(
        &self,
        mut root: Element<'a, A>,
        width: Option<f32>,
        height: Option<f32>,
    ) -> Element<'a, A> {
        self.0.borrow_mut().solve(&mut root, width, height);
        root
    }
    pub fn at_width<'a, A>(&self, root: Element<'a, A>, width: f32) -> Element<'a, A> {
        self.layout(root, Some(width), None)
    }
    pub fn fit<'a, A>(&self, root: Element<'a, A>, width: f32, height: f32) -> Element<'a, A> {
        self.layout(root, Some(width), Some(height))
    }
    pub fn mount<A: Clone + PartialEq>(
        &self,
        scene: &mut Scene<A>,
        area: Rect,
        root: Element<'_, A>,
    ) {
        self.fit(root, area.w, area.h)
            .draw(scene, pt(area.x, area.y))
    }
}
impl<A: Clone + PartialEq> Scene<A> {
    pub fn mount(&mut self, area: Rect, root: Element<'_, A>) {
        LayoutTree::new().mount(self, area, root)
    }
    pub fn show(&mut self, root: Element<'_, A>) {
        self.mount(self.bounds, root)
    }
}
