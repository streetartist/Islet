//! Independent of the renderer. All layout and hit testing is in logical pixels.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}
pub const fn pt(x: f32, y: f32) -> Point {
    Point { x, y }
}

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
pub const fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}
impl Rect {
    pub fn right(self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(self) -> f32 {
        self.y + self.h
    }
    pub fn cx(self) -> f32 {
        self.x + self.w * 0.5
    }
    pub fn cy(self) -> f32 {
        self.y + self.h * 0.5
    }
    pub fn empty(self) -> bool {
        !(self.w > 0. && self.h > 0.)
    }
    pub fn contains(self, p: Point) -> bool {
        p.x >= self.x && p.x < self.right() && p.y >= self.y && p.y < self.bottom()
    }
    pub fn inside_rounded(self, p: Point, r: f32) -> bool {
        if !self.contains(p) {
            return false;
        }
        let r = r.max(0.).min(self.w.min(self.h) * 0.5);
        let dx = ((self.cx() - p.x).abs() - self.w * 0.5 + r).max(0.);
        let dy = ((self.cy() - p.y).abs() - self.h * 0.5 + r).max(0.);
        dx * dx + dy * dy <= r * r
    }
    pub fn clip(self, b: Self) -> Self {
        let x = self.x.max(b.x);
        let y = self.y.max(b.y);
        rect(
            x,
            y,
            (self.right().min(b.right()) - x).max(0.),
            (self.bottom().min(b.bottom()) - y).max(0.),
        )
    }
    pub fn union(self, b: Self) -> Self {
        if self.empty() {
            return b;
        }
        if b.empty() {
            return self;
        }
        let x = self.x.min(b.x);
        let y = self.y.min(b.y);
        rect(
            x,
            y,
            self.right().max(b.right()) - x,
            self.bottom().max(b.bottom()) - y,
        )
    }
    pub fn pad(self, x: f32, y: f32) -> Self {
        rect(
            self.x + x,
            self.y + y,
            (self.w - x * 2.).max(0.),
            (self.h - y * 2.).max(0.),
        )
    }
    pub fn inset(self, n: f32) -> Self {
        self.pad(n, n)
    }
    pub fn offset(self, x: f32, y: f32) -> Self {
        rect(self.x + x, self.y + y, self.w, self.h)
    }
    pub fn center(self, w: f32, h: f32) -> Self {
        rect(self.cx() - w * 0.5, self.cy() - h * 0.5, w, h)
    }
    pub fn row<const N: usize>(self, gap: f32, tracks: [Track; N]) -> [Self; N] {
        self.split(gap, tracks, true)
    }
    pub fn column<const N: usize>(self, gap: f32, tracks: [Track; N]) -> [Self; N] {
        self.split(gap, tracks, false)
    }
    fn split<const N: usize>(self, gap: f32, tracks: [Track; N], row: bool) -> [Self; N] {
        let available = if row { self.w } else { self.h };
        let gap = gap
            .max(0.)
            .min(available.max(0.) / N.saturating_sub(1).max(1) as f32);
        let budget = (available - gap * N.saturating_sub(1) as f32).max(0.);
        let (mut fixed, mut weight) = (0.0f32, 0.0f32);
        for t in tracks {
            match t {
                Track::Px(n) => fixed += n.max(0.),
                Track::Flex(n) => weight += n.max(0.),
            }
        }
        let mut cursor = 0.;
        tracks.map(|t| {
            let n = match t {
                Track::Px(n) => n.max(0.) * (budget / fixed.max(f32::EPSILON)).min(1.),
                Track::Flex(n) => (budget - fixed).max(0.) * n.max(0.) / weight.max(f32::EPSILON),
            };
            let slot = if row {
                rect(self.x + cursor, self.y, n, self.h)
            } else {
                rect(self.x, self.y + cursor, self.w, n)
            };
            cursor += n + gap;
            slot
        })
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Track {
    Px(f32),
    Flex(f32),
}
pub use Track::*;

/// Only visit intersecting rows. `first_y` can be above the viewport.
#[derive(Debug, Clone, Copy)]
pub struct Viewport {
    pub bounds: Rect,
    pub offset: f32,
    pub limit: f32,
}
impl Viewport {
    pub fn new(bounds: Rect, offset: f32, height: f32) -> Self {
        let limit = (height - bounds.h).max(0.);
        Self {
            bounds,
            offset: offset.clamp(0., limit),
            limit,
        }
    }
    pub fn rows(self, count: usize, height: f32) -> impl Iterator<Item = (usize, Rect)> {
        let h = height.max(0.1);
        let first = (self.offset / h).floor() as usize;
        let end = (((self.offset + self.bounds.h) / h).ceil() as usize).min(count);
        (first..end).map(move |idx| {
            (
                idx,
                rect(
                    self.bounds.x,
                    self.bounds.y + idx as f32 * h - self.offset,
                    self.bounds.w,
                    h,
                ),
            )
        })
    }
    pub fn thumb(self) -> Option<Rect> {
        if self.limit <= 0. || self.bounds.h <= 0. {
            return None;
        }
        let h = self.bounds.h;
        let len = (h * h / (self.limit + h)).max(22.).min(h);
        Some(rect(
            self.bounds.right() - 4.,
            self.bounds.y + (h - len) * self.offset / self.limit,
            3.,
            len,
        ))
    }
    pub fn reveal(self, item: Rect) -> f32 {
        let d = if item.y < self.bounds.y {
            item.y - self.bounds.y
        } else {
            (item.bottom() - self.bounds.bottom()).max(0.)
        };
        (self.offset + d).clamp(0., self.limit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tracks_never_overflow() {
        let [a, b, c] = rect(0., 0., 300., 34.).row(10., [Px(20.), Flex(1.), Flex(3.)]);
        assert_eq!((a.w, b.w, c.w, c.right()), (20., 65., 195., 300.));
        let [_, b] = rect(0., 0., 20., 20.).column(4., [Px(20.), Px(30.)]);
        assert_eq!(b.bottom(), 20.);
    }
    #[test]
    fn ten_thousand_rows_only_layout_visible_items() {
        let v = Viewport::new(rect(0., 0., 320., 300.), 25215., 300000.);
        assert_eq!(v.rows(10000, 30.).count(), 11);
        assert_eq!(
            v.rows(10000, 30.).next().unwrap(),
            (840, rect(0., -15., 320., 30.))
        );
        assert_eq!(v.reveal(rect(0., 290., 320., 30.)), 25235.);
    }
}
