//! SVG path data, arc-length parametrization and shape interpolation.
use crate::{pt, rect, Interpolate, Path, PathOp, Point, Rect, Transform};
use kurbo::{BezPath, ParamCurve, ParamCurveArclen, ParamCurveNearest, PathEl, PathSeg, Shape};
fn kp(v: Point) -> kurbo::Point {
    kurbo::Point::new(v.x as f64, v.y as f64)
}
fn p(v: kurbo::Point) -> Point {
    pt(v.x as f32, v.y as f32)
}
impl Path {
    pub fn svg(data: &str) -> Result<Self, kurbo::SvgParseError> {
        let path = BezPath::from_svg(data)?;
        Ok(Self::from_kurbo(&path))
    }
    pub fn from_kurbo(path: &BezPath) -> Self {
        Self(
            path.elements()
                .iter()
                .map(|e| match *e {
                    PathEl::MoveTo(v) => PathOp::Move(p(v)),
                    PathEl::LineTo(v) => PathOp::Line(p(v)),
                    PathEl::QuadTo(a, b) => PathOp::Quad(p(a), p(b)),
                    PathEl::CurveTo(a, b, c) => PathOp::Cubic(p(a), p(b), p(c)),
                    PathEl::ClosePath => PathOp::Close,
                })
                .collect(),
        )
    }
    pub fn transformed(&self, t: Transform) -> Self {
        let convert = |op: &PathOp| match *op {
            PathOp::Move(a) => PathOp::Move(t.point(a)),
            PathOp::Line(a) => PathOp::Line(t.point(a)),
            PathOp::Quad(a, b) => PathOp::Quad(t.point(a), t.point(b)),
            PathOp::Cubic(a, b, c) => PathOp::Cubic(t.point(a), t.point(b), t.point(c)),
            PathOp::Close => PathOp::Close,
        };
        Self(self.0.iter().map(convert).collect())
    }
    /// Map the tight bounding box to a destination, scaling each axis independently.
    pub fn fit(&self, dest: Rect) -> Self {
        let b = self.bounds();
        let sx = if b.w > 0. { dest.w / b.w } else { 1. };
        let sy = if b.h > 0. { dest.h / b.h } else { 1. };
        self.transformed(
            Transform::translate(dest.cx() - b.cx() * sx, dest.cy() - b.cy() * sy)
                .child(Transform::scale(sx, sy)),
        )
    }
    /// Convert a dashed, capped or joined stroke to filled geometry.
    pub fn stroke_outline(&self, style: &kurbo::Stroke, tolerance: f64) -> Self {
        Self::from_kurbo(&kurbo::stroke(
            self.to_kurbo(),
            style,
            &kurbo::StrokeOpts::default(),
            tolerance.max(1e-6),
        ))
    }
    pub fn to_kurbo(&self) -> BezPath {
        let mut path = BezPath::new();
        for op in &self.0 {
            match *op {
                PathOp::Move(v) => path.move_to(kp(v)),
                PathOp::Line(v) => path.line_to(kp(v)),
                PathOp::Quad(a, b) => path.quad_to(kp(a), kp(b)),
                PathOp::Cubic(a, b, c) => path.curve_to(kp(a), kp(b), kp(c)),
                PathOp::Close => path.close_path(),
            }
        }
        path
    }
    pub fn bounds(&self) -> Rect {
        let b = self.to_kurbo().bounding_box();
        rect(
            b.x0 as f32,
            b.y0 as f32,
            b.width() as f32,
            b.height() as f32,
        )
    }
    pub fn contains(&self, point: Point) -> bool {
        self.to_kurbo().contains(kp(point))
    }
    pub fn measure(&self) -> MeasuredPath {
        MeasuredPath::new(self)
    }
    /// Morph compatible vector shapes, rejecting mismatched topology.
    pub fn morph(&self, other: &Self, t: f32) -> Option<Self> {
        if self.0.len() != other.0.len() {
            return None;
        }
        let mut path = Vec::with_capacity(self.0.len());
        for (a, b) in self.0.iter().zip(&other.0) {
            use PathOp::*;
            path.push(match (a, b) {
                (Move(a), Move(b)) => Move(a.interpolate(b, t)),
                (Line(a), Line(b)) => Line(a.interpolate(b, t)),
                (Quad(a, b), Quad(c, d)) => Quad(a.interpolate(c, t), b.interpolate(d, t)),
                (Cubic(a, b, c), Cubic(d, e, f)) => Cubic(
                    a.interpolate(d, t),
                    b.interpolate(e, t),
                    c.interpolate(f, t),
                ),
                (Close, Close) => Close,
                _ => return None,
            })
        }
        Some(Self(path))
    }
}
#[derive(Clone)]
pub struct MeasuredPath {
    segments: Vec<(f64, f64, PathSeg)>,
    length: f64,
}
impl MeasuredPath {
    pub fn new(path: &Path) -> Self {
        let mut length = 0.;
        let segments = path
            .to_kurbo()
            .segments()
            .filter_map(|s| {
                let start = length;
                length += s.arclen(0.001);
                (length > start).then_some((start, length, s))
            })
            .collect();
        Self { segments, length }
    }
    pub fn length(&self) -> f32 {
        self.length as f32
    }
    fn locate(&self, t: f32) -> Option<(&PathSeg, f64)> {
        if !t.is_finite() {
            return None;
        }
        let d = self.length * t.clamp(0., 1.) as f64;
        let i = self.segments.partition_point(|(_, end, _)| *end < d);
        let (start, _, s) = self.segments.get(i)?;
        Some((s, s.inv_arclen(d - start, 0.001)))
    }
    pub fn sample(&self, t: f32) -> Point {
        self.locate(t)
            .map_or(Point::default(), |(s, u)| p(s.eval(u)))
    }
    /// Position and angle in radians, both at the same fraction of arc length.
    pub fn pose(&self, t: f32) -> Option<(Point, f32)> {
        let (s, u) = self.locate(t)?;
        let v = s.eval((u + 1e-5).min(1.)) - s.eval((u - 1e-5).max(0.));
        Some((p(s.eval(u)), v.y.atan2(v.x) as f32))
    }
    /// Closest position as a fraction of the total length, and its distance in DIPs.
    pub fn nearest(&self, query: Point) -> Option<(f32, f32)> {
        let (start, s, n) = self
            .segments
            .iter()
            .map(|(start, _, s)| (*start, s, s.nearest(kp(query), 0.001)))
            .min_by(|a, b| a.2.distance_sq.total_cmp(&b.2.distance_sq))?;
        let d = start + s.subsegment(0.0..n.t).arclen(0.001);
        Some((
            (d / self.length).clamp(0., 1.) as f32,
            n.distance_sq.sqrt() as f32,
        ))
    }
    pub fn trim(&self, from: f32, to: f32) -> Path {
        let a = self.length * from.clamp(0., 1.) as f64;
        let b = self.length * to.clamp(0., 1.) as f64;
        let mut result = Path::default();
        let mut last = None;
        if b <= a {
            return result;
        }
        for (lo, hi, s) in &self.segments {
            if *hi <= a {
                continue;
            }
            if *lo >= b {
                break;
            }
            let t0 = if *lo >= a {
                0.
            } else {
                s.inv_arclen(a - lo, 0.001)
            };
            let t1 = if *hi <= b {
                1.
            } else {
                s.inv_arclen(b - lo, 0.001)
            };
            let seg = s.subsegment(t0..t1);
            if last != Some(p(seg.start())) {
                result.0.push(PathOp::Move(p(seg.start())))
            }
            last = Some(p(seg.end()));
            result.0.push(match seg {
                PathSeg::Line(l) => PathOp::Line(p(l.p1)),
                PathSeg::Quad(l) => PathOp::Quad(p(l.p1), p(l.p2)),
                PathSeg::Cubic(l) => PathOp::Cubic(p(l.p1), p(l.p2), p(l.p3)),
            });
        }
        result
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn trim_and_position_agree() {
        let p = Path::svg("M0 0 L 50 0 Q 100 0 100 50").unwrap();
        let arc = p.measure();
        let half = arc.trim(0., 0.5);
        assert!((half.measure().length() - arc.length() * 0.5).abs() < 0.01);
        assert!((half.measure().sample(1.).x - arc.sample(0.5).x).abs() < 0.01);
        assert!(p.morph(&Path::at(0., 0.), 0.1).is_none());
    }
}
