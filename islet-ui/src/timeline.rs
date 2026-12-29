//! Window-local spring tracks. Retargeting uses the instantaneous velocity;
//! an idle window never subscribes to a periodic frame loop.
use crate::{rect, Color, Rect, Spring};
use std::{
    cell::RefCell,
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
    rc::Rc,
    time::Instant,
};

pub(crate) fn hash(x: impl Hash) -> u64 {
    let mut s = DefaultHasher::new();
    x.hash(&mut s);
    s.finish()
}
#[derive(Debug)]
struct Track {
    spring: Spring,
    seen: u64,
}
#[derive(Default, Debug)]
struct Playhead {
    secs: f64,
    rate: f32,
    seen: u64,
}
#[derive(Default, Debug)]
struct Clock {
    playing: HashMap<u64, Playhead>,
    tracks: HashMap<u64, Track>,
    frame: u64,
    start: Option<Instant>,
    last: Option<Instant>,
    dt: f32,
    reduced: bool,
    active: bool,
    hz: u32,
}
#[derive(Clone, Default, Debug)]
pub struct Timeline(Rc<RefCell<Clock>>);
impl Timeline {
    pub fn begin(&self, now: Instant, reduced_motion: bool) {
        let mut c = self.0.borrow_mut();
        c.dt = c
            .last
            .map_or(0., |t| now.saturating_duration_since(t).as_secs_f32());
        c.frame = c.frame.wrapping_add(1);
        c.active = false;
        c.hz = 0;
        c.start.get_or_insert(now);
        c.reduced = reduced_motion;
        c.last = Some(now);
    }
    pub fn finish(&self) -> bool {
        let mut c = self.0.borrow_mut();
        let frame = c.frame;
        c.tracks.retain(|_, v| v.seen == frame);
        c.playing.retain(|_, v| v.seen == frame);
        c.active
    }
    pub fn clear(&self) {
        *self.0.borrow_mut() = Clock::default()
    }
    pub fn active(&self) -> bool {
        self.0.borrow().active
    }
    /// Shares one clock across components, materials and custom drawing.
    /// Only visible callers request another frame. Reduced motion freezes it.
    pub fn seconds(&self, hz: u32) -> f32 {
        let mut c = self.0.borrow_mut();
        let (Some(start), Some(now)) = (c.start, c.last) else {
            return 0.;
        };
        if c.reduced {
            return 0.;
        }
        c.hz = c.hz.max(hz.clamp(1, 240));
        c.active = true;
        now.saturating_duration_since(start).as_secs_f32()
    }
    /// A per-widget playhead, in seconds. Zero speed pauses at the current
    /// frame, negative speed plays backwards. Caller keys live while visible.
    pub fn playback(&self, key: impl Hash, speed: f32, hz: u32) -> f32 {
        let mut c = self.0.borrow_mut();
        if c.last.is_none() {
            return 0.;
        }
        let (dt, frame) = (c.dt, c.frame);
        let rate = if speed.is_finite() && !c.reduced {
            speed
        } else {
            0.
        };
        let p = c.playing.entry(hash(key)).or_default();
        if p.seen != frame {
            p.secs += p.rate as f64 * dt as f64;
            p.seen = frame;
        }
        p.rate = rate;
        let value = p.secs as f32;
        if rate != 0. {
            c.hz = c.hz.max(hz.clamp(1, 240));
            c.active = true;
        }
        value
    }
    pub fn next_wakeup(&self) -> Option<Instant> {
        let c = self.0.borrow();
        if !c.active {
            return None;
        }
        let (start, last) = (c.start?, c.last?);
        let hz = c.hz.max(1) as u128;
        let next = last.saturating_duration_since(start).as_nanos() * hz / 1_000_000_000 + 1;
        Some(start + std::time::Duration::from_nanos((next * 1_000_000_000).div_ceil(hz) as u64))
    }
    pub fn spring(&self, key: impl Hash, target: f32, frequency: f32) -> f32 {
        let mut c = self.0.borrow_mut();
        if c.last.is_none() {
            return target;
        }
        let (epoch, dt, snap) = (c.frame, c.dt, c.reduced);
        // Work in sub-DIP units so the settling threshold works for alpha too.
        let goal = target * 128.;
        let track = c.tracks.entry(hash(key)).or_insert_with(|| Track {
            spring: Spring::new(goal),
            seen: epoch,
        });
        if snap || frequency <= 0. {
            track.spring.snap(goal)
        } else {
            // Travel up to this instant along the OLD trajectory before
            // accepting new input. A long idle must not skip hover-in.
            if track.seen != epoch {
                track.spring.advance(dt);
            }
            track.spring = track.spring.frequency(frequency);
            track.spring.aim(goal);
        }
        track.seen = epoch;
        let value = track.spring.value / 128.;
        let active = track.spring.active();
        c.active |= active;
        if active {
            c.hz = c.hz.max(90)
        }
        value
    }
    pub fn bounds(&self, key: impl Hash, r: Rect, f: f32) -> Rect {
        let k = hash(key);
        let [x, y, w, h] = std::array::from_fn(|i| self.spring((k, i), [r.x, r.y, r.w, r.h][i], f));
        rect(x, y, w.max(0.), h.max(0.))
    }
    pub fn color(&self, key: impl Hash, v: Color, f: f32) -> Color {
        let k = hash(key);
        let [r, g, b, a] = std::array::from_fn(|i| {
            self.spring((k, i), [v.0, v.1, v.2, v.3][i] as f32, f)
                .round() as u8
        });
        Color(r, g, b, a)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[test]
    fn pausing_does_not_poll_or_jump_on_resume() {
        let t = Timeline::default();
        let now = Instant::now();
        let frame = |ms, rate, reduced| {
            t.begin(now + Duration::from_millis(ms), reduced);
            let elapsed = t.playback("sea", rate, 30);
            t.finish();
            (elapsed, t.next_wakeup().is_some())
        };
        assert_eq!(frame(0, 1., false), (0., true));
        assert_eq!(frame(1000, 0., false), (1., false));
        assert_eq!(frame(4000, 2., false), (1., true));
        assert_eq!(frame(4250, -1., false), (1.5, true));
        assert_eq!(frame(4750, 1., true), (1., false));
        assert_eq!(frame(6750, 1., false), (1., true));
    }
    #[test]
    fn keyed_animation_after_idle_and_interruption() {
        let t = Timeline::default();
        let now = Instant::now();
        let sample = |ms, goal, reduce| {
            t.begin(now + Duration::from_millis(ms), reduce);
            let v = t.spring("knob", goal, 36.);
            (v, t.finish())
        };
        assert_eq!(sample(0, 0., false), (0., false));
        assert_eq!(sample(8200, 1., false), (0., true));
        let v = sample(8230, 1., false).0;
        assert!(v > 0. && v < 1.);
        assert_eq!(sample(8230, 0., false).0, v);
        assert!(sample(8231, 0., false).0 > v);
        assert_eq!(sample(9000, 0., false), (0., false));
        assert_eq!(sample(9001, 1., true), (1., false));
    }
}
