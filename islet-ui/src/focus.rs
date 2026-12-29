//! Shared keyboard navigation for widgets, custom hit targets and lazy lists.
use crate::{Rect, Role, Scene, Transform, Viewport};
use std::ops::Range;

#[derive(Debug, Clone)]
pub(crate) struct ScrollRegion {
    pub hits: Range<usize>,
    pub local: Viewport,
    pub transform: Transform,
}
impl ScrollRegion {
    fn relative(&self, bounds: Rect) -> Rect {
        self.transform
            .inverse()
            .map(|m| m.bounds(bounds))
            .unwrap_or_default()
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum TabStep<A> {
    Focus(Option<A>),
    Reveal {
        scroll: A,
        offset: f32,
        target: A,
    },
    More {
        scroll: A,
        offset: f32,
        reverse: bool,
    },
}
impl<A: Clone + PartialEq> Scene<A> {
    /// Reveals a partly clipped control. For virtualized rows the host can
    /// first scroll the viewport, then move focus in the newly visible set.
    pub fn tab_step(&self, reverse: bool) -> TabStep<A> {
        let next = self.focus_next(reverse);
        let position = |key: &A| {
            self.hits
                .iter()
                .position(|h| &h.id == key && h.role != Role::Barrier)
        };
        let current = self.input.focus.as_ref().and_then(position);
        let target = next.as_ref().and_then(position);
        for (i, region) in self.regions.iter().enumerate().rev() {
            let v = region.local;
            if v.limit <= 0. || region.hits.is_empty() {
                continue;
            }
            let scroll = &self.scrolls[i].0;
            if let Some(at) = current.filter(|at| region.hits.contains(at)) {
                let leaving = target.is_none_or(|idx| {
                    !region.hits.contains(&idx) || if reverse { idx >= at } else { idx <= at }
                });
                if leaving {
                    let item = region.relative(self.hits[at].bounds);
                    let delta = if reverse {
                        -(v.bounds.bottom() - item.bottom()).max(v.bounds.h * 0.25)
                    } else {
                        (item.y - v.bounds.y).max(v.bounds.h * 0.25)
                    };
                    let offset = (v.offset + delta).clamp(0., v.limit);
                    if (v.offset - offset).abs() > 0.2 {
                        return TabStep::More {
                            scroll: scroll.clone(),
                            offset,
                            reverse,
                        };
                    }
                }
            }
            if let Some(idx) = target.filter(|idx| region.hits.contains(idx)) {
                let item = region.relative(self.hits[idx].bounds);
                let offset = v.reveal(item);
                if (v.offset - offset).abs() > 0.2 {
                    return TabStep::Reveal {
                        scroll: scroll.clone(),
                        offset,
                        target: self.hits[idx].id.clone(),
                    };
                }
            }
        }
        TabStep::Focus(next)
    }
    pub(crate) fn after_page(&self, scroll: &A, reverse: bool) -> Option<A> {
        let index = self.scrolls.iter().rposition(|(id, _)| id == scroll)?;
        let region = &self.regions[index];
        if let Some(focus) = &self.input.focus {
            if self.control(focus).is_some() {
                return self.focus_next(reverse);
            }
        }
        let mut items = self.hits[region.hits.clone()]
            .iter()
            .filter(|h| h.role != Role::Barrier);
        if reverse {
            items.next_back()
        } else {
            items.next()
        }
        .map(|h| h.id.clone())
    }
}
