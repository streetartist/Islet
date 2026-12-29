//! Window-edge gestures and size constraints in logical pixels.
use crate::{pt, rect, Point, Rect, Role, Scene};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResizeEdge {
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}
/// Absolute movement of a resize gesture relative to its press, independent
/// of clamping and the number of pointer events between frames.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResizeDrag {
    pub edge: ResizeEdge,
    pub start_size: Point,
    pub travel: Point,
}
impl ResizeDrag {
    /// New dimensions, plus the adjustment to apply to the current origin.
    pub fn apply(self, current: Rect, min: Point, max: Point) -> Rect {
        let initial = rect(0., 0., self.start_size.x, self.start_size.y);
        let size = self.edge.apply(initial, self.travel, min, max);
        let (dx, dy) = self.edge.axes();
        let x = if dx < 0 {
            current.right() - size.w
        } else {
            current.x
        };
        let y = if dy < 0 {
            current.bottom() - size.h
        } else {
            current.y
        };
        rect(x, y, size.w, size.h)
    }
}
impl ResizeEdge {
    pub const ALL: [Self; 8] = [
        Self::Left,
        Self::Right,
        Self::Top,
        Self::Bottom,
        Self::TopLeft,
        Self::TopRight,
        Self::BottomLeft,
        Self::BottomRight,
    ];
    fn axes(self) -> (i8, i8) {
        use ResizeEdge::*;
        match self {
            Left => (-1, 0),
            Right => (1, 0),
            Top => (0, -1),
            Bottom => (0, 1),
            TopLeft => (-1, -1),
            TopRight => (1, -1),
            BottomLeft => (-1, 1),
            BottomRight => (1, 1),
        }
    }
    /// Return a resized box, keeping the opposite edge anchored even when
    /// the size hits a limit. Negative deltas shrink right and bottom edges.
    pub fn apply(self, r: Rect, delta: Point, min: Point, max: Point) -> Rect {
        let (dx, dy) = self.axes();
        let axis = |start: f32, length: f32, amount: f32, dir: i8, lo: f32, hi: f32| {
            let limit = hi.max(1.);
            let length2 = (length + amount * (dir as f32)).clamp(lo.max(1.).min(limit), limit);
            (
                if dir < 0 {
                    start + length - length2
                } else {
                    start
                },
                length2,
            )
        };
        let (x, w) = axis(r.x, r.w, delta.x, dx, min.x, max.x);
        let (y, h) = axis(r.y, r.h, delta.y, dy, min.y, max.y);
        rect(x, y, w, h)
    }
}
impl<A: PartialEq + Clone> Scene<A> {
    /// Register the eight resize handles after painting the content. The
    /// host reports drag deltas just like any other interactive canvas.
    pub fn resize_edges(&mut self, id: impl Fn(ResizeEdge) -> A, thickness: f32) {
        let b = self.bounds;
        let v = thickness.max(1.).min(b.w.min(b.h) * 0.25);
        for edge in ResizeEdge::ALL {
            let (x, y) = edge.axes();
            let d = if x != 0 && y != 0 { v * 2.8 } else { v };
            let point = pt(
                if x > 0 { b.right() - d } else { b.x },
                if y > 0 { b.bottom() - d } else { b.y },
            );
            let area = rect(
                point.x,
                point.y,
                if x == 0 { b.w } else { d },
                if y == 0 { b.h } else { d },
            );
            self.interact(id(edge), area, 0., Role::Resize(edge), "");
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn left_and_top_hold_the_opposite_corner() {
        let r = rect(30., 80., 640., 380.);
        let mini = ResizeEdge::TopLeft.apply(r, pt(500., 400.), pt(310., 260.), pt(1800., 1100.));
        assert_eq!(mini, rect(360., 200., 310., 260.));
        let large =
            ResizeEdge::BottomRight.apply(r, pt(5000., 4000.), pt(310., 260.), pt(1800., 1100.));
        assert_eq!(large, rect(30., 80., 1800., 1100.));
    }
    #[test]
    fn pointer_handles_do_not_take_keyboard_focus() {
        let mut s = Scene::new(310., 220., Default::default());
        s.resize_edges(|edge| edge, 6.);
        assert_eq!(s.hit(pt(303., 212.)).unwrap().id, ResizeEdge::BottomRight);
        assert_eq!(s.hit(pt(1., 100.)).unwrap().id, ResizeEdge::Left);
        assert!(s.hit(pt(130., 80.)).is_none());
        assert!(s.focus_next(false).is_none());
    }
}
