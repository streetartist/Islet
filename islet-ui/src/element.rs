//! Declarative elements. Views may borrow application data for one frame;
//! layout persistence never retains a callback or a reference to the model.
use crate::{timeline::hash, *};
use std::rc::Rc;
use taffy::prelude as tf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cross {
    Start,
    Center,
    End,
    Stretch,
    Baseline,
}
impl From<Cross> for tf::AlignItems {
    fn from(v: Cross) -> Self {
        match v {
            Cross::Start => Self::START,
            Cross::Center => Self::CENTER,
            Cross::End => Self::END,
            Cross::Stretch => Self::STRETCH,
            Cross::Baseline => Self::BASELINE,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pack {
    Start,
    Center,
    End,
    Between,
    Around,
    Evenly,
}
impl From<Pack> for tf::JustifyContent {
    fn from(v: Pack) -> Self {
        match v {
            Pack::Start => Self::START,
            Pack::Center => Self::CENTER,
            Pack::End => Self::END,
            Pack::Between => Self::SPACE_BETWEEN,
            Pack::Around => Self::SPACE_AROUND,
            Pack::Evenly => Self::SPACE_EVENLY,
        }
    }
}
/// One value for all sides, `(horizontal, vertical)`, or `[top, right, bottom, left]`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Insets {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}
impl From<f32> for Insets {
    fn from(n: f32) -> Self {
        [n; 4].into()
    }
}

impl From<(f32, f32)> for Insets {
    fn from((x, y): (f32, f32)) -> Self {
        [y, x, y, x].into()
    }
}
impl From<[f32; 4]> for Insets {
    fn from([top, right, bottom, left]: [f32; 4]) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }
}
impl Insets {
    pub fn inside(self, r: Rect) -> Rect {
        rect(
            r.x + self.left,
            r.y + self.top,
            (r.w - self.right - self.left).max(0.),
            (r.h - self.bottom - self.top).max(0.),
        )
    }
}

/// Theme tokens cascade through a subtree. Every value can also be
/// overridden on one instance without changing its layout.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub surface: Color,
    pub card: Color,
    pub raised: Color,
    pub text: Color,
    pub muted: Color,
    pub accent: Color,
    pub on_accent: Color,
    pub line: Color,
    pub focus: Color,
}
impl Default for Palette {
    fn default() -> Self {
        Self {
            surface: rgb(0xf4f5fa),
            card: rgb(0xffffff),
            raised: rgb(0xe7e9f1),
            text: rgb(0x191b27),
            muted: rgb(0x575e72),
            accent: rgb(0x5054d4),
            on_accent: rgb(0xffffff),
            line: rgb(0xd5d9e6),
            focus: rgb(0x6175ff),
        }
    }
}
#[derive(Clone, Copy, Default)]
enum Ink {
    #[default]
    Inherit,
    Muted,
    Solid(Color),
    Accent,
}
#[derive(Clone, Copy, Default)]
enum Background {
    #[default]
    Clear,
    Card,
    Accent,
    Surface,
    Fill(Fill),
    Gradient(Color, Color),
}
#[derive(Clone, Copy)]
struct Shadow {
    color: Color,
    lift: f32,
    blur: f32,
}
#[derive(Clone)]
pub(crate) struct Label {
    role: crate::TextRole,
    explicit_font: bool,
    explicit_size: bool,
    explicit_weight: bool,
    measured: Option<Font>,
    pub text: String,
    pub font: Font,
    pub max: Option<usize>,
    pub height: Option<f32>,
    pub prepared: Option<Paragraph>,
    indexed: std::cell::RefCell<Option<Rc<ParagraphLayout>>>,
}
impl Label {
    fn index(&self, p: &Paragraph, w: f32) -> Rc<ParagraphLayout> {
        let mut slot = self.indexed.borrow_mut();
        if let Some(index) = slot
            .as_ref()
            .filter(|v| v.width() == w && v.paragraph() == p)
        {
            return index.clone();
        }
        let next = Rc::new(p.layout(w));
        *slot = Some(next.clone());
        next
    }
    pub(crate) fn prepare(&mut self, theme: &crate::Theme) -> &Paragraph {
        let mut f = theme.font(self.role);
        if self.explicit_font {
            f = self.font;
            f.size *= theme.scale();
        }
        if self.explicit_size {
            f.size = self.font.size * theme.scale();
        }
        if self.explicit_weight {
            f.weight = self.font.weight;
        }
        f.wrap = self.font.wrap;
        if self.measured != Some(f) {
            self.measured = Some(f);
            self.prepared = None
        }
        self.prepared.get_or_insert_with(|| {
            let mut p = Paragraph::prepare(&self.text, f);
            if let Some(n) = self.max {
                p = p.max_lines(n)
            }
            if let Some(h) = self.height {
                p = p.line_height(h * theme.scale())
            }
            p
        })
    }
}
type Draw<'a, A> = Rc<dyn Fn(&mut Scene<A>, Rect, Response) + 'a>;
#[derive(Clone)]
pub(crate) enum Content<'a, A> {
    Component(Rc<dyn Fn(&mut crate::Scope<'_>) -> Element<'static, A> + 'a>),
    Rich(PreparedRich<'a, A>),
    Group,
    Indicator(usize, Rc<dyn Fn(&mut Scene<A>, Rect) + 'a>),
    Label(Label),
    Canvas(Draw<'a, A>),
    Image(Image, ImageFit, Point),
    Field(A, String, String, FieldStyle),
    Switch(bool, Option<(Color, Color)>),
}
#[derive(Clone)]
struct Interaction<A> {
    id: A,
    label: String,
    role: Role,
}
#[derive(Clone)]
struct Scroll<A> {
    id: A,
    offset: f32,
    thumb: Option<Color>,
}
#[derive(Clone, Copy, Default)]
struct Overrides {
    radius: bool,
    padding: bool,
    min_height: bool,
    frequency: bool,
}
#[derive(Clone)]
#[must_use = "An element needs to be included in the view or mounted in a scene"]
pub struct Element<'a, A> {
    pub(crate) design: Option<crate::Theme>,
    pub(crate) palette_override: Option<Palette>,
    class: Option<&'static str>,
    explicit: Overrides,
    auto_field: bool,
    pub(crate) kind: &'static str,
    pub(crate) style: tf::Style,
    pub(crate) content: Content<'a, A>,
    pub(crate) children: Vec<Self>,
    pub(crate) key: Option<u64>,
    pub(crate) identity: u64,
    pub(crate) bounds: Rect,
    pub(crate) padding: Insets,
    pub(crate) content_height: f32,
    ink: Ink,
    bg: Background,
    border: Option<(Color, f32)>,
    shadow: Option<Shadow>,
    radius: f32,
    opacity: f32,
    transform: Transform,
    clip: bool,
    interaction: Option<Interaction<A>>,
    scroll: Option<Scroll<A>>,
    hover: Option<Color>,
    pressed: Option<Color>,
    hover_scale: f32,
    press_scale: f32,
    enabled: bool,
    matched: Option<u64>,
    frequency: f32,
    animate_color: bool,
    material: Option<Box<crate::Shader>>,
    popup: Option<Rc<crate::Popup<A>>>,
}

fn base<'a, A>(kind: &'static str, content: Content<'a, A>) -> Element<'a, A> {
    Element {
        kind,
        style: tf::Style {
            flex_shrink: 0.,
            min_size: tf::Size {
                width: tf::length(0.),
                height: tf::length(0.),
            },
            ..Default::default()
        },
        content,
        children: vec![],
        key: None,
        identity: 0,
        bounds: Rect::default(),
        padding: Insets::default(),
        content_height: 0.,
        design: None,
        palette_override: None,
        class: None,
        explicit: Overrides::default(),
        auto_field: false,
        ink: Ink::Inherit,
        bg: Background::Clear,
        border: None,
        shadow: None,
        radius: 0.,
        opacity: 1.,
        transform: Transform::IDENTITY,
        clip: false,
        interaction: None,
        scroll: None,
        material: None,
        popup: None,
        hover: None,
        pressed: None,
        hover_scale: 1.,
        press_scale: 1.,
        enabled: true,
        matched: None,
        frequency: 42.,
        animate_color: false,
    }
}
pub fn row<'a, A>() -> Element<'a, A> {
    base("Row", Content::Group).align(Cross::Center)
}
/// Compose a stateful subtree with stable identity. Give repeated components
/// a key from the underlying model rather than their on-screen position.
pub fn component<'a, A>(
    build: impl Fn(&mut crate::Scope<'_>) -> Element<'static, A> + 'a,
) -> Element<'a, A> {
    let mut e = column();
    e.kind = "Component";
    e.content = Content::Component(Rc::new(build));
    e
}
pub(crate) fn rich_element<'a, A>(v: PreparedRich<'a, A>) -> Element<'a, A> {
    base("RichText", Content::Rich(v)).shrink(1.)
}
pub fn column<'a, A>() -> Element<'a, A> {
    let mut e = base("Column", Content::Group);
    e.style.flex_direction = tf::FlexDirection::Column;
    e.align(Cross::Stretch)
}
pub fn card<'a, A>() -> Element<'a, A> {
    let mut e = column().padding(16.).radius(18.);
    e.kind = "Card";
    e.explicit = Overrides::default();
    e.bg = Background::Card;
    e
}
pub fn grid<'a, A>(columns: u16) -> Element<'a, A> {
    let mut e = base("Grid", Content::Group);
    e.style.display = tf::Display::Grid;
    e.style.grid_template_columns = tf::evenly_sized_tracks(columns.max(1));
    e
}
/// A stack sizes to its largest child. Children can use align_self or pin.
pub fn stack<'a, A>() -> Element<'a, A> {
    let mut e = grid(1);
    e.kind = "Stack";
    e.style.grid_template_rows = tf::evenly_sized_tracks(1);
    e.style.justify_items = tf::AlignItems::CENTER;
    e.align(Cross::Center)
}
pub fn space<'a, A>() -> Element<'a, A> {
    base("Space", Content::Group)
}
pub fn spacer<'a, A>() -> Element<'a, A> {
    space().flex(1.)
}
pub fn text<'a, A>(label: impl Into<String>) -> Element<'a, A> {
    base(
        "Text",
        Content::Label(Label {
            role: crate::TextRole::Body,
            explicit_font: false,
            explicit_size: false,
            explicit_weight: false,
            measured: None,
            text: label.into(),
            font: font(14.),
            max: None,
            height: None,
            prepared: None,
            indexed: Default::default(),
        }),
    )
    .shrink(1.)
}
pub fn picture<'a, A>(image: &Image) -> Element<'a, A> {
    base(
        "Image",
        Content::Image(image.clone(), ImageFit::Stretch, pt(0.5, 0.5)),
    )
    .size(image.width as f32, image.height as f32)
}
/// The drawing closure sees the content box and can bind nested actions.
pub fn canvas<'a, A>(draw: impl Fn(&mut Scene<A>, Rect, Response) + 'a) -> Element<'a, A> {
    base("Canvas", Content::Canvas(Rc::new(draw)))
}
pub fn field<'a, A>(
    id: A,
    value: impl Into<String>,
    hint: impl Into<String>,
    style: FieldStyle,
) -> Element<'a, A> {
    base(
        "Field",
        Content::Field(id, value.into(), hint.into(), style),
    )
    .height(44.)
}
/// A field which takes its font, colors, border and shape from the current theme.
pub fn input<'a, A>(id: A, value: impl Into<String>, hint: impl Into<String>) -> Element<'a, A> {
    let mut e = field(
        id,
        value,
        hint,
        FieldStyle {
            bg: Color::CLEAR,
            ink: Color::CLEAR,
            hint: Color::CLEAR,
            border: Color::CLEAR,
            font: font(14.),
            radius: 12.,
        },
    );
    e.auto_field = true;
    e.radius = 12.;
    e
}
pub fn button<'a, A>(id: A, label: impl Into<String>) -> Element<'a, A> {
    let label = label.into();
    let mut e = row()
        .child(text(&label).medium())
        .justify(Pack::Center)
        .padding((16., 9.))
        .min_height(38.)
        .radius(100.)
        .on_click(id, label)
        .press_scale(0.97);
    e.bg = Background::Accent;
    e.kind = "Button";
    e.explicit = Overrides::default();
    e
}
pub fn toggle<'a, A>(id: A, on: bool, label: impl Into<String>) -> Element<'a, A> {
    base("Toggle", Content::Switch(on, None))
        .size(44., 26.)
        .default_radius(13.)
        .action(id, Role::Toggle(on), label)
}

impl<'a, A> Element<'a, A> {
    pub fn child(mut self, mut child: Self) -> Self {
        if self.kind == "Stack" {
            child.style.grid_column = tf::line(1);
            child.style.grid_row = tf::line(1)
        }
        self.children.push(child);
        self
    }
    pub fn children(mut self, list: impl IntoIterator<Item = Self>) -> Self {
        for item in list {
            self = self.child(item)
        }
        self
    }
    pub fn maybe(self, child: Option<Self>) -> Self {
        match child {
            Some(c) => self.child(c),
            None => self,
        }
    }
    pub fn when(self, condition: bool, change: impl FnOnce(Self) -> Self) -> Self {
        if condition {
            change(self)
        } else {
            self
        }
    }
    pub fn key(mut self, value: impl std::hash::Hash) -> Self {
        self.key = Some(hash(value));
        self
    }
    pub(crate) fn default_key(self, value: impl std::hash::Hash) -> Self {
        if self.key.is_none() {
            self.key(value)
        } else {
            self
        }
    }
    pub fn named(mut self, name: &'static str) -> Self {
        self.kind = name;
        self
    }
    /// Full access to the constraint solver for advanced layouts.
    pub fn constraints(mut self, change: impl FnOnce(&mut tf::Style)) -> Self {
        change(&mut self.style);
        self
    }
    pub fn width(mut self, v: f32) -> Self {
        self.style.size.width = tf::length(v.max(0.));
        self
    }
    pub fn height(mut self, v: f32) -> Self {
        self.style.size.height = tf::length(v.max(0.));
        self
    }
    pub fn min_width(mut self, v: f32) -> Self {
        self.style.min_size.width = tf::length(v.max(0.));
        self
    }
    pub fn min_height(mut self, v: f32) -> Self {
        self.explicit.min_height = true;
        self.style.min_size.height = tf::length(v.max(0.));
        self
    }
    pub fn max_width(mut self, v: f32) -> Self {
        self.style.max_size.width = tf::length(v.max(0.));
        self
    }
    pub fn max_height(mut self, v: f32) -> Self {
        self.style.max_size.height = tf::length(v.max(0.));
        self
    }
    pub fn size(self, w: f32, h: f32) -> Self {
        self.width(w).height(h)
    }
    pub fn square(self, n: f32) -> Self {
        self.size(n, n)
    }
    pub fn aspect(mut self, n: f32) -> Self {
        self.style.aspect_ratio = Some(n.max(0.001));
        self
    }
    pub fn fraction(mut self, x: f32, y: f32) -> Self {
        self.style.size = tf::Size {
            width: tf::percent(x),
            height: tf::percent(y),
        };
        self
    }
    pub fn fill_width(mut self) -> Self {
        self.style.size.width = tf::percent(1.);
        self
    }
    pub fn flex(mut self, n: f32) -> Self {
        self.style.flex_basis = tf::length(0.);
        self.grow(n).shrink(1.)
    }
    pub fn grow(mut self, n: f32) -> Self {
        self.style.flex_grow = n.max(0.);
        self
    }
    pub fn shrink(mut self, n: f32) -> Self {
        self.style.flex_shrink = n.max(0.);
        self
    }
    pub fn gap(self, gap: f32) -> Self {
        self.gaps(gap, gap)
    }
    pub fn gaps(mut self, x: f32, y: f32) -> Self {
        self.style.gap = tf::Size {
            width: tf::length(x),
            height: tf::length(y),
        };
        self
    }
    pub fn align(mut self, v: Cross) -> Self {
        self.style.align_items = v.into();
        self
    }
    pub fn align_self(mut self, v: Cross) -> Self {
        self.style.align_self = Some(v.into());
        self
    }
    pub fn justify(mut self, v: Pack) -> Self {
        self.style.justify_content = v.into();
        self
    }
    pub fn center(self) -> Self {
        self.align(Cross::Center).justify(Pack::Center)
    }
    pub fn padding(mut self, v: impl Into<Insets>) -> Self {
        self.explicit.padding = true;
        let p = v.into();
        self.style.padding = tf::Rect {
            top: tf::length(p.top),
            right: tf::length(p.right),
            bottom: tf::length(p.bottom),
            left: tf::length(p.left),
        };
        self
    }
    pub fn margin(mut self, v: impl Into<Insets>) -> Self {
        let p = v.into();
        self.style.margin = tf::Rect {
            top: tf::length(p.top),
            right: tf::length(p.right),
            bottom: tf::length(p.bottom),
            left: tf::length(p.left),
        };
        self
    }
    pub fn pin(mut self, x: f32, y: f32) -> Self {
        self.style.position = tf::Position::Absolute;
        self.style.inset.top = tf::length(y);
        self.style.inset.left = tf::length(x);
        self
    }
    pub fn span(mut self, cols: u16, rows: u16) -> Self {
        self.style.grid_column = tf::span(cols.max(1));
        self.style.grid_row = tf::span(rows.max(1));
        self
    }
    pub fn columns(mut self, n: u16) -> Self {
        self.style.grid_template_columns = tf::evenly_sized_tracks(n.max(1));
        self
    }
    pub fn font(mut self, font: Font) -> Self {
        if let Content::Label(t) = &mut self.content {
            t.explicit_font = true;
            t.font = font;
            t.prepared = None
        }
        self
    }
    pub fn text_size(mut self, size: f32) -> Self {
        if let Content::Label(t) = &mut self.content {
            t.explicit_size = true;
            t.font.size = size;
            t.prepared = None
        }
        self
    }
    pub fn bold(mut self) -> Self {
        if let Content::Label(t) = &mut self.content {
            t.explicit_weight = true;
            t.font.weight = 700;
            t.prepared = None
        }
        self
    }
    pub fn medium(mut self) -> Self {
        if let Content::Label(t) = &mut self.content {
            t.explicit_weight = true;
            t.font.weight = 600;
            t.prepared = None
        }
        self
    }
    pub fn wrap(mut self) -> Self {
        if let Content::Label(t) = &mut self.content {
            t.font.wrap = true;
            t.prepared = None
        } else {
            self.style.flex_wrap = tf::FlexWrap::Wrap
        }
        self
    }
    pub fn lines(mut self, n: usize) -> Self {
        if let Content::Label(t) = &mut self.content {
            t.max = Some(n);
            t.font.wrap = n > 1;
            t.prepared = None
        }
        self
    }
    pub fn line_height(mut self, h: f32) -> Self {
        if let Content::Label(t) = &mut self.content {
            t.height = Some(h);
            t.prepared = None
        }
        self
    }
    pub fn palette(mut self, v: Palette) -> Self {
        self.palette_override = Some(v);
        self
    }
    pub fn theme(mut self, v: impl Into<crate::Theme>) -> Self {
        self.design = Some(v.into());
        self
    }
    pub fn class(mut self, v: &'static str) -> Self {
        self.class = Some(v);
        self
    }
    pub fn typography(mut self, role: crate::TextRole) -> Self {
        if let Content::Label(t) = &mut self.content {
            t.role = role;
            t.prepared = None
        }
        self
    }
    pub fn heading(self) -> Self {
        self.typography(crate::TextRole::Heading)
    }
    pub fn caption(self) -> Self {
        self.typography(crate::TextRole::Caption)
    }
    pub fn code(self) -> Self {
        self.typography(crate::TextRole::Code)
    }
    pub(crate) fn resolve_layout(&mut self, theme: &crate::Theme) {
        let rule = theme.rule(self.kind, self.class);
        if !self.explicit.padding {
            if let Some(p) = rule.padding {
                self.style.padding = tf::Rect {
                    top: tf::length(p.top),
                    right: tf::length(p.right),
                    bottom: tf::length(p.bottom),
                    left: tf::length(p.left),
                }
            }
        }
        if !self.explicit.min_height {
            if let Some(h) = rule.min_height {
                self.style.min_size.height = tf::length(h)
            }
        }
    }
    pub fn secondary(mut self) -> Self {
        self.ink = Ink::Muted;
        self
    }
    pub fn accent(mut self) -> Self {
        self.ink = Ink::Accent;
        self
    }
    pub fn ink(mut self, c: Color) -> Self {
        self.ink = Ink::Solid(c);
        self
    }
    pub fn surface(mut self) -> Self {
        self.bg = Background::Surface;
        self
    }
    pub fn background(mut self, c: impl Into<Fill>) -> Self {
        self.bg = Background::Fill(c.into());
        self
    }
    /// Add a material between this component's background and children.
    /// Layout, corner radius, theme, focus and interactions stay intact.
    pub fn material(mut self, shader: crate::Shader) -> Self {
        self.material = Some(Box::new(shader));
        self
    }
    pub fn gradient(mut self, a: Color, b: Color) -> Self {
        self.bg = Background::Gradient(a, b);
        self
    }
    pub fn border(mut self, c: Color, width: f32) -> Self {
        self.border = Some((c, width));
        self
    }
    pub fn shadow(mut self, color: Color, blur: f32, lift: f32) -> Self {
        self.shadow = Some(Shadow { color, blur, lift });
        self
    }
    pub fn radius(mut self, n: f32) -> Self {
        self.explicit.radius = true;
        self.radius = n.max(0.);
        self
    }
    /// Set a shape fallback that a theme can override, for library components.
    pub fn default_radius(mut self, n: f32) -> Self {
        if !self.explicit.radius {
            self.radius = n.max(0.)
        }
        self
    }
    pub fn opacity(mut self, n: f32) -> Self {
        self.opacity = n;
        self
    }
    pub fn transform(mut self, v: Transform) -> Self {
        self.transform = self.transform.child(v);
        self
    }
    pub fn rotate(self, radians: f32) -> Self {
        self.transform(Transform::rotate(radians))
    }
    /// Float content in window space, even if the anchor lives in a
    /// clipped or transformed container. Omit the popup to close it.
    pub fn popup(mut self, p: crate::Popup<A>) -> Self {
        self.popup = Some(Rc::new(p));
        self
    }
    pub fn tooltip(self, label: impl Into<String>) -> Self {
        self.popup(crate::Popup::hint(label))
    }
    pub fn image_fit(mut self, mode: ImageFit) -> Self {
        if let Content::Image(_, fit, _) = &mut self.content {
            *fit = mode
        }
        self
    }
    /// Fractional alignment of a crop or of the picture inside a larger box.
    pub fn image_position(mut self, x: f32, y: f32) -> Self {
        if let Content::Image(_, _, position) = &mut self.content {
            *position = pt(x, y)
        }
        self
    }
    pub fn clip(mut self) -> Self {
        self.clip = true;
        self
    }
    pub fn scroll(mut self, id: A, offset: f32) -> Self {
        self.scroll = Some(Scroll {
            id,
            offset,
            thumb: None,
        });
        self.clip = true;
        self
    }
    /// Reserve a stable lane for a vertical scrollbar so the thumb
    /// cannot overlap text or the pointer target of a trailing control.
    pub fn scroll_gutter(mut self, width: f32) -> Self {
        self.style.overflow.y = taffy::Overflow::Scroll;
        self.style.scrollbar_width = width.max(0.);
        self
    }
    pub fn thumb(mut self, c: Color) -> Self {
        if let Some(s) = &mut self.scroll {
            s.thumb = Some(c)
        }
        self
    }
    pub fn action(mut self, id: A, role: Role, label: impl Into<String>) -> Self {
        self.interaction = Some(Interaction {
            id,
            role,
            label: label.into(),
        });
        self
    }
    /// Opt a text element into drag selection, keyboard navigation and copy.
    pub fn selectable(self, id: A) -> Self {
        assert!(
            matches!(&self.content, Content::Label(_)),
            "selectable() requires a text element"
        );
        self.action(id, Role::Selectable, String::new())
    }
    pub fn on_click(self, id: A, label: impl Into<String>) -> Self {
        self.action(id, Role::Button, label)
    }
    pub fn drag(self, id: A, label: impl Into<String>) -> Self {
        self.action(id, Role::Drag, label)
    }
    pub fn enabled(mut self, v: bool) -> Self {
        self.enabled = v;
        self
    }
    pub fn hover(mut self, c: Color) -> Self {
        self.hover = Some(c);
        self
    }
    pub fn pressed(mut self, c: Color) -> Self {
        self.pressed = Some(c);
        self
    }
    pub fn hover_scale(mut self, v: f32) -> Self {
        self.hover_scale = v;
        self
    }
    pub fn press_scale(mut self, v: f32) -> Self {
        self.press_scale = v;
        self
    }
    pub fn switch_colors(mut self, off: Color, on: Color) -> Self {
        if let Content::Switch(_, c) = &mut self.content {
            *c = Some((off, on))
        }
        self
    }
    pub fn spring(mut self, frequency: f32) -> Self {
        self.explicit.frequency = true;
        self.frequency = frequency;
        self
    }
    /// Paint behind the selected child of a row, column, stack or grid.
    /// Animate only the selection. Positions come from this frame's solved
    /// geometry, so scrolling, moving and resizing do not dislodge the mark.
    pub fn indicator(mut self, selected: usize, draw: impl Fn(&mut Scene<A>, Rect) + 'a) -> Self {
        if matches!(&self.content, Content::Group | Content::Indicator(..)) {
            self.content = Content::Indicator(selected, Rc::new(draw));
        }
        self
    }
    /// Match geometry across separate parts of a view by a stable identity.
    pub fn matched(mut self, id: impl std::hash::Hash) -> Self {
        self.matched = Some(hash(id));
        self
    }
    pub fn animate_color(mut self) -> Self {
        self.animate_color = true;
        self
    }
    pub fn bounds(&self) -> Rect {
        self.bounds
    }
    pub fn parts(&self) -> &[Self] {
        &self.children
    }
    pub fn view_port(&self) -> Option<Viewport> {
        self.scroll
            .as_ref()
            .map(|v| Viewport::new(self.bounds, v.offset, self.content_height))
    }
    pub fn by_key(&self, key: impl std::hash::Hash) -> Option<Rect> {
        fn find<A>(e: &Element<'_, A>, key: u64) -> Option<Rect> {
            if e.key == Some(key) {
                Some(e.bounds)
            } else {
                e.children.iter().find_map(|c| find(c, key))
            }
        }
        find(self, hash(key))
    }
    pub fn inspect(&self, mut visit: impl FnMut(Inspect)) {
        fn walk<A>(e: &Element<'_, A>, depth: usize, f: &mut impl FnMut(Inspect)) {
            f(Inspect {
                depth,
                kind: e.kind,
                identity: e.identity,
                bounds: e.bounds,
                interactive: e.interaction.is_some() || matches!(&e.content, Content::Field(..)),
            });
            for c in &e.children {
                walk(c, depth + 1, f)
            }
        }
        walk(self, 0, &mut visit)
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Inspect {
    pub depth: usize,
    pub kind: &'static str,
    pub identity: u64,
    pub bounds: Rect,
    pub interactive: bool,
}

impl<A: Clone + PartialEq> Element<'_, A> {
    /// Draw an already arranged tree. 'at' is the origin of the root in the scene.
    pub fn draw(&self, scene: &mut Scene<A>, at: Point) {
        let base = scene.theme().clone();
        self.render(scene, at, &base, base.colors().text, true)
    }
    fn render(
        &self,
        s: &mut Scene<A>,
        at: Point,
        inherited_theme: &crate::Theme,
        inherited: Color,
        enabled: bool,
    ) {
        let r = self.bounds.offset(at.x, at.y);
        if r.empty() {
            return;
        }
        let parent = self.design.as_ref().unwrap_or(inherited_theme);
        let local = self.palette_override.map(|p| parent.clone().palette(p));
        let theme = local.as_ref().unwrap_or(parent);
        let rule = theme.rule(self.kind, self.class);
        let t = theme.colors();
        let radius = if self.explicit.radius {
            self.radius
        } else {
            rule.radius
                .unwrap_or_else(|| theme.default_corner(self.radius))
        };
        let freq = if self.explicit.frequency {
            self.frequency
        } else {
            rule.frequency.unwrap_or(self.frequency)
        } * theme.speed();
        let hover_color = self.hover.or(rule.hover);
        let pressed_color = self.pressed.or(rule.pressed);
        let border = self.border.or(rule.border);
        let mut m = self.transform.around(pt(r.cx(), r.cy()));
        if let Some(key) = self.matched {
            let q = s.input.timeline.bounds(("geometry", key), r, freq);
            let origin = Transform::translate(q.x, q.y)
                .child(Transform::scale(q.w / r.w, q.h / r.h))
                .child(Transform::translate(-r.x, -r.y));
            m = origin.child(m);
        }
        if !s.visible(m.bounds(r)) {
            return;
        }
        let enabled = enabled && self.enabled;

        let ink = match self.ink {
            Ink::Inherit if rule.ink.is_some() => rule.ink.unwrap(),
            Ink::Inherit if matches!(self.bg, Background::Accent) => t.on_accent,
            Ink::Inherit if self.design.is_some() || local.is_some() => t.text,
            Ink::Inherit => inherited,
            Ink::Muted => t.muted,
            Ink::Accent => t.accent,
            Ink::Solid(c) => c,
        };
        let active = self.interaction.as_ref().filter(|_| enabled);
        let id = self.identity;
        let mut hover = 0.;
        let mut press = 0.;
        if let Some(a) = active {
            let hover_target = s.input.hover.as_ref() == Some(&a.id);
            let down = s.input.down.as_ref() == Some(&a.id);
            if hover_color.is_some() || self.hover_scale != 1. || self.kind == "Button" {
                hover = s
                    .input
                    .timeline
                    .spring((id, "hover"), hover_target as u8 as f32, freq);
            }
            if pressed_color.is_some() || self.press_scale != 1. || self.kind == "Button" {
                press =
                    s.input
                        .timeline
                        .spring((id, "press"), down as u8 as f32, 65. * theme.speed());
            }
            let z =
                (1. + (self.hover_scale - 1.) * hover + (self.press_scale - 1.) * press).max(0.01);
            if z != 1. {
                m = m.child(Transform::scale(z, z).around(pt(r.cx(), r.cy())))
            }
        }
        s.transform(m, |s| {
            s.opacity(self.opacity * if self.enabled { 1. } else { 0.48 }, |s| {
                let owner = s.hits.len();
                let response = active.map_or_else(Response::default, |a| {
                    s.interact(a.id.clone(), r, radius, a.role.clone(), &a.label)
                });
                let bg = match self.bg {
                    Background::Clear
                    | Background::Card
                    | Background::Accent
                    | Background::Surface
                        if rule.background.is_some() =>
                    {
                        rule.background.unwrap()
                    }
                    Background::Clear => Fill::Solid(Color::CLEAR),
                    Background::Fill(fill) => fill,
                    Background::Card => t.card.into(),
                    Background::Surface => t.surface.into(),
                    Background::Accent => t.accent.into(),
                    Background::Gradient(a, b) => {
                        Fill::Linear(pt(r.x, r.y), pt(r.right(), r.bottom()), a, b)
                    }
                };
                if let Some(sh) = self.shadow {
                    s.shadow(r, radius, sh.color, sh.blur, sh.lift);
                }
                if let Fill::Solid(mut c) = bg {
                    if self.animate_color {
                        c = s.input.timeline.color((id, "fill"), c, freq)
                    }
                    if hover > 0. {
                        let h = hover_color.unwrap_or_else(|| {
                            if self.kind == "Button" {
                                c.blend(ink, 0.09)
                            } else {
                                c
                            }
                        });
                        c = c.blend(h, hover);
                    }
                    if press > 0. {
                        c = c.blend(
                            pressed_color.unwrap_or_else(|| {
                                if self.kind == "Button" {
                                    c.blend(ink, 0.16)
                                } else {
                                    c
                                }
                            }),
                            press,
                        )
                    }
                    if c.3 > 0 {
                        s.fill(r, radius, c)
                    }
                } else {
                    s.fill(r, radius, bg)
                }
                if let Some(shader) = &self.material {
                    s.shader(r, (**shader).clone().rounded(radius))
                }
                let inner = self.padding.inside(r);
                let previous = (s.palette, s.ink, s.design.clone(), s.ring);
                s.palette = t;
                if self.design.is_some() || local.is_some() {
                    s.design = theme.clone();
                    s.ring = t.focus;
                }
                s.ink = ink;
                let paint = |s: &mut Scene<A>| {
                    match &self.content {
                        Content::Group | Content::Component(_) => {}
                        Content::Indicator(selected, draw) => {
                            if *selected < self.children.len() {
                                let last = self.children.len() - 1;
                                let index = s
                                    .input
                                    .timeline
                                    .spring(("indicator", id), *selected as f32, freq)
                                    .clamp(0., last as f32);
                                let i = index.floor() as usize;
                                let a = self.children[i].bounds;
                                let b = self.children[(i + 1).min(last)].bounds;
                                let mix = |a: f32, b: f32| a + (b - a) * index.fract();
                                let dy = self.scroll.as_ref().map_or(0., |v| {
                                    Viewport::new(r, v.offset, self.content_height).offset
                                });
                                let mark = rect(
                                    mix(a.x, b.x),
                                    mix(a.y, b.y),
                                    mix(a.w, b.w),
                                    mix(a.h, b.h),
                                )
                                .offset(at.x, at.y - dy);
                                if !mark.empty() {
                                    s.clipped(r, |s| draw(s, mark));
                                }
                            }
                        }
                        Content::Rich(v) => v.paint(s, inner, ink, enabled),
                        Content::Label(v) => {
                            if let Some(p) = &v.prepared {
                                if active.is_some_and(|a| a.role == Role::Selectable) {
                                    s.document(owner, inner, v.index(p, inner.w), ink)
                                } else {
                                    s.paragraph(inner, p, ink)
                                }
                            }
                        }
                        Content::Image(img, fit, position) => {
                            s.image_at(inner, img, *fit, *position, radius)
                        }
                        Content::Canvas(f) => f(s, inner, response),
                        Content::Field(a, value, hint, custom) => {
                            let resolved;
                            let style = if self.auto_field {
                                resolved = FieldStyle {
                                    bg: if rule.background.is_some() {
                                        Color::CLEAR
                                    } else {
                                        t.card
                                    },
                                    ink,
                                    hint: t.muted,
                                    border: rule.border.map_or(t.line, |v| v.0),
                                    font: theme.font(crate::TextRole::Body),
                                    radius,
                                };
                                &resolved
                            } else {
                                custom
                            };
                            if enabled {
                                s.field(a.clone(), inner, value, hint, *style)
                            } else {
                                s.fill(inner, style.radius, style.bg);
                                s.text(
                                    inner.pad(12., 0.),
                                    if value.is_empty() { hint } else { value },
                                    style.font,
                                    style.hint,
                                )
                            }
                        }
                        Content::Switch(on, colors) => {
                            let (off, on_c) = colors.unwrap_or((t.raised, t.accent));
                            let progress =
                                s.input
                                    .timeline
                                    .spring((id, "switch"), *on as u8 as f32, freq);
                            let bg = off.blend(on_c, progress);
                            let half = inner.h * 0.5;
                            let corner = radius.min(half);
                            s.fill(
                                inner,
                                corner,
                                if response.hovered {
                                    bg.blend(ink, 0.08)
                                } else {
                                    bg
                                },
                            );
                            let x = inner.x + half + (inner.w - inner.h) * progress;
                            let thumb =
                                |r: f32, dy: f32| rect(x - r, inner.cy() + dy - r, 2. * r, 2. * r);
                            s.fill(thumb(half - 2.25, 0.7), corner, rgb(0).alpha(0.1));
                            s.fill(thumb(half - 2.6, 0.), corner, rgb(0xffffff));
                        }
                    }
                    if let Some(v) = self.scroll.as_ref().filter(|_| enabled) {
                        let port = Viewport::new(r, v.offset, self.content_height);
                        s.scroll(
                            v.id.clone(),
                            port,
                            v.thumb.unwrap_or_else(|| t.muted.alpha(0.48)),
                            |s, v| {
                                for c in &self.children {
                                    c.render(s, pt(at.x, at.y - v.offset), theme, ink, enabled)
                                }
                            },
                        );
                    } else {
                        for c in &self.children {
                            c.render(s, at, theme, ink, enabled)
                        }
                    }
                };
                if self.clip {
                    s.clipped(r, paint)
                } else {
                    paint(s)
                }
                if let Some(p) = self.popup.as_ref().filter(|_| enabled) {
                    let mut hot = response;
                    if let Some(help) = &p.help {
                        if let Some(hit) = s
                            .hits
                            .get_mut(owner)
                            .filter(|h| h.label.as_str() != help.as_ref())
                        {
                            hit.description = Some(help.clone());
                        }
                        if let Some(pointer) = s.input.pointer {
                            hot.hovered &= s
                                .transform
                                .inverse()
                                .is_some_and(|m| r.inside_rounded(m.point(pointer), radius))
                        }
                    }
                    if active.is_none() && p.is_hint() {
                        hot.hovered = s.pointer().is_some_and(|v| {
                            r.inside_rounded(v, radius) && s.clip_bounds().contains(v)
                        });
                    }
                    if p.visible(hot, s.input.keyboard) {
                        s.defer(p.clone(), r, s.transform, theme, id)
                    }
                }
                (s.palette, s.ink, s.design, s.ring) = previous;
                if let Some((c, width)) = border {
                    if width > 0. {
                        s.outline(r, radius, width, c)
                    }
                }
            })
        });
    }
}
