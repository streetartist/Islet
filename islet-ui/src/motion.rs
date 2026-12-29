//! Closed form critically damped spring. Retargeting preserves velocity.
use crate::{rect, Rect};
#[derive(Debug, Clone, Copy)]
pub struct Spring {
    pub value: f32,
    pub target: f32,
    velocity: f32,
    frequency: f32,
}
impl Spring {
    pub fn new(value: f32) -> Self {
        Self {
            value,
            target: value,
            velocity: 0.,
            frequency: 32.,
        }
    }
    pub fn frequency(mut self, value: f32) -> Self {
        self.frequency = value.clamp(1., 500.);
        self
    }
    pub fn aim(&mut self, target: f32) {
        self.target = target;
    }
    pub fn snap(&mut self, target: f32) {
        self.value = target;
        self.target = target;
        self.velocity = 0.;
    }
    pub fn active(&self) -> bool {
        self.value != self.target || self.velocity != 0.
    }
    pub fn advance(&mut self, seconds: f32) -> f32 {
        if !self.active() {
            return self.value;
        }
        let t = seconds.max(0.);
        let x = self.value - self.target;
        let w = self.frequency;
        let c = self.velocity + w * x;
        let decay = (-t * w).exp();
        self.value = self.target + (x + c * t) * decay;
        self.velocity = (self.velocity - w * c * t) * decay;
        if (self.target - self.value).abs() < 0.08 && self.velocity.abs() < 2.5 {
            self.snap(self.target)
        }
        self.value
    }
}
#[derive(Debug, Clone)]
pub struct BoundsMotion([Spring; 4]);
impl BoundsMotion {
    pub fn new(r: Rect) -> Self {
        Self([r.x, r.y, r.w, r.h].map(Spring::new))
    }
    pub fn update(&mut self, to: Rect, seconds: f32, reduced_motion: bool) -> Rect {
        let [x, y, w, h] = std::array::from_fn(|i| {
            let v = [to.x, to.y, to.w, to.h][i];
            let s = &mut self.0[i];
            if reduced_motion {
                s.snap(v)
            } else {
                s.aim(v)
            }
            s.advance(seconds)
        });
        rect(x, y, w.max(0.), h.max(0.))
    }
    /// Animate a shell without applying time accumulated during inactivity.
    /// When the user reverses a transition, don't glide in the old direction.
    pub fn resize(&mut self, to: Rect, elapsed: f32, reduced_motion: bool) -> Rect {
        let dt = if self.active() {
            elapsed.min(0.034)
        } else {
            0.
        };
        for (s, target) in self.0.iter_mut().zip([to.x, to.y, to.w, to.h]) {
            if s.target != target && s.velocity * (target - s.value) <= 0. {
                s.velocity = 0.;
            }
        }
        self.update(to, dt, reduced_motion)
    }
    /// For a native surface a subpixel tail should not keep the render
    /// loop running once the destination pixels are already on screen.
    pub fn resize_pixels(
        &mut self,
        to: Rect,
        elapsed: f32,
        scale: f32,
        reduced_motion: bool,
    ) -> Rect {
        let p = self.resize(to, elapsed, reduced_motion);
        let scale = scale.max(0.25);
        let snap = |v: f32| (v * scale).round() / scale;
        let aligned = rect(snap(p.x), snap(p.y), snap(p.w), snap(p.h));
        if aligned == rect(snap(to.x), snap(to.y), snap(to.w), snap(to.h)) {
            self.update(to, 0., true);
        }
        aligned
    }
    pub fn active(&self) -> bool {
        self.0.iter().any(Spring::active)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resizing_excludes_the_idle_period_and_reverses_immediately() {
        let compact = rect(0., 0., 374., 35.);
        let panel = rect(0., 0., 594., 580.);
        let mut m = BoundsMotion::new(compact);
        assert_eq!(m.resize(panel, 60., false), compact);
        let open = m.resize(panel, 0.016, false);
        assert!(open.w > compact.w && open.w < panel.w);
        assert!(m.resize(compact, 0.012, false).w < open.w);
        assert_eq!(m.resize(panel, 0., true), panel);
        assert!(!m.active());
    }
    #[test]
    fn refresh_rate_independent_and_interruptible() {
        let mut a = Spring::new(10.);
        a.aim(200.);
        let mut b = a;
        for _ in 0..6 {
            a.advance(1. / 60.);
        }
        for _ in 0..24 {
            b.advance(1. / 240.);
        }
        assert!((a.value - b.value).abs() < 0.001);
        let before = (a.value, a.velocity);
        a.aim(20.);
        assert_eq!((a.value, a.velocity), before);
        a.advance(1.);
        assert_eq!(a.value, 20.);
        assert!(!a.active());
    }
}
