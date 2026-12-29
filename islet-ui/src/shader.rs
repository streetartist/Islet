//! Procedural materials. Only trusted, application-authored HLSL is accepted.
//! 'float4 shade(float2 uv)' returns straight-alpha sRGB; the host writes a
//! premultiplied BGRA surface. Coordinates are top left to bottom right.
use crate::{pt, Color, Paint, Point, Rect, Scene};
#[derive(Clone, Debug)]
pub struct Shader {
    pub source: &'static str,
    pub(crate) bytecode: &'static [u8],
    pub time: f32,
    pub pointer: Point,
    pub params: [[f32; 4]; 4],
    pub resolution: f32,
    pub fallback: Color,
    pub radius: f32,
    pub refresh: Option<u32>,
    pub follow_pointer: bool,
}
impl PartialEq for Shader {
    fn eq(&self, other: &Self) -> bool {
        self.time == other.time
            && self.params == other.params
            && self.pointer == other.pointer
            && self.resolution == other.resolution
            && self.fallback == other.fallback
            && self.radius == other.radius
            && self.refresh == other.refresh
            && self.follow_pointer == other.follow_pointer
            && (std::ptr::eq(self.source, other.source) || self.source == other.source)
            && (std::ptr::eq(self.bytecode, other.bytecode) || self.bytecode == other.bytecode)
    }
}
impl Shader {
    pub const fn new(source: &'static str) -> Self {
        Self {
            source,
            bytecode: &[],
            time: 0.,
            pointer: pt(-1., -1.),
            params: [[0.; 4]; 4],
            resolution: 1.,
            fallback: Color::CLEAR,
            radius: 0.,
            refresh: None,
            follow_pointer: false,
        }
    }
    /// Material produced by the matching build helper. Keep the source for
    /// compatibility on machines where embedding is unavailable.
    pub const fn baked(source: &'static str, bytecode: &'static [u8]) -> Self {
        let mut shader = Self::new(source);
        shader.bytecode = bytecode;
        shader
    }
    pub fn has_bytecode(&self) -> bool {
        !self.bytecode.is_empty()
    }
    pub fn live(mut self, hz: u32) -> Self {
        self.refresh = Some(hz);
        self
    }
    pub fn interactive(mut self) -> Self {
        self.follow_pointer = true;
        self
    }
    pub fn rounded(mut self, radius: f32) -> Self {
        self.radius = radius.max(0.);
        self
    }
    pub fn time(mut self, t: f32) -> Self {
        self.time = t;
        self
    }
    pub fn pointer(mut self, p: Point) -> Self {
        self.pointer = p;
        self
    }
    pub fn uniform(mut self, slot: usize, v: [f32; 4]) -> Self {
        self.params[slot] = v;
        self
    }
    pub fn resolution(mut self, scale: f32) -> Self {
        self.resolution = scale.clamp(0.1, 2.);
        self
    }
    pub fn fallback(mut self, color: Color) -> Self {
        self.fallback = color;
        self
    }
}
/// Pair a build-stage name with the source path relative to the Rust file.
#[macro_export]
macro_rules! material {
    ($name:literal,$path:literal) => {
        $crate::Shader::baked(
            include_str!($path),
            include_bytes!(concat!(env!("OUT_DIR"), "/", $name, ".cso")),
        )
    };
}
impl<A: Clone + PartialEq> Scene<A> {
    pub fn shader(&mut self, bounds: Rect, mut shader: Shader) {
        if !self.visible(bounds) {
            return;
        }
        if let Some(hz) = shader.refresh.filter(|_| self.theme().speed() > 0.) {
            shader.time += self.input.timeline.seconds(hz) * self.theme().speed()
        }
        if shader.follow_pointer {
            shader.pointer = self
                .pointer()
                .filter(|p| bounds.contains(*p))
                .map(|p| pt(p.x - bounds.x, p.y - bounds.y))
                .unwrap_or(pt(-1., -1.));
        }
        self.push(bounds, Paint::Shader(Box::new(shader)))
    }
}
