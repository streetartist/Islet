//! Virtual columns and stable scroll anchors. Fixed rows need no per-item
//! storage. For variable rows a Fenwick tree stores cumulative heights;
//! finding a row and correcting a measured height both cost O(log n).
use crate::{canvas, column, pt, Element, LayoutStats, LayoutTree, Rect};
use std::{collections::HashMap, hash::Hash, ops::Range};

#[derive(Clone, Debug, PartialEq)]
pub struct AnchorRow<K> {
    pub key: K,
    pub offset: f32,
    index: usize,
}
pub struct RowHeights<K> {
    rows: Vec<(K, f32)>,
    index: HashMap<K, usize>,
    prefix: Vec<f64>,
    estimate: f32,
}
fn valid_height(x: f32) -> f32 {
    if x.is_finite() {
        x.max(0.25)
    } else {
        1.
    }
}
impl<K: Clone + Hash + Eq> RowHeights<K> {
    pub fn new(keys: impl IntoIterator<Item = K>, estimate: f32) -> Self {
        let mut v = Self {
            rows: Vec::new(),
            index: HashMap::new(),
            prefix: vec![0.],
            estimate: valid_height(estimate),
        };
        v.replace(keys);
        v
    }
    pub fn len(&self) -> usize {
        self.rows.len()
    }
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
    pub fn key(&self, i: usize) -> Option<&K> {
        self.rows.get(i).map(|row| &row.0)
    }
    pub fn height(&self, i: usize) -> f32 {
        self.rows.get(i).map_or(0., |v| v.1)
    }
    /// Reorder, insert or remove rows and preserve the last measurement of
    /// surviving keys. Duplicate keys are ignored after the first occurrence.
    pub fn replace(&mut self, keys: impl IntoIterator<Item = K>) {
        let mut next = Vec::new();
        let mut map = HashMap::new();
        for key in keys {
            if map.contains_key(&key) {
                continue;
            }
            let h = self
                .index
                .get(&key)
                .map_or(self.estimate, |i| self.rows[*i].1);
            map.insert(key.clone(), next.len());
            next.push((key, h));
        }
        self.index = map;
        self.rows = next;
        self.prefix.clear();
        self.prefix.resize(self.len() + 1, 0.);
        for i in 1..self.prefix.len() {
            self.prefix[i] += self.rows[i - 1].1 as f64;
            let next = i + (i & i.wrapping_neg());
            if next < self.prefix.len() {
                self.prefix[next] += self.prefix[i]
            }
        }
    }
    pub fn measure(&mut self, i: usize, height: f32) -> bool {
        let Some((_, old)) = self.rows.get_mut(i) else {
            return false;
        };
        let h = valid_height(height);
        if *old == h {
            return false;
        }
        let d = h as f64 - *old as f64;
        *old = h;
        let mut slot = i + 1;
        while slot < self.prefix.len() {
            self.prefix[slot] += d;
            slot += slot & slot.wrapping_neg();
        }
        true
    }
    pub fn top(&self, i: usize) -> f32 {
        let mut n = i.min(self.len());
        let mut sum = 0.;
        while n > 0 {
            sum += self.prefix[n];
            n &= n - 1
        }
        sum as f32
    }
    pub fn total(&self) -> f32 {
        self.top(self.len())
    }
    /// At or below the end, returns the sentinel len().
    pub fn at(&self, y: f32) -> usize {
        let mut bit = self.len().next_power_of_two();
        let (mut n, mut sum) = (0usize, 0.);
        let goal = y.max(0.) as f64;
        while bit > 0 {
            let j = n + bit;
            if j < self.prefix.len() && sum + self.prefix[j] <= goal {
                sum += self.prefix[j];
                n = j
            }
            bit >>= 1;
        }
        n
    }
    pub fn visible(&self, offset: f32, height: f32, overscan: usize) -> Range<usize> {
        let n = self.len();
        if height <= 0. || offset >= self.total() || offset + height <= 0. {
            return 0..0;
        }
        let start = self.at(offset);
        let end = self.at(offset + height);
        let take = end + usize::from(self.top(end) < offset + height);
        start.saturating_sub(overscan)..take.saturating_add(overscan).min(n)
    }
    pub fn anchor(&self, scroll: f32) -> Option<AnchorRow<K>> {
        let i = self.at(scroll).min(self.len().saturating_sub(1));
        Some(AnchorRow {
            key: self.key(i)?.clone(),
            offset: scroll - self.top(i),
            index: i,
        })
    }
    pub fn restore(&self, anchor: &AnchorRow<K>, view_height: f32) -> f32 {
        let i = self
            .index
            .get(&anchor.key)
            .copied()
            .unwrap_or(anchor.index.min(self.len().saturating_sub(1)));
        let pos = self.top(i) + anchor.offset.clamp(0., self.height(i));
        pos.clamp(0., (self.total() - view_height).max(0.))
    }
    pub fn preserve(&mut self, scroll: &mut f32, view_height: f32, change: impl FnOnce(&mut Self)) {
        let anchor = self.anchor(*scroll);
        change(self);
        *scroll = anchor.as_ref().map_or(0., |a| self.restore(a, view_height))
    }
}

/// Keep one list per surface. Its items are ordinary elements: theme,
/// fields, images, semantics, custom drawing and hit testing are shared.
#[derive(Clone)]
pub struct VirtualList {
    layout: std::rc::Rc<LayoutTree>,
    overscan: usize,
    identity: u64,
}
impl Default for VirtualList {
    fn default() -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self {
            layout: std::rc::Rc::new(LayoutTree::new()),
            overscan: 0,
            identity: NEXT.fetch_add(1, Ordering::Relaxed),
        }
    }
}
impl VirtualList {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn overscan(mut self, n: usize) -> Self {
        self.overscan = n;
        self
    }
    pub fn stats(&self) -> LayoutStats {
        self.layout.stats()
    }
    pub fn clear(&self) {
        self.layout.clear()
    }
    pub fn fixed<'a, 'row: 'a, A: Clone + PartialEq + 'row>(
        &self,
        n: usize,
        height: f32,
        build: impl Fn(usize) -> Element<'row, A> + 'a,
    ) -> Element<'a, A> {
        let h = valid_height(height);
        let overscan = self.overscan;
        self.content(
            h * n as f32,
            move |y, visible| {
                let from = ((y / h).floor() as usize).saturating_sub(overscan).min(n);
                let until = (((y + visible) / h).ceil() as usize)
                    .saturating_add(overscan)
                    .min(n);
                (from..until, from as f32 * h)
            },
            move |i| build(i).default_key(i).height(h),
        )
    }
    pub fn indexed<'a, 'row: 'a, A: Clone + PartialEq + 'row, K: Clone + Eq + Hash + 'a>(
        &self,
        index: &'a RowHeights<K>,
        build: impl Fn(usize, &K) -> Element<'row, A> + 'a,
    ) -> Element<'a, A> {
        let overscan = self.overscan;
        self.content(
            index.total(),
            move |y, h| {
                let part = index.visible(y, h, overscan);
                let top = index.top(part.start);
                (part, top)
            },
            move |i| {
                let key = index.key(i).unwrap();
                build(i, key).default_key(key).height(index.height(i))
            },
        )
    }
    fn content<'a, 'row: 'a, A: Clone + PartialEq + 'row>(
        &self,
        height: f32,
        range: impl Fn(f32, f32) -> (Range<usize>, f32) + 'a,
        build: impl Fn(usize) -> Element<'row, A> + 'a,
    ) -> Element<'a, A> {
        let (layout, identity) = (self.layout.clone(), self.identity);
        canvas(move |s: &mut crate::Scene<A>, r: Rect, _| {
            let clip = s.clip_bounds().clip(r);
            if clip.empty() {
                return;
            }
            let (visible, y) = range(clip.y - r.y, clip.h);
            let root = column()
                .theme(s.theme())
                .ink(s.ink())
                .key(("islet-list", identity))
                .children(visible.map(&build));
            let rows = layout.at_width(root, r.w);
            s.clipped(r, |s| rows.draw(s, pt(r.x, r.y + y)));
        })
        .height(height)
        .named("List")
    }
}
