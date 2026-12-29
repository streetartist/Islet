//! Opt-in retained layout for signal-driven subtrees. Painting always gets
//! the current input and timeline, even when composition and layout are reused.
use crate::{pt, Element, LayoutStats, LayoutTree, Observer, Phase, Rect, Scene};

/// Holds only the current solved tree. Use one instance per independent
/// layout, e.g. an inspector or toolbar. Read signals in `mount`'s closure
/// or call `invalidate` when using external, untracked data.
pub struct Retained<A> {
    tree: LayoutTree,
    observer: Observer,
    solved: Option<Element<'static, A>>,
    size: (f32, f32),
    solves: u64,
}
impl<A> Default for Retained<A> {
    fn default() -> Self {
        Self {
            tree: LayoutTree::new(),
            observer: Observer::default(),
            solved: None,
            size: (0., 0.),
            solves: 0,
        }
    }
}
impl<A> Retained<A> {
    pub fn new() -> Self {
        Self::default()
    }
    /// Preserve keyed state while requesting a new tree on the next draw.
    pub fn invalidate(&mut self) {
        self.solved = None;
    }
    /// Unmount the entire subtree, including state, effects and listeners.
    pub fn clear(&mut self) {
        self.invalidate();
        self.tree.clear();
        self.observer = Observer::default();
    }
    pub fn layouts(&self) -> u64 {
        self.solves
    }
    pub fn stats(&self) -> LayoutStats {
        self.tree.stats()
    }
    pub fn needs_layout(&self, area: Rect) -> bool {
        self.solved.is_none()
            || self.size != (area.w, area.h)
            || self.observer.dirty() != Phase::Clean
    }
}
impl<A: Clone + PartialEq> Retained<A> {
    pub fn mount(
        &mut self,
        scene: &mut Scene<A>,
        area: Rect,
        build: impl FnOnce() -> Element<'static, A>,
    ) {
        if self.needs_layout(area) {
            self.solved = Some(
                self.observer
                    .observe(|| self.tree.fit(build(), area.w, area.h)),
            );
            self.solves = self.solves.wrapping_add(1);
            self.size = (area.w, area.h);
        } else {
            self.observer.subscribe();
        }
        if let Some(root) = &self.solved {
            root.draw(scene, pt(area.x, area.y));
        }
    }
}
