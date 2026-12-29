//! Keyed local state lives with a layout node. Reordering does not reset it,
//! and removing the node drops its effects, without a global component tree.
use crate::{timeline::hash, Rect, Signal, Theme};
use std::{
    any::{Any, TypeId},
    collections::HashMap,
    hash::Hash,
};

struct Lifetime {
    cleanup: Option<Box<dyn FnOnce()>>,
}
impl Drop for Lifetime {
    fn drop(&mut self) {
        if let Some(stop) = self.cleanup.take() {
            stop()
        }
    }
}
struct Entry {
    value: Box<dyn Any>,
    seen: u64,
}
#[derive(Default)]
pub(crate) struct Store {
    items: HashMap<(u64, TypeId), Entry>,
    bounds: Option<Rect>,
    version: u64,
}
impl Store {
    pub(crate) fn enter<'s>(
        &'s mut self,
        id: u64,
        theme: &'s Theme,
        constraints: Constraints,
    ) -> Scope<'s> {
        self.version = self.version.wrapping_add(1);
        Scope {
            id,
            theme,
            store: self,
            constraints,
        }
    }
    pub(crate) fn end(&mut self) {
        let version = self.version;
        self.items.retain(|_, v| v.seen == version)
    }
    pub(crate) fn arranged(&mut self, b: Rect) {
        self.bounds = Some(b)
    }
}
/// Current root constraints in logical pixels. An absent dimension is
/// measured intrinsically rather than imposed by the containing surface.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Constraints {
    pub width: Option<f32>,
    pub height: Option<f32>,
}
/// The same key may be used for different types. Slots are named, so a
/// conditional branch cannot accidentally consume the next component's state.
pub struct Scope<'s> {
    id: u64,
    theme: &'s Theme,
    store: &'s mut Store,
    constraints: Constraints,
}
impl Scope<'_> {
    pub fn id(&self) -> u64 {
        self.id
    }
    pub fn theme(&self) -> &Theme {
        self.theme
    }
    pub fn constraints(&self) -> Constraints {
        self.constraints
    }
    pub fn below(&self, width: f32) -> bool {
        self.constraints.width.is_some_and(|w| w < width)
    }
    pub fn previous_bounds(&self) -> Option<Rect> {
        self.store.bounds
    }
    pub fn first_mount(&self) -> bool {
        self.store.version == 1
    }
    pub fn remember<T: 'static>(&mut self, key: impl Hash, init: impl FnOnce() -> T) -> &mut T {
        let v = self
            .store
            .items
            .entry((hash(key), TypeId::of::<T>()))
            .or_insert_with(|| Entry {
                value: Box::new(init()),
                seen: self.store.version,
            });
        v.seen = self.store.version;
        v.value.downcast_mut::<T>().expect("typed component key")
    }
    pub fn state<T: 'static>(&mut self, key: impl Hash, init: impl FnOnce() -> T) -> Signal<T> {
        self.remember(key, || Signal::new(init())).clone()
    }
    /// Runs setup on mount and on dependency change. Cleanup is called before
    /// replacement, when this effect disappears, or on unmount.
    pub fn effect<D: PartialEq + 'static>(
        &mut self,
        key: impl Hash,
        deps: D,
        start: impl FnOnce() -> Box<dyn FnOnce()>,
    ) {
        let slot = self.remember::<Option<(D, Lifetime)>>(key, || None);
        if slot.as_ref().is_none_or(|(old, _)| old != &deps) {
            drop(slot.take());
            *slot = Some((
                deps,
                Lifetime {
                    cleanup: Some(start()),
                },
            ))
        }
    }
    pub fn animation_id(&self, key: impl Hash) -> u64 {
        hash((self.id, key))
    }
}
