use crate::{pt, rect, Point, Rect, Timeline, Transform, Viewport};
use std::sync::Arc;

/// Unpremultiplied sRGB. Rendering backends convert on upload.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Color(pub u8, pub u8, pub u8, pub u8);
pub const fn rgb(n: u32) -> Color {
    Color((n >> 16) as u8, (n >> 8) as u8, n as u8, 255)
}
impl Color {
    pub const CLEAR: Self = Self(0, 0, 0, 0);
    pub fn hex(s: &str) -> Option<Self> {
        let v = s.strip_prefix('#').unwrap_or(s);
        (v.len() == 6)
            .then(|| u32::from_str_radix(v, 16).ok().map(rgb))
            .flatten()
    }
    pub fn alpha(self, a: f32) -> Self {
        Self(
            self.0,
            self.1,
            self.2,
            (a.clamp(0., 1.) * 255.).round() as u8,
        )
    }
    pub fn blend(self, to: Self, t: f32) -> Self {
        let f = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t.clamp(0., 1.)).round() as u8;
        Self(
            f(self.0, to.0),
            f(self.1, to.1),
            f(self.2, to.2),
            f(self.3, to.3),
        )
    }
    pub fn luminance(self) -> f32 {
        let f = |v: u8| {
            let v = v as f32 / 255.;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        f(self.0) * 0.2126 + f(self.1) * 0.7152 + f(self.2) * 0.0722
    }
    pub fn contrast(self, other: Self) -> f32 {
        let a = self.luminance();
        let b = other.luminance();
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fill {
    Solid(Color),
    Linear(Point, Point, Color, Color),
    Radial(Rect, Point, Color, Color),
}
impl From<Color> for Fill {
    fn from(c: Color) -> Self {
        Self::Solid(c)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Align {
    #[default]
    Start,
    Center,
    End,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Font {
    pub family: &'static str,
    pub locale: &'static str,
    pub letter_spacing: f32,
    pub rtl: bool,
    pub size: f32,
    pub weight: u16,
    pub align: Align,
    pub wrap: bool,
}
pub fn font(size: f32) -> Font {
    Font {
        family: "Microsoft YaHei UI",
        locale: crate::text::locale(),
        letter_spacing: 0.,
        rtl: false,
        size,
        weight: 400,
        align: Align::Start,
        wrap: false,
    }
}
impl Font {
    pub fn letter_spacing(mut self, spacing: f32) -> Self {
        self.letter_spacing = spacing;
        self
    }
    pub fn locale(mut self, locale: &'static str) -> Self {
        self.locale = locale;
        self
    }
    pub fn rtl(mut self) -> Self {
        self.rtl = true;
        self
    }
    pub fn bold(mut self) -> Self {
        self.weight = 700;
        self
    }
    pub fn medium(mut self) -> Self {
        self.weight = 600;
        self
    }
    pub fn center(mut self) -> Self {
        self.align = Align::Center;
        self
    }
    pub fn end(mut self) -> Self {
        self.align = Align::End;
        self
    }
    pub fn wrap(mut self) -> Self {
        self.wrap = true;
        self
    }
    pub fn family(mut self, name: &'static str) -> Self {
        self.family = name;
        self
    }
}

/// Immutable premultiplied BGRA bitmap, cheap to clone across scenes.
#[derive(Clone, Debug)]
pub struct Image {
    pub(crate) pixels: Arc<[u8]>,
    pub width: u32,
    pub height: u32,
    pub nearest: bool,
    pub(crate) crop: Option<Rect>,
    pub(crate) radius: f32,
}
impl PartialEq for Image {
    fn eq(&self, b: &Self) -> bool {
        Arc::ptr_eq(&self.pixels, &b.pixels)
            && self.width == b.width
            && self.height == b.height
            && self.nearest == b.nearest
            && self.crop == b.crop
            && self.radius == b.radius
    }
}
impl Image {
    pub fn rgba(width: u32, height: u32, mut rgba: Vec<u8>) -> Option<Self> {
        if width == 0
            || height == 0
            || width.checked_mul(height)?.checked_mul(4)? as usize != rgba.len()
        {
            return None;
        }
        for px in rgba.chunks_exact_mut(4) {
            px.swap(0, 2);
            let a = px[3] as u16;
            for c in &mut px[..3] {
                *c = ((*c as u16 * a + 127) / 255) as u8
            }
        }
        Some(Self {
            width,
            height,
            pixels: rgba.into(),
            nearest: false,
            crop: None,
            radius: 0.,
        })
    }
    pub fn source_rect(&self) -> Rect {
        self.crop
            .unwrap_or(rect(0., 0., self.width as f32, self.height as f32))
    }
    pub fn corner_radius(&self) -> f32 {
        self.radius
    }
    pub fn nearest(mut self) -> Self {
        self.nearest = true;
        self
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum PathOp {
    Move(Point),
    Line(Point),
    Quad(Point, Point),
    Cubic(Point, Point, Point),
    Close,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path(pub Vec<PathOp>);
impl Path {
    pub fn at(x: f32, y: f32) -> Self {
        Self(vec![PathOp::Move(pt(x, y))])
    }
    pub fn to(mut self, x: f32, y: f32) -> Self {
        self.0.push(PathOp::Line(pt(x, y)));
        self
    }
    pub fn quad(mut self, control: Point, end: Point) -> Self {
        self.0.push(PathOp::Quad(control, end));
        self
    }
    pub fn cubic(mut self, a: Point, b: Point, end: Point) -> Self {
        self.0.push(PathOp::Cubic(a, b, end));
        self
    }
    pub fn close(mut self) -> Self {
        self.0.push(PathOp::Close);
        self
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Selection {
    pub first: u32,
    pub last: u32,
    pub caret_visible: bool,
}
#[derive(Debug, Clone, PartialEq)]
pub enum Paint {
    Shader(Box<crate::Shader>),
    Box {
        radius: f32,
        fill: Fill,
        stroke: f32,
    },
    Line(Point, Point, f32, Color),
    Path(Path, Fill, f32),
    Text {
        value: String,
        font: Font,
        ink: Color,
        material: Option<Fill>,
        edit: Option<Selection>,
    },
    Image(Image),
}
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub bounds: Rect,
    pub clip: Rect,
    pub transform: Transform,
    pub opacity: f32,
    pub paint: Paint,
}
impl Layer {
    pub fn extent(&self) -> Rect {
        self.transform
            .bounds(self.bounds.inset(-1.5))
            .clip(self.clip)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Role {
    Check(bool),
    Radio(bool),
    Slider(crate::Slider),
    /// Pointer-only shield, e.g. the area outside a modal dialog.
    Barrier,
    Link,
    Selectable,
    Resize(crate::ResizeEdge),
    Button,
    Toggle(bool),
    Drag,
    Field {
        value: String,
        font: Font,
    },
    Item,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Hit<A> {
    pub id: A,
    pub bounds: Rect,
    pub local: Rect,
    pub transform: Transform,
    pub clip: Rect,
    pub radius: f32,
    pub focus_ink: Color,
    pub role: Role,
    pub label: String,
    pub description: Option<std::rc::Rc<str>>,
    pub(crate) document: Option<std::rc::Rc<crate::selection::Document>>,
    pub(crate) path: Option<std::sync::Arc<kurbo::BezPath>>,
}
impl<A> Hit<A> {
    pub fn contains(&self, p: Point) -> bool {
        self.clip.contains(p)
            && self.bounds.contains(p)
            && self.transform.inverse().is_some_and(|m| {
                let local = m.point(p);
                if let Some(path) = &self.path {
                    kurbo::Shape::contains(
                        path.as_ref(),
                        kurbo::Point::new(local.x as f64, local.y as f64),
                    )
                } else {
                    self.local.inside_rounded(local, self.radius)
                }
            })
    }
}

/// Stable identities rather than row indices. In-flight clicks cannot migrate
/// to another item when a background update reorders the scene.
#[derive(Debug, Clone)]
pub struct Input<A> {
    pub timeline: Timeline,
    pub pointer: Option<Point>,
    pub hover: Option<A>,
    pub focus: Option<A>,
    pub down: Option<A>,
    pub editing: Option<(A, Selection)>,
    pub selection: Option<std::rc::Rc<crate::TextSelection<A>>>,
    pub keyboard: bool,
}
impl<A> Default for Input<A> {
    fn default() -> Self {
        Self {
            hover: None,
            timeline: Timeline::default(),
            pointer: None,
            focus: None,
            down: None,
            editing: None,
            selection: None,
            keyboard: false,
        }
    }
}
impl<A: PartialEq + Clone> Input<A> {
    pub fn release(&mut self, at: Option<&A>) -> Option<A> {
        self.down.take().filter(|v| Some(v) == at)
    }
}
#[derive(Debug, Clone, Copy, Default)]
pub struct Response {
    pub hovered: bool,
    pub pressed: bool,
    pub focused: bool,
}

#[derive(Debug, Clone)]
pub struct Scene<A> {
    pub bounds: Rect,
    pub layers: Vec<Layer>,
    pub hits: Vec<Hit<A>>,
    pub scrolls: Vec<(A, Viewport)>,
    pub(crate) regions: Vec<crate::focus::ScrollRegion>,
    pub input: Input<A>,
    clip: Rect,
    pub(crate) transform: Transform,
    pub(crate) overlay: Option<Box<crate::overlay::Overlay<A>>>,
    opacity: f32,
    pub ring: Color,
    pub(crate) palette: crate::Palette,
    pub(crate) design: crate::Theme,
    pub(crate) ink: Color,
    pub(crate) tracks_pointer: bool,
    pub(crate) semantic_start: usize,
}
impl<A: Clone + PartialEq> Scene<A> {
    pub fn new(width: f32, height: f32, input: Input<A>) -> Self {
        let bounds = rect(0., 0., width, height);
        Self {
            bounds,
            layers: vec![],
            hits: vec![],
            scrolls: vec![],
            regions: vec![],
            input,
            clip: bounds,
            transform: Transform::IDENTITY,
            opacity: 1.,
            ring: rgb(0x6497ff),
            palette: crate::Palette::default(),
            design: crate::Theme::default(),
            ink: crate::Palette::default().text,
            tracks_pointer: false,
            overlay: None,
            semantic_start: 0,
        }
    }
    pub fn transform(&mut self, matrix: Transform, draw: impl FnOnce(&mut Self)) {
        let old = self.transform;
        self.transform = old.child(matrix);
        draw(self);
        self.transform = old;
    }
    pub fn opacity(&mut self, alpha: f32, draw: impl FnOnce(&mut Self)) {
        let old = self.opacity;
        self.opacity *= alpha.clamp(0., 1.);
        if self.opacity > 0. {
            draw(self)
        }
        self.opacity = old;
    }
    pub fn clip_bounds(&self) -> Rect {
        self.transform
            .inverse()
            .map(|m| m.bounds(self.clip))
            .unwrap_or_default()
    }
    pub fn palette(&self) -> crate::Palette {
        self.palette
    }
    pub fn theme(&self) -> &crate::Theme {
        &self.design
    }
    pub fn ink(&self) -> Color {
        self.ink
    }
    /// Pointer in the local drawing space, also inside nested transforms.
    pub fn pointer(&mut self) -> Option<Point> {
        self.tracks_pointer = true;
        Some(self.transform.inverse()?.point(self.input.pointer?))
    }
    pub fn clipped(&mut self, area: Rect, draw: impl FnOnce(&mut Self)) {
        let save = self.clip;
        self.clip = save.clip(self.transform.bounds(area));
        if !self.clip.empty() {
            draw(self)
        }
        self.clip = save;
    }
    pub fn visible(&self, r: Rect) -> bool {
        !self.clip.clip(self.transform.bounds(r)).empty()
    }
    pub fn push(&mut self, bounds: Rect, paint: Paint) {
        if self.visible(bounds) {
            self.layers.push(Layer {
                bounds,
                transform: self.transform,
                opacity: self.opacity,
                clip: self.clip,
                paint,
            })
        }
    }
    /// Bounded soft penumbra shared by widget and canvas decorations.
    pub fn shadow(&mut self, r: Rect, radius: f32, color: Color, blur: f32, lift: f32) {
        let n = (blur.ceil() as usize).clamp(1, 10);
        let c = color.alpha(color.3 as f32 / 255. / n as f32);
        for i in (0..n).rev() {
            let d = blur * (i as f32 / n as f32 - 0.28);
            let box_ = r.offset(0., lift).inset(-d);
            if !box_.empty() {
                self.fill(box_, (radius + d).max(0.), c)
            }
        }
    }
    pub fn fill(&mut self, r: Rect, radius: f32, fill: impl Into<Fill>) {
        self.push(
            r,
            Paint::Box {
                radius,
                fill: fill.into(),
                stroke: 0.,
            },
        )
    }
    pub fn outline(&mut self, r: Rect, radius: f32, width: f32, c: Color) {
        self.push(
            r,
            Paint::Box {
                radius,
                fill: c.into(),
                stroke: width,
            },
        )
    }
    pub fn dot(&mut self, x: f32, y: f32, r: f32, c: Color) {
        self.fill(rect(x - r, y - r, r * 2., r * 2.), r, c)
    }
    pub fn line(&mut self, a: Point, b: Point, width: f32, c: Color) {
        let r = rect(
            a.x.min(b.x),
            a.y.min(b.y),
            (a.x - b.x).abs(),
            (a.y - b.y).abs(),
        )
        .inset(-width);
        self.push(r, Paint::Line(a, b, width, c))
    }
    pub fn path(&mut self, bounds: Rect, path: Path, fill: impl Into<Fill>, stroke: f32) {
        self.push(bounds, Paint::Path(path, fill.into(), stroke))
    }
    pub fn text(&mut self, r: Rect, value: impl Into<String>, f: Font, ink: Color) {
        if self.visible(r) {
            self.push(
                r,
                Paint::Text {
                    value: value.into(),
                    font: f,
                    ink,
                    material: None,
                    edit: None,
                },
            )
        }
    }
    pub fn text_fill(
        &mut self,
        r: Rect,
        value: impl Into<String>,
        font: Font,
        fill: impl Into<Fill>,
    ) {
        if self.visible(r) {
            self.push(
                r,
                Paint::Text {
                    value: value.into(),
                    font,
                    ink: Color::CLEAR,
                    edit: None,
                    material: Some(fill.into()),
                },
            )
        }
    }
    pub fn glow(&mut self, area: Rect, ink: Color) {
        self.fill(
            area,
            0.,
            Fill::Radial(area, Point::default(), ink, ink.alpha(0.)),
        )
    }
    pub fn image(&mut self, r: Rect, v: &Image) {
        self.push(r, Paint::Image(v.clone()))
    }
    pub fn interact(
        &mut self,
        id: A,
        r: Rect,
        radius: f32,
        role: Role,
        label: impl Into<String>,
    ) -> Response {
        let state = Response {
            hovered: self.input.hover.as_ref() == Some(&id),
            pressed: self.input.down.as_ref() == Some(&id),
            focused: self.input.focus.as_ref() == Some(&id),
        };
        if self.visible(r) {
            self.hits.push(Hit {
                id,
                bounds: self.transform.bounds(r),
                local: r,
                transform: self.transform,
                clip: self.clip,
                radius,
                focus_ink: self.ring,
                role,
                label: label.into(),
                description: None,
                path: None,
                document: None,
            })
        }
        state
    }
    pub fn hit(&self, p: Point) -> Option<&Hit<A>> {
        self.hits.iter().rev().find(|v| {
            v.contains(p)
                && !(v.role == Role::Barrier
                    && self
                        .overlay
                        .as_ref()
                        .and_then(|o| o.area)
                        .is_some_and(|a| a.contains(p)))
        })
    }
    pub fn control(&self, id: &A) -> Option<&Hit<A>> {
        self.hits
            .iter()
            .find(|v| &v.id == id && v.role != Role::Barrier)
            .or_else(|| self.hits.iter().find(|v| &v.id == id))
    }
    pub fn focus_next(&self, reverse: bool) -> Option<A> {
        let n = self.hits.len();
        if n == 0 {
            return None;
        }
        let idx = self
            .hits
            .iter()
            .position(|h| h.role != Role::Barrier && Some(&h.id) == self.input.focus.as_ref());
        for delta in 1..=n {
            let i = if reverse {
                (idx.unwrap_or(0) + n - delta) % n
            } else {
                (idx.unwrap_or(n - 1) + delta) % n
            };
            let hit = &self.hits[i];
            if !matches!(hit.role, Role::Barrier | Role::Resize(_))
                && self
                    .control(&hit.id)
                    .is_some_and(|first| std::ptr::eq(first, hit))
            {
                return Some(hit.id.clone());
            }
        }
        None
    }
    pub fn finish(&mut self) {
        if self.overlay.is_some() {
            self.render_popups();
        }
        if self.input.keyboard {
            if let Some(hit) = self.input.focus.as_ref().and_then(|id| self.control(id)) {
                let (bounds, radius, clip, transform, ink) = (
                    hit.local,
                    hit.radius,
                    hit.clip,
                    hit.transform,
                    hit.focus_ink,
                );
                self.clipped(clip, |s| {
                    s.transform(transform, |s| {
                        s.outline(bounds.inset(1.), radius, 1.75, ink)
                    })
                });
            }
        }
    }
    pub fn scroll(
        &mut self,
        id: A,
        v: Viewport,
        thumb: Color,
        content: impl FnOnce(&mut Self, Viewport),
    ) {
        let index = self.regions.len();
        self.regions.push(crate::focus::ScrollRegion {
            hits: self.hits.len()..self.hits.len(),
            local: v,
            transform: self.transform,
        });
        self.scrolls.push((
            id,
            Viewport {
                bounds: self.transform.bounds(v.bounds).clip(self.clip),
                ..v
            },
        ));
        self.clipped(v.bounds, |s| content(s, v));
        if let Some(region) = self.regions.get_mut(index) {
            region.hits.end = self.hits.len();
        }
        if let Some(t) = v.thumb() {
            self.fill(t, self.theme().radius_for("ScrollThumb", 1.5), thumb)
        }
    }
    pub fn block_events(&mut self) {
        self.semantic_start = self.layers.len();
        self.regions.clear();
        self.hits.clear();
        self.scrolls.clear()
    }
    /// Inspect geometry without logging text, field values or action payloads.
    pub fn debug_overlay(&mut self, pointer: Point) {
        let active = self.hit(pointer).map(|h| h.bounds.clip(h.clip));
        let count = self.layers.len();
        let accent = rgb(0x0bd2ce);
        for i in 0..self.hits.len() {
            let hit = &self.hits[i];
            let r = hit.bounds.clip(hit.clip);
            let radius = hit.radius;
            if Some(r) == active {
                self.fill(r, radius, accent.alpha(0.18))
            }
            self.outline(
                r,
                radius,
                1.,
                if Some(r) == active {
                    accent
                } else {
                    rgb(0xc379fc).alpha(0.68)
                },
            );
        }
        let label = if let Some(b) = active {
            format!("x {:.1}  y {:.1}  ·  {:.1} × {:.1} DIP", b.x, b.y, b.w, b.h)
        } else {
            format!(
                "{} layers   ·   {} targets   ·   {} scrolls",
                count,
                self.hits.len(),
                self.scrolls.len()
            )
        };
        let width = (self.bounds.w - 8.).min(308.);
        if width < 30. {
            return;
        }
        let r = rect(
            4.,
            if pointer.y > self.bounds.cy() {
                4.
            } else {
                (self.bounds.h - 32.).max(0.)
            },
            width,
            28.,
        );
        self.fill(r, 7., rgb(0x0d1120).alpha(0.93));
        self.text(
            r.pad(7., 0.),
            label,
            crate::font(12.).family("Consolas").center(),
            accent,
        );
    }
}
#[derive(Clone, Copy)]
pub struct ButtonStyle {
    pub bg: Color,
    pub fg: Color,
    pub radius: f32,
    pub font: Font,
}
impl ButtonStyle {
    pub fn pill(bg: Color, fg: Color) -> Self {
        Self {
            bg,
            fg,
            radius: 100.,
            font: font(13.).medium().center(),
        }
    }
}
#[derive(Clone, Copy)]
pub struct FieldStyle {
    pub bg: Color,
    pub ink: Color,
    pub hint: Color,
    pub border: Color,
    pub font: Font,
    pub radius: f32,
}
impl<A: Clone + PartialEq> Scene<A> {
    pub fn button(&mut self, id: A, r: Rect, label: &str, style: ButtonStyle) -> Response {
        let state = self.interact(id, r, style.radius, Role::Button, label);
        let bg = if state.pressed {
            style.bg.blend(style.fg, 0.19)
        } else if state.hovered {
            style.bg.blend(style.fg, 0.09)
        } else {
            style.bg
        };
        self.fill(r, style.radius, bg);
        self.text(r.pad(5., 0.), label, style.font, style.fg);
        state
    }
    pub fn toggle(
        &mut self,
        id: A,
        r: Rect,
        label: &str,
        on: bool,
        off_color: Color,
        on_color: Color,
    ) {
        let state = self.interact(id, r, r.h * 0.5, Role::Toggle(on), label);
        let bg = if on { on_color } else { off_color };
        self.fill(
            r,
            r.h * 0.5,
            if state.hovered {
                bg.blend(rgb(0x808080), 0.18)
            } else {
                bg
            },
        );
        self.dot(
            if on {
                r.right() - r.h * 0.5
            } else {
                r.x + r.h * 0.5
            },
            r.cy(),
            r.h * 0.5 - 3.,
            rgb(0xffffff),
        );
    }
    pub fn field(&mut self, id: A, r: Rect, value: &str, hint: &str, style: FieldStyle) {
        let edit = self
            .input
            .editing
            .as_ref()
            .filter(|v| v.0 == id)
            .map(|v| v.1);
        let state = self.interact(
            id,
            r,
            style.radius,
            Role::Field {
                value: value.to_owned(),
                font: style.font,
            },
            hint,
        );
        self.fill(r, style.radius, style.bg);
        self.outline(
            r,
            style.radius,
            if edit.is_some() { 1.6 } else { 1. },
            if edit.is_some() {
                self.ring
            } else if state.hovered {
                style.hint
            } else {
                style.border
            },
        );
        let content = r.pad(12., 0.);
        if value.is_empty() {
            self.text(content, hint, style.font, style.hint);
        }
        if edit.is_some() || !value.is_empty() {
            self.push(
                content,
                Paint::Text {
                    value: value.into(),
                    font: style.font,
                    ink: style.ink,
                    material: None,
                    edit,
                },
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hit_testing_obeys_clip_z_order_and_corners() {
        let mut s = Scene::new(200., 200., Input::default());
        s.interact(1, s.bounds, 0., Role::Item, "base");
        s.clipped(rect(0., 0., 50., 90.), |s| {
            s.interact(2, rect(0., 0., 100., 100.), 30., Role::Button, "button");
        });
        assert_eq!(s.hit(pt(1., 1.)).unwrap().id, 1);
        assert_eq!(s.hit(pt(80., 40.)).unwrap().id, 1);
        assert_eq!(s.hit(pt(30., 40.)).unwrap().id, 2);
        s.input.down = Some(2);
        assert_eq!(s.input.release(Some(&1)), None);
        assert_eq!(s.input.release(Some(&2)), None);
    }
    #[test]
    fn damage_includes_old_and_new_positions_only() {
        let scene = |x| {
            let mut s = Scene::<u8>::new(400., 400., Input::default());
            s.fill(s.bounds, 10., rgb(1));
            s.dot(x, 40., 5., rgb(2));
            s
        };
        assert!(scene(20.).damage(&scene(20.)).is_none());
        let d = scene(35.).damage(&scene(20.)).unwrap();
        assert!(d.contains(pt(15., 40.)) && d.contains(pt(39., 40.)) && d.w < 30.);
    }
    #[test]
    fn modal_replaces_keyboard_and_pointer_targets() {
        let mut s = Scene::new(200., 200., Input::default());
        s.interact(1, s.bounds, 0., Role::Button, "below");
        s.block_events();
        assert_eq!(s.focus_next(false), None);
        assert!(s.hit(pt(5., 5.)).is_none());
    }
}
