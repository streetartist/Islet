//! Seekable motion clips. No wall clock in a clip, so playback, scrubbing,
//! preview frames and a high-resolution export share the same computation.
use crate::{pt, rect, Color, Point, Rect, Transform};
use std::time::{Duration, Instant};

pub trait Interpolate: Sized + Clone {
    fn interpolate(&self, to: &Self, t: f32) -> Self;
}
impl Interpolate for f32 {
    fn interpolate(&self, to: &Self, t: f32) -> Self {
        self + (to - self) * t
    }
}
impl Interpolate for Color {
    fn interpolate(&self, to: &Self, t: f32) -> Self {
        self.blend(*to, t)
    }
}
impl Interpolate for Point {
    fn interpolate(&self, to: &Self, t: f32) -> Self {
        pt(self.x.interpolate(&to.x, t), self.y.interpolate(&to.y, t))
    }
}
impl Interpolate for Rect {
    fn interpolate(&self, b: &Self, t: f32) -> Self {
        rect(
            self.x.interpolate(&b.x, t),
            self.y.interpolate(&b.y, t),
            self.w.interpolate(&b.w, t),
            self.h.interpolate(&b.h, t),
        )
    }
}
impl<T: Interpolate, const N: usize> Interpolate for [T; N] {
    fn interpolate(&self, to: &Self, t: f32) -> Self {
        std::array::from_fn(|i| self[i].interpolate(&to[i], t))
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub enum Ease {
    Linear,
    Hold,
    In,
    Out,
    #[default]
    Smooth,
    Smoother,
    OutExpo,
    Spring {
        damping: f32,
        oscillations: f32,
    },
    /// Cubic Bézier control points in (time, value) space.
    Bezier(f32, f32, f32, f32),
}
impl Ease {
    pub fn sample(self, time: f32) -> f32 {
        let t = time.clamp(0., 1.);
        if t == 0. || t == 1. {
            return t;
        }
        match self {
            Self::Linear => t,
            Self::Hold => 0.,
            Self::In => t * t * t,
            Self::Out => 1. - (1. - t).powi(3),
            Self::Smooth => t * t * (3. - 2. * t),
            Self::Smoother => t * t * t * (t * (t * 6. - 15.) + 10.),
            Self::OutExpo => 1. - 2f32.powf(-10. * t),
            Self::Spring {
                damping,
                oscillations,
            } => {
                let w = (oscillations * std::f32::consts::TAU).max(0.001);
                let d = damping.max(0.);
                let f = |u: f32| 1. - (-u * d).exp() * ((w * u).cos() + d / w * (w * u).sin());
                let end = f(1.);
                if end.abs() > 0.001 {
                    f(t) / end
                } else {
                    t
                }
            }
            Self::Bezier(x1, y1, x2, y2) => {
                let curve = |a: f32, b: f32, u: f32| {
                    3. * (1. - u) * (1. - u) * u * a + 3. * (1. - u) * u * u * b + u * u * u
                };
                let (mut lo, mut hi) = (0., 1.);
                for _ in 0..16 {
                    let u = (lo + hi) * 0.5;
                    if curve(x1.clamp(0., 1.), x2.clamp(0., 1.), u) < t {
                        lo = u
                    } else {
                        hi = u
                    }
                }
                curve(y1, y2, (lo + hi) * 0.5)
            }
        }
    }
    pub fn between(self, time: f32, start: f32, duration: f32) -> f32 {
        if duration <= 0. {
            return if time >= start { 1. } else { 0. };
        }
        self.sample((time - start) / duration)
    }
}
#[derive(Debug, Clone)]
struct Keyframe<T> {
    time: f32,
    value: T,
    ease: Ease,
}
#[derive(Debug, Clone)]
pub struct Clip<T> {
    keys: Vec<Keyframe<T>>,
}
impl<T: Interpolate> Clip<T> {
    pub fn new(value: T) -> Self {
        Self {
            keys: vec![Keyframe {
                time: 0.,
                value,
                ease: Ease::Linear,
            }],
        }
    }
    pub fn duration(&self) -> f32 {
        self.keys.last().unwrap().time
    }
    pub fn to(mut self, duration: f32, value: T, ease: Ease) -> Self {
        let time = self.duration() + duration.max(0.);
        self.keys.push(Keyframe { time, value, ease });
        self
    }
    pub fn hold(self, seconds: f32) -> Self {
        let value = self.keys.last().unwrap().value.clone();
        self.to(seconds, value, Ease::Hold)
    }
    pub fn at(&self, time: f32) -> T {
        let i = self.keys.partition_point(|k| k.time <= time);
        let a = &self.keys[i.saturating_sub(1)];
        if i == 0 || i == self.keys.len() {
            return a.value.clone();
        }
        let b = &self.keys[i];
        a.value
            .interpolate(&b.value, b.ease.between(time, a.time, b.time - a.time))
    }
    pub fn looped(&self, time: f32, alternate: bool) -> T {
        let len = self.duration();
        if len <= 0. {
            return self.at(0.);
        }
        let t = if alternate {
            len - (time.rem_euclid(2. * len) - len).abs()
        } else {
            time.rem_euclid(len)
        };
        self.at(t)
    }
}
/// A common time coordinate for parallel, staggered and nested sequences.
#[derive(Clone, Copy, Debug)]
pub struct Cue(pub f32);
impl Cue {
    pub fn after(self, delay: f32) -> Self {
        Self(self.0 - delay)
    }
    pub fn speed(self, rate: f32) -> Self {
        Self(self.0 * rate)
    }
    pub fn stagger(self, index: usize, spacing: f32) -> Self {
        self.after(index as f32 * spacing)
    }
    pub fn progress(self, duration: f32, ease: Ease) -> f32 {
        ease.between(self.0, 0., duration)
    }
    pub fn sample<T: Interpolate>(self, clip: &Clip<T>) -> T {
        clip.at(self.0)
    }
    pub fn envelope(self, fade_in: f32, hold: f32, fade_out: f32) -> f32 {
        self.progress(fade_in, Ease::Smooth)
            * (1. - self.after(fade_in + hold).progress(fade_out, Ease::Smooth))
    }
}
#[derive(Debug, Clone)]
pub struct Playhead {
    epoch: Instant,
    offset: f32,
    duration: f32,
    rate: f32,
    running: bool,
    repeating: bool,
}
impl Playhead {
    pub fn new(duration: f32) -> Self {
        Self {
            epoch: Instant::now(),
            offset: 0.,
            duration: duration.max(0.001),
            rate: 1.,
            running: false,
            repeating: false,
        }
    }
    pub fn repeating(mut self, on: bool) -> Self {
        self.repeating = on;
        self
    }
    pub fn time(&self, now: Instant) -> f32 {
        let elapsed = if self.running {
            now.saturating_duration_since(self.epoch).as_secs_f32() * self.rate
        } else {
            0.
        };
        if self.repeating {
            (elapsed + self.offset).rem_euclid(self.duration)
        } else {
            (elapsed + self.offset).clamp(0., self.duration)
        }
    }
    pub fn playing(&self, now: Instant) -> bool {
        self.running
            && (self.repeating
                || if self.rate > 0. {
                    self.time(now) < self.duration
                } else {
                    self.time(now) > 0.
                })
    }
    pub fn seek(&mut self, now: Instant, time: f32) {
        self.offset = time.clamp(0., self.duration);
        self.epoch = now
    }
    pub fn play(&mut self, now: Instant) {
        let time = self.time(now);
        self.seek(
            now,
            if self.rate > 0. && time >= self.duration {
                0.
            } else if self.rate < 0. && time <= 0. {
                self.duration
            } else {
                time
            },
        );
        self.running = true;
    }
    pub fn pause(&mut self, now: Instant) {
        self.seek(now, self.time(now));
        self.running = false
    }
    pub fn set_rate(&mut self, now: Instant, speed: f32) {
        self.seek(now, self.time(now));
        self.rate = speed;
        if speed == 0. {
            self.running = false
        }
    }
    /// Phase-lock to the start of playback. Missed frames are skipped rather
    /// than accumulating timer jitter or issuing a burst of stale frames.
    pub fn next_frame(&self, now: Instant, hz: u32) -> Option<Instant> {
        self.playing(now).then(|| {
            let rate = hz.clamp(1, 240) as u128;
            let n = now.saturating_duration_since(self.epoch).as_nanos() * rate / 1_000_000_000 + 1;
            self.epoch + Duration::from_nanos((n * 1_000_000_000).div_ceil(rate) as u64)
        })
    }
}

/// A camera for flat artwork and layered parallax. Positive z moves toward
/// the lens. Points beyond the near plane are culled.
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub center: Point,
    pub zoom: f32,
    pub roll: f32,
    pub focal: f32,
}
impl Camera {
    pub fn new(center: Point) -> Self {
        Self {
            center,
            zoom: 1.,
            roll: 0.,
            focal: 900.,
        }
    }
    pub fn matrix(self, viewport: Rect, z: f32) -> Option<Transform> {
        let distance = self.focal - z;
        if distance <= 0.1 || self.zoom <= 0. {
            return None;
        }
        let k = self.zoom * self.focal / distance;
        Some(
            Transform::translate(viewport.cx(), viewport.cy())
                .child(Transform::rotate(self.roll))
                .child(Transform::scale(k, k))
                .child(Transform::translate(-self.center.x, -self.center.y)),
        )
    }
    pub fn project(self, viewport: Rect, p: [f32; 3]) -> Option<Point> {
        Some(self.matrix(viewport, p[2])?.point(pt(p[0], p[1])))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deterministic_keyframes_and_playback() {
        let v = Clip::new(0.)
            .to(1., 2., Ease::Linear)
            .hold(1.)
            .to(1., 0., Ease::Smoother);
        assert_eq!(v.at(0.5), 1.);
        assert_eq!(v.at(1.9), 2.);
        assert_eq!(v.looped(3.5, true), 1.);
        assert!((Ease::Bezier(0., 0., 1., 1.).sample(0.4) - 0.4).abs() < 0.001);
        let start = Instant::now();
        let mut clock = Playhead::new(2.);
        clock.play(start);
        clock.pause(start + Duration::from_millis(300));
        assert_eq!(clock.time(start + Duration::from_secs(2)), 0.3);
        assert_eq!(clock.next_frame(start, 60), None)
    }
}
