//! Small, allocation-free change sets. Rectangles are in window space.
use crate::{Paint, Rect, Scene};

const LIMIT: usize = 6;
fn area(b: Rect) -> f32 {
    b.w.max(0.) * b.h.max(0.)
}

/// A bounded set of dirty rectangles. Backends that can only submit one
/// region can request the conservative enclosing box with `bounds()`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Damage {
    rects: [Rect; LIMIT],
    len: usize,
}
impl Damage {
    pub fn full(bounds: Rect) -> Self {
        let mut d = Self::default();
        d.add(bounds);
        d
    }
    pub fn regions(&self) -> &[Rect] {
        &self.rects[..self.len]
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
    pub fn bounds(&self) -> Option<Rect> {
        self.regions().iter().copied().reduce(Rect::union)
    }
    pub fn area(&self) -> f32 {
        self.regions().iter().map(|r| area(*r)).sum()
    }
    fn add(&mut self, mut b: Rect) {
        if b.empty() {
            return;
        }
        let mut i = 0;
        while i < self.len {
            let old = self.rects[i];
            let both = old.union(b);
            if !old.inset(-1.).clip(b).empty() || area(both) <= (area(old) + area(b)) * 1.1 + 512. {
                b = both;
                self.len -= 1;
                self.rects[i] = self.rects[self.len];
                i = 0;
            } else {
                i += 1;
            }
        }
        if self.len == LIMIT {
            // Bound cost for highly fragmented paint. Keep existing large
            // gaps when one of the remaining pairs is almost adjacent.
            let mut best = (f32::INFINITY, 0);
            for (i, &other) in self.regions().iter().enumerate() {
                let cost = area(other.union(b)) - area(other);
                if cost < best.0 {
                    best = (cost, i)
                }
            }
            self.len -= 1;
            b = b.union(self.rects[best.1]);
            self.rects[best.1] = self.rects[self.len];
            self.add(b);
            return;
        }
        self.rects[self.len] = b;
        self.len += 1;
    }
    fn optimize(&mut self, layers: &[crate::Layer]) {
        if self.len < 2 {
            return;
        }
        let all = self.bounds().unwrap();
        let savings = area(all) - self.area();
        // Splitting tiny draws or rendering the same procedural material
        // several times is more expensive than one contiguous submission.
        let merge = savings < 4096. * (self.len - 1) as f32
            || savings < area(all) * 0.22
            || layers
                .iter()
                .filter(|l| matches!(l.paint, Paint::Shader(_)))
                .any(|layer| {
                    let r = layer.extent();
                    self.regions()
                        .iter()
                        .filter(|b| !b.clip(r).empty())
                        .nth(1)
                        .is_some()
                });
        if merge {
            *self = Self::full(all);
        }
    }
}
impl<A> Scene<A> {
    /// Includes the previous and current extents of changed ink. Common
    /// prefixes and suffixes are skipped, including insertions and removals.
    pub fn changes(&self, previous: &Self) -> Damage {
        if self.bounds != previous.bounds {
            return Damage::full(self.bounds);
        }
        let (a, b) = (&self.layers, &previous.layers);
        let first = a.iter().zip(b).take_while(|(x, y)| x == y).count();
        if first == a.len() && first == b.len() {
            return Damage::default();
        }
        let (a, b) = (&a[first..], &b[first..]);
        let suffix = a
            .iter()
            .rev()
            .zip(b.iter().rev())
            .take_while(|(x, y)| x == y)
            .count();
        let (a, b) = (&a[..a.len() - suffix], &b[..b.len() - suffix]);
        let mut damage = Damage::default();
        for i in 0..a.len().max(b.len()) {
            if a.get(i) == b.get(i) {
                continue;
            }
            if let Some(v) = a.get(i) {
                damage.add(v.extent());
            }
            if let Some(v) = b.get(i) {
                damage.add(v.extent());
            }
            if damage.len == 1 && damage.rects[0] == self.bounds {
                break;
            }
        }
        damage.optimize(&self.layers);
        damage
    }
    pub fn damage(&self, previous: &Self) -> Option<Rect> {
        self.changes(previous).bounds()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::*;
    #[test]
    fn distant_damage_stays_separate_and_removals_invalidate_the_old_extents() {
        let mut old = Scene::<()>::new(1600., 900., Default::default());
        old.fill(old.bounds, 15., rgb(0x333333));
        old.dot(41., 51., 10., rgb(0));
        let mut next = old.clone();
        next.layers.pop();
        next.dot(1450., 810., 11., rgb(1));
        let d = next.changes(&old);
        assert_eq!(d.regions().len(), 2);
        assert!(d.area() < 1300.);
        assert!(d.regions().iter().any(|b| b.contains(pt(41., 51.))));
        assert!(d.regions().iter().any(|b| b.contains(pt(1450., 810.))));
        assert!(next.changes(&next).is_empty());
    }
    #[test]
    fn merging_never_loses_pixels_or_returns_overlapping_regions() {
        let mut d = Damage::default();
        let mut all = vec![];
        for i in 1..200 {
            let b = rect(
                (i * 101 % 1420) as f32,
                (i * 113 % 771) as f32,
                (i * 31 % 83 + 1) as f32,
                (i * 23 % 35 + 1) as f32,
            );
            d.add(b);
            all.push(b);
            assert!(d.regions().len() <= LIMIT);
            for b in &all {
                assert!(d.regions().iter().any(|r| r.clip(*b) == *b))
            }
            for (j, r) in d.regions().iter().enumerate() {
                assert!(d.regions()[..j].iter().all(|q| r.clip(*q).empty()))
            }
        }
    }
}
