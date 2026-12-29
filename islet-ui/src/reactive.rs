//! Revision-based dependency tracking on the UI thread. Worker ingress stays
//! typed and thread-safe through the host Proxy, signals are deliberately local.
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Phase {
    #[default]
    Clean,
    Compose,
    Paint,
    Layout,
}
#[derive(Clone)]
struct Read {
    clock: Rc<Cell<u64>>,
    version: u64,
    phase: Phase,
}
#[derive(Default)]
struct Dependencies {
    reads: Vec<Read>,
    index: std::collections::HashMap<usize, usize>,
}
impl Dependencies {
    const SMALL: usize = 24;
    fn clear(&mut self) {
        self.reads.clear();
        self.index.clear();
    }
    fn record(&mut self, r: Read) {
        // Avoid a hash table for small views. Build an index once larger
        // subtrees would pay quadratic cost for deduplication.
        if self.reads.len() < Self::SMALL {
            if let Some(entry) = self
                .reads
                .iter_mut()
                .find(|a| Rc::ptr_eq(&a.clock, &r.clock))
            {
                entry.phase = entry.phase.max(r.phase);
                return;
            }
        } else {
            if self.index.is_empty() {
                self.index.extend(
                    self.reads
                        .iter()
                        .enumerate()
                        .map(|(i, v)| (Rc::as_ptr(&v.clock) as usize, i)),
                );
            }
            let idx = *self
                .index
                .entry(Rc::as_ptr(&r.clock) as usize)
                .or_insert(self.reads.len());
            if let Some(entry) = self.reads.get_mut(idx) {
                entry.phase = entry.phase.max(r.phase);
                return;
            }
        }
        self.reads.push(r)
    }
}
impl Read {
    fn record(self) {
        READS.with(|reads| {
            if let Some(active) = reads.borrow_mut().last_mut() {
                active.record(self)
            }
        })
    }
}
thread_local! {static READS:RefCell<Vec<Dependencies>>=const{RefCell::new(Vec::new())};}
struct Collect;
impl Drop for Collect {
    fn drop(&mut self) {
        READS.with(|stack| {
            stack.borrow_mut().pop();
        });
    }
}
/// Captures only the reads of the last evaluation. Taking a different branch
/// automatically drops subscriptions to the previous one.
#[derive(Default)]
pub struct Observer {
    reads: Dependencies,
}
impl Observer {
    pub fn observe<R>(&mut self, f: impl FnOnce() -> R) -> R {
        self.reads.clear();
        self.include(f)
    }
    /// Add dependencies to an observation already made this frame.
    pub fn include<R>(&mut self, f: impl FnOnce() -> R) -> R {
        READS.with(|stack| stack.borrow_mut().push(std::mem::take(&mut self.reads)));
        let guard = Collect;
        let result = f();
        self.reads = READS.with(|stack| std::mem::take(stack.borrow_mut().last_mut().unwrap()));
        drop(guard);
        self.subscribe();
        result
    }
    pub(crate) fn subscribe(&self) {
        READS.with(|stack| {
            if let Some(parent) = stack.borrow_mut().last_mut() {
                for dep in &self.reads.reads {
                    parent.record(dep.clone())
                }
            }
        })
    }
    pub fn dirty(&self) -> Phase {
        self.reads
            .reads
            .iter()
            .filter(|r| r.version != r.clock.get())
            .map(|r| r.phase)
            .max()
            .unwrap_or_default()
    }
    pub fn dependencies(&self) -> usize {
        self.reads.reads.len()
    }
}

#[derive(Debug)]
pub struct Signal<T> {
    clock: Rc<Cell<u64>>,
    value: Rc<RefCell<T>>,
}
impl<T> Clone for Signal<T> {
    fn clone(&self) -> Self {
        Self {
            clock: self.clock.clone(),
            value: self.value.clone(),
        }
    }
}
impl<T: Default> Default for Signal<T> {
    fn default() -> Self {
        Self::new(T::default())
    }
}
impl<T> Signal<T> {
    pub fn new(value: T) -> Self {
        Self {
            clock: Rc::default(),
            value: Rc::new(RefCell::new(value)),
        }
    }
    pub fn track(&self, phase: Phase) {
        Read {
            clock: self.clock.clone(),
            version: self.clock.get(),
            phase,
        }
        .record()
    }
    pub fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        self.track(Phase::Layout);
        self.peek(f)
    }
    pub fn peek<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        f(&self.value.borrow())
    }
    pub fn revision(&self) -> u64 {
        self.clock.get()
    }
    pub(crate) fn identity(&self) -> usize {
        Rc::as_ptr(&self.clock) as usize
    }
    pub fn touch(&self) {
        self.clock.set(self.clock.get().wrapping_add(1))
    }
    pub fn replace(&self, v: T) -> T {
        let old = self.value.replace(v);
        self.touch();
        old
    }
    pub fn update<R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        let result = f(&mut self.value.borrow_mut());
        self.touch();
        result
    }
}
impl<T: Clone> Signal<T> {
    pub fn get(&self) -> T {
        self.with(Clone::clone)
    }
    pub fn read(&self, phase: Phase) -> T {
        self.track(phase);
        self.peek(Clone::clone)
    }
}
impl<T: PartialEq> Signal<T> {
    pub fn set(&self, v: T) -> bool {
        if *self.value.borrow() == v {
            return false;
        }
        self.replace(v);
        true
    }
}
impl Signal<bool> {
    pub fn toggle(&self) {
        self.update(|v| *v = !*v)
    }
}

/// Caches a derived value (including a complete component) and forwards the
/// dependencies to enclosing observers, even on a cache hit.
pub struct Memo<T> {
    inner: RefCell<(Observer, Option<T>)>,
    build: Box<dyn Fn() -> T>,
}
impl<T> Memo<T> {
    pub fn new(f: impl Fn() -> T + 'static) -> Self {
        Self {
            inner: RefCell::default(),
            build: Box::new(f),
        }
    }
    pub fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        let mut pair = self.inner.borrow_mut();
        let (scope, value) = &mut *pair;
        if value.is_none() || scope.dirty() != Phase::Clean {
            *value = Some(scope.observe(&self.build))
        } else {
            scope.subscribe()
        }
        f(value.as_ref().unwrap())
    }
    pub fn clear(&self) {
        self.inner.borrow_mut().1 = None
    }
}
impl<T: Clone> Memo<T> {
    pub fn get(&self) -> T {
        self.with(Clone::clone)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn indexes_large_views_and_retires_stale_dependencies() {
        let v: Vec<_> = (0..10000).map(Signal::new).collect();
        let mut parent = Observer::default();
        let mut child = Observer::default();
        parent.observe(|| {
            child.observe(|| {
                for item in &v {
                    item.track(Phase::Paint)
                }
                for item in v.iter().rev() {
                    item.track(Phase::Layout)
                }
            })
        });
        assert_eq!(parent.dependencies(), v.len());
        assert_eq!(child.dependencies(), v.len());
        v[99].set(2);
        assert_eq!(parent.dirty(), Phase::Layout);
        parent.observe(|| v[3].get());
        assert_eq!(parent.dependencies(), 1);
        assert_eq!(parent.dirty(), Phase::Clean);
    }
    #[test]
    fn conditional_reads_are_replaced_and_shared() {
        let enabled = Signal::new(true);
        let value = Signal::new(12);
        let compute = Cell::new(0);
        let memo = Memo::new({
            let a = enabled.clone();
            let b = value.clone();
            move || {
                compute.set(compute.get() + 1);
                if a.get() {
                    b.read(Phase::Paint)
                } else {
                    0
                }
            }
        });
        let mut first = Observer::default();
        let mut other = Observer::default();
        assert_eq!(first.observe(|| memo.get()), 12);
        assert_eq!(other.observe(|| memo.get()), 12);
        assert!(!value.set(12));
        assert_eq!(first.dirty(), Phase::Clean);
        value.set(30);
        assert_eq!(other.dirty(), Phase::Paint);
        enabled.toggle();
        assert_eq!(first.dirty(), Phase::Layout);
        assert_eq!(first.observe(|| memo.get()), 0);
        value.set(44);
        assert_eq!(first.dirty(), Phase::Clean);
        assert_eq!(first.dependencies(), 1);
    }
}
