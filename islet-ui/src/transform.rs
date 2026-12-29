//! Affine transforms in logical pixels. The display list and hit tree share
//! this exact transform, including nested canvas and animated subtrees.
use crate::{pt, rect, Point, Rect};
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct Transform {
    pub xx: f32,
    pub xy: f32,
    pub yx: f32,
    pub yy: f32,
    pub dx: f32,
    pub dy: f32,
}
impl Default for Transform {
    fn default() -> Self {
        Self::IDENTITY
    }
}
impl Transform {
    pub const IDENTITY: Self = Self {
        xx: 1.,
        xy: 0.,
        yx: 0.,
        yy: 1.,
        dx: 0.,
        dy: 0.,
    };
    pub fn translate(x: f32, y: f32) -> Self {
        Self {
            dx: x,
            dy: y,
            ..Self::IDENTITY
        }
    }
    pub fn scale(x: f32, y: f32) -> Self {
        Self {
            xx: x,
            yy: y,
            ..Self::IDENTITY
        }
    }
    pub fn rotate(radians: f32) -> Self {
        let (s, c) = radians.sin_cos();
        Self {
            xx: c,
            xy: s,
            yx: -s,
            yy: c,
            ..Self::IDENTITY
        }
    }
    pub fn around(self, p: Point) -> Self {
        Self::translate(p.x, p.y)
            .child(self)
            .child(Self::translate(-p.x, -p.y))
    }
    pub fn child(self, t: Self) -> Self {
        let o = self.point(pt(t.dx, t.dy));
        Self {
            xx: self.xx * t.xx + self.yx * t.xy,
            xy: self.xy * t.xx + self.yy * t.xy,
            yx: self.xx * t.yx + self.yx * t.yy,
            yy: self.xy * t.yx + self.yy * t.yy,
            dx: o.x,
            dy: o.y,
        }
    }
    pub fn inverse(self) -> Option<Self> {
        let det = self.xx * self.yy - self.xy * self.yx;
        if !det.is_finite() || det.abs() < 1e-7 {
            return None;
        }
        let m = Self {
            xx: self.yy / det,
            xy: -self.xy / det,
            yx: -self.yx / det,
            yy: self.xx / det,
            ..Self::IDENTITY
        };
        Some(m.child(Self::translate(-self.dx, -self.dy)))
    }
    pub fn point(self, p: Point) -> Point {
        pt(
            self.xx * p.x + self.yx * p.y + self.dx,
            self.xy * p.x + self.yy * p.y + self.dy,
        )
    }
    pub fn bounds(self, r: Rect) -> Rect {
        if self == Self::IDENTITY {
            return r;
        }
        let p = self.point(pt(r.cx(), r.cy()));
        let w = r.w * self.xx.abs() + r.h * self.yx.abs();
        let h = r.h * self.yy.abs() + r.w * self.xy.abs();
        rect(p.x - w * 0.5, p.y - h * 0.5, w, h)
    }
}
