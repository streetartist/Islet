//! The same vector silhouette can drive drawing, pointer hit testing and
//! line wrapping. Geometry preparation happens once, in source coordinates.
use crate::{pt, Path, Point, Rect, Response, Role, Scene};
use kurbo::{PathEl, Shape};
use std::sync::Arc;

/// Horizontal envelope of a filled shape. All subpaths in a band are
/// grouped into one interval. Interior holes therefore keep text out too.
#[derive(Clone, Debug)]
pub struct Silhouette(Arc<[(f32, f32)]>);
impl PartialEq for Silhouette {
    fn eq(&self, rhs: &Self) -> bool {
        Arc::ptr_eq(&self.0, &rhs.0) || self.0 == rhs.0
    }
}
impl Silhouette {
    pub fn from_path(path: &Path) -> Option<Self> {
        const N: usize = 512;
        let source = path.to_kurbo();
        let b = source.bounding_box();
        if !(b.width() > 0. && b.height() > 0. && b.width().is_finite() && b.height().is_finite()) {
            return None;
        }
        let mut bands = [(1.0_f32, 0.0_f32); N];
        let scale = |p: kurbo::Point| {
            pt(
                ((p.x - b.x0) / b.width()) as f32,
                ((p.y - b.y0) / b.height()) as f32 * N as f32,
            )
        };
        let edge = |mut a: Point, mut b: Point, bands: &mut [(f32, f32); N]| {
            if a.y > b.y {
                std::mem::swap(&mut a, &mut b)
            }
            let from = (a.y.floor() as usize).min(N - 1);
            let to = (b.y.floor() as usize).min(N - 1);
            let delta = b.y - a.y;
            let interpolate = |y: f32| a.x + (b.x - a.x) * ((y - a.y) / delta).clamp(0., 1.);
            for (j, band) in bands[from..=to].iter_mut().enumerate() {
                let y = (from + j) as f32;
                let (lo, hi) = if delta <= 0.0001 {
                    (a.x, b.x)
                } else {
                    (interpolate(y), interpolate(y + 1.))
                };
                band.0 = band.0.min(lo.min(hi));
                band.1 = band.1.max(lo.max(hi));
            }
        };
        let mut last = None;
        let mut start = None;
        let tolerance = (b.width().min(b.height()) / 2048.).max(1e-6);
        kurbo::flatten(source, tolerance, |e| match e {
            PathEl::MoveTo(p) => {
                if let (Some(a), Some(first)) = (last, start) {
                    edge(a, first, &mut bands)
                }
                start = Some(scale(p));
                last = start;
            }
            PathEl::LineTo(p) => {
                let v = scale(p);
                if let Some(a) = last {
                    edge(a, v, &mut bands)
                }
                last = Some(v);
            }
            PathEl::ClosePath => {
                if let (Some(a), Some(b)) = (last, start) {
                    edge(a, b, &mut bands)
                }
                last = start;
            }
            _ => {}
        });
        if let (Some(a), Some(b)) = (last, start) {
            edge(a, b, &mut bands)
        }
        Some(Self(Arc::from(bands)))
    }
    pub fn interval(&self, area: Rect, top: f32, bottom: f32, gap: f32) -> Option<(f32, f32)> {
        let gap = gap.max(0.);
        if top > bottom || area.empty() || top >= area.bottom() + gap || bottom <= area.y - gap {
            return None;
        }
        let n = self.0.len();
        let band = |y: f32| (((y - area.y) / area.h * n as f32).floor() as usize).min(n - 1);
        let (from, to) = (band(top - gap), band(bottom + gap));
        let mut left = 1.0_f32;
        let mut right = 0.0_f32;
        for (a, b) in self.0.get(from..=to)? {
            left = left.min(*a);
            right = right.max(*b)
        }
        (left <= right).then_some((area.x + area.w * left - gap, area.x + area.w * right + gap))
    }
}
impl<A: Clone + PartialEq> Scene<A> {
    /// Use this after applying the same transform used for painting.
    pub fn interact_path(
        &mut self,
        id: A,
        path: &Path,
        role: Role,
        label: impl Into<String>,
    ) -> Response {
        let shape = path.to_kurbo();
        let b = shape.bounding_box();
        let bounds = crate::rect(
            b.x0 as f32,
            b.y0 as f32,
            b.width() as f32,
            b.height() as f32,
        );
        let before = self.hits.len();
        let response = self.interact(id, bounds, 0., role, label);
        if let Some(target) = self.hits.get_mut(before) {
            target.path = Some(Arc::new(shape))
        }
        response
    }
}
