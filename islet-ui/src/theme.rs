//! Composable design tokens. A theme is a copy-on-write value scoped to a
//! subtree. Application-specific values never need a global type registry.
use crate::{font, rgb, Color, Fill, Font, Insets, Palette};
use std::{
    any::{Any, TypeId},
    collections::HashMap,
    rc::Rc,
};

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum TextRole {
    #[default]
    Body,
    Heading,
    Caption,
    Code,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Typography {
    pub body: Font,
    pub heading: Font,
    pub caption: Font,
    pub code: Font,
}
impl Default for Typography {
    fn default() -> Self {
        Self {
            body: font(14.),
            heading: font(21.).bold(),
            caption: font(12.5),
            code: font(13.).family("Consolas"),
        }
    }
}
impl Typography {
    pub fn family(mut self, name: &'static str) -> Self {
        self.body.family = name;
        self.heading.family = name;
        self.caption.family = name;
        self
    }
    pub fn font(&self, role: TextRole) -> Font {
        match role {
            TextRole::Body => self.body,
            TextRole::Heading => self.heading,
            TextRole::Caption => self.caption,
            TextRole::Code => self.code,
        }
    }
}
/// Sparse rule. Per-instance overrides are more specific than class rules,
/// and a class is more specific than a component kind.
#[derive(Default, Debug, Clone, Copy, PartialEq)]
pub struct Style {
    pub radius: Option<f32>,
    pub padding: Option<Insets>,
    pub min_height: Option<f32>,
    pub background: Option<Fill>,
    pub ink: Option<Color>,
    pub border: Option<(Color, f32)>,
    pub hover: Option<Color>,
    pub pressed: Option<Color>,
    pub frequency: Option<f32>,
}
impl Style {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn radius(mut self, v: f32) -> Self {
        self.radius = Some(v.max(0.));
        self
    }
    pub fn padding(mut self, v: impl Into<Insets>) -> Self {
        self.padding = Some(v.into());
        self
    }
    pub fn min_height(mut self, v: f32) -> Self {
        self.min_height = Some(v.max(0.));
        self
    }
    pub fn background(mut self, v: impl Into<Fill>) -> Self {
        self.background = Some(v.into());
        self
    }
    pub fn ink(mut self, v: Color) -> Self {
        self.ink = Some(v);
        self
    }
    pub fn border(mut self, v: Color, w: f32) -> Self {
        self.border = Some((v, w));
        self
    }
    pub fn hover(mut self, v: Color) -> Self {
        self.hover = Some(v);
        self
    }
    pub fn pressed(mut self, v: Color) -> Self {
        self.pressed = Some(v);
        self
    }
    pub fn spring(mut self, v: f32) -> Self {
        self.frequency = Some(v.max(1.));
        self
    }
    pub fn overlay(self, v: Self) -> Self {
        Self {
            radius: v.radius.or(self.radius),
            padding: v.padding.or(self.padding),
            min_height: v.min_height.or(self.min_height),
            background: v.background.or(self.background),
            ink: v.ink.or(self.ink),
            border: v.border.or(self.border),
            hover: v.hover.or(self.hover),
            pressed: v.pressed.or(self.pressed),
            frequency: v.frequency.or(self.frequency),
        }
    }
}
#[derive(Clone, Default)]
struct Data {
    colors: Palette,
    typography: Typography,
    scale: Option<f32>,
    speed: Option<f32>,
    corner: Option<f32>,
    styles: HashMap<&'static str, Style>,
    values: HashMap<TypeId, Rc<dyn Any>>,
}
#[derive(Clone)]
pub struct Theme(Rc<Data>);
thread_local! {
    static BASE:Theme=Theme(Rc::new(Data::default()));
}
impl Default for Theme {
    fn default() -> Self {
        BASE.with(Clone::clone)
    }
}
impl std::fmt::Debug for Theme {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Theme")
            .field("colors", &self.0.colors)
            .field("typography", &self.0.typography)
            .field("rules", &self.0.styles.len())
            .field("tokens", &self.0.values.len())
            .finish()
    }
}
impl From<Palette> for Theme {
    fn from(c: Palette) -> Self {
        Self::new(c)
    }
}
impl From<&Theme> for Theme {
    fn from(t: &Theme) -> Self {
        t.clone()
    }
}
impl Theme {
    pub fn new(colors: Palette) -> Self {
        Self::default().palette(colors)
    }
    pub fn light() -> Self {
        Self::default()
    }
    pub fn dark() -> Self {
        Self::new(Palette {
            surface: rgb(0x101116),
            card: rgb(0x1c1e26),
            raised: rgb(0x2c2e38),
            text: rgb(0xf6f6fb),
            muted: rgb(0xb1b5c6),
            line: rgb(0x3c3e48),
            accent: rgb(0xabbaff),
            on_accent: rgb(0x101c48),
            focus: rgb(0xbdcaff),
        })
    }
    pub fn colors(&self) -> Palette {
        self.0.colors
    }
    pub fn palette(mut self, p: Palette) -> Self {
        Rc::make_mut(&mut self.0).colors = p;
        self
    }
    /// A single default for window chrome and controls. Fill and hit
    /// geometry agree. Widget styles and explicit per-instance radii win.
    pub fn corner_radius(mut self, r: f32) -> Self {
        Rc::make_mut(&mut self.0).corner = Some(r.max(0.));
        self
    }
    pub fn radius_for(&self, kind: &str, default: f32) -> f32 {
        self.0
            .styles
            .get(kind)
            .and_then(|s| s.radius)
            .or(self.0.corner)
            .unwrap_or(default)
            .max(0.)
    }
    pub(crate) fn default_corner(&self, default: f32) -> f32 {
        if default > 0. {
            self.0.corner.unwrap_or(default)
        } else {
            0.
        }
    }
    pub fn typography(mut self, v: Typography) -> Self {
        Rc::make_mut(&mut self.0).typography = v;
        self
    }
    pub fn type_scale(mut self, scale: f32) -> Self {
        Rc::make_mut(&mut self.0).scale = Some(scale.clamp(0.5, 4.));
        self
    }
    pub fn motion_scale(mut self, speed: f32) -> Self {
        Rc::make_mut(&mut self.0).speed = Some(speed.clamp(0., 5.));
        self
    }
    pub fn font(&self, role: TextRole) -> Font {
        let mut f = self.0.typography.font(role);
        f.size *= self.scale();
        f
    }
    pub fn scale(&self) -> f32 {
        self.0.scale.unwrap_or(1.)
    }
    pub(crate) fn speed(&self) -> f32 {
        self.0.speed.unwrap_or(1.)
    }
    pub fn style(mut self, selector: &'static str, rule: Style) -> Self {
        let r = Rc::make_mut(&mut self.0)
            .styles
            .entry(selector)
            .or_default();
        *r = r.overlay(rule);
        self
    }
    pub fn rule(&self, kind: &str, class: Option<&str>) -> Style {
        let base = self.0.styles.get(kind).copied().unwrap_or_default();
        class
            .and_then(|name| self.0.styles.get(name))
            .map_or(base, |v| base.overlay(*v))
    }
    /// Store a typed component token, e.g. ChartColors or ChatSpacing.
    pub fn provide<T: 'static>(mut self, value: T) -> Self {
        Rc::make_mut(&mut self.0)
            .values
            .insert(TypeId::of::<T>(), Rc::new(value));
        self
    }
    pub fn get<T: 'static>(&self) -> Option<&T> {
        self.0
            .values
            .get(&TypeId::of::<T>())?
            .as_ref()
            .downcast_ref()
    }
}
impl PartialEq for Theme {
    fn eq(&self, other: &Self) -> bool {
        if Rc::ptr_eq(&self.0, &other.0) {
            return true;
        }
        let (a, b) = (&self.0, &other.0);
        a.colors == b.colors
            && a.typography == b.typography
            && a.corner == b.corner
            && a.scale == b.scale
            && a.speed == b.speed
            && a.styles == b.styles
            && a.values.len() == b.values.len()
            && a.values
                .iter()
                .all(|(k, v)| b.values.get(k).is_some_and(|w| Rc::ptr_eq(v, w)))
    }
}
