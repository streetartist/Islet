//! Inline typography and exclusion flow. The same line walker drives
//! intrinsic measurement, layout, inline interaction and visible paint.
use crate::*;
use std::{ops::Range, rc::Rc, sync::Arc};

#[derive(Clone, Debug, PartialEq)]
pub struct TextSpan {
    pub text: String,
    pub font: Font,
    pub ink: Option<Color>,
    pub background: Option<Color>,
    pub padding: f32,
    pub atomic: bool,
    pub underline: bool,
}
impl TextSpan {
    pub fn new(text: impl Into<String>, font: Font) -> Self {
        Self {
            text: text.into(),
            font,
            ink: None,
            background: None,
            padding: 0.,
            atomic: false,
            underline: false,
        }
    }
    pub fn ink(mut self, c: Color) -> Self {
        self.ink = Some(c);
        self
    }
    pub fn background(mut self, c: Color) -> Self {
        self.background = Some(c);
        self
    }
    pub fn padding(mut self, n: f32) -> Self {
        self.padding = n.max(0.);
        self
    }
    pub fn atomic(mut self) -> Self {
        self.atomic = true;
        self
    }
    pub fn underline(mut self) -> Self {
        self.underline = true;
        self
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Contour {
    Rectangle,
    Ellipse,
    Path(Silhouette),
}
/// A float's x coordinate is measured from either margin, or centered.
/// Width is limited as a fraction of the available column to keep a lane open.
#[derive(Clone, Debug, PartialEq)]
pub struct Exclusion {
    pub size: Point,
    pub top: f32,
    pub align: Align,
    pub gap: f32,
    pub progress: f32,
    pub contour: Contour,
    pub fraction: f32,
    pub offset: f32,
}
impl Exclusion {
    pub fn new(align: Align, top: f32, w: f32, h: f32) -> Self {
        Self {
            size: pt(w.max(0.), h.max(0.)),
            top,
            align,
            gap: 10.,
            progress: 1.,
            contour: Contour::Rectangle,
            fraction: 0.5,
            offset: 0.,
        }
    }
    pub fn progress(mut self, p: f32) -> Self {
        self.progress = p.clamp(0., 1.);
        self
    }
    pub fn ellipse(mut self) -> Self {
        self.contour = Contour::Ellipse;
        self
    }
    pub fn silhouette(mut self, s: Silhouette) -> Self {
        self.contour = Contour::Path(s);
        self
    }
    pub fn path(self, path: &Path) -> Self {
        if let Some(s) = Silhouette::from_path(path) {
            self.silhouette(s)
        } else {
            self
        }
    }
    pub fn gap(mut self, p: f32) -> Self {
        self.gap = p.max(0.);
        self
    }
    pub fn offset(mut self, p: f32) -> Self {
        self.offset = p;
        self
    }
    pub fn max_fraction(mut self, f: f32) -> Self {
        self.fraction = f.clamp(0., 1.);
        self
    }
    pub fn bounds(&self, width: f32) -> Rect {
        let w = self.size.x.min(width * self.fraction) * self.progress;
        let h = self.size.y * self.progress;
        let x = match self.align {
            Align::Start => self.offset,
            Align::Center => (width - w) * 0.5 + self.offset,
            Align::End => width - w - self.offset,
        };
        rect(x, self.top, w, h)
    }
    fn interval(&self, width: f32, y: f32, line: f32) -> Option<(f32, f32)> {
        let r = self.bounds(width);
        if r.empty() {
            return None;
        }
        if let Contour::Path(ref s) = self.contour {
            return s
                .interval(r, y, y + line, self.gap * self.progress)
                .map(|(a, b)| (a.clamp(0., width), b.clamp(0., width)))
                .filter(|(a, b)| b > a);
        }
        let r = r.inset(-self.gap * self.progress);
        if y >= r.bottom() || y + line <= r.y {
            return None;
        }
        let half = match self.contour {
            Contour::Rectangle | Contour::Path(_) => r.w / 2.,
            Contour::Ellipse => {
                let dy = ((r.cy() - y).max(0.) - line).max(0.).max(y - r.cy());
                r.w * 0.5 * (1. - (2. * dy / r.h).powi(2)).max(0.).sqrt()
            }
        };
        Some(((r.cx() - half).max(0.), (r.cx() + half).min(width)))
    }
}
#[derive(Clone, Debug, PartialEq)]
struct Part {
    paragraph: Option<Paragraph>,
    pad: f32,
    height: f32,
    atomic: bool,
}
#[derive(Clone, Debug, PartialEq)]
struct Unit {
    item: usize,
    start: usize,
    end: usize,
    cluster: usize,
    advance: f32,
    space: bool,
    hard: bool,
    can_wrap: bool,
    tab: bool,
    cjk: bool,
    shy: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct InlineCursor {
    unit: usize,
    done: bool,
}
impl InlineCursor {
    pub fn finished(&self) -> bool {
        self.done
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct InlineLine {
    units: Range<usize>,
    pub width: f32,
    pub last: bool,
    pub hyphenated: bool,
    pub region: Rect,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Fragment {
    pub hyphenated: bool,
    pub item: usize,
    pub bytes: Range<usize>,
    pub bounds: Rect,
    pub gap_before: f32,
    pub gap_item: Option<usize>,
}
#[derive(Clone, Debug, PartialEq)]
struct Prepared {
    parts: Vec<Part>,
    units: Vec<Unit>,
    min: f32,
    natural: f32,
    height: f32,
    tallest: f32,
    white: WhiteSpace,
}

struct Band {
    after: InlineCursor,
    height: f32,
    skip: f32,
    width: f32,
    drew: bool,
}
/// Prepared paragraphs share the shaped buffers. Moving a float never
/// re-shapes text. Walking and measuring do not allocate per-line strings.
#[derive(Clone, Debug, PartialEq)]
pub struct InlineLayout {
    data: Arc<Prepared>,
    floats: Vec<Exclusion>,
    justify: bool,
    align: Align,
    min_lane: f32,
}
impl InlineLayout {
    pub fn natural_width(&self) -> f32 {
        self.data.natural
    }
    pub fn min_width(&self) -> f32 {
        self.data.min
    }
    /// Minimum row height. Individual rows can be taller to fit a large
    /// span or inline object. InlineLine::region carries the actual height.
    pub fn leading(&self) -> f32 {
        self.data.height
    }
    pub fn tallest_line(&self) -> f32 {
        self.data.tallest
    }
    fn variable(&self) -> bool {
        self.data.tallest > self.data.height
    }
    pub fn materialize(&self, f: &Fragment) -> Option<&str> {
        self.data
            .parts
            .get(f.item)?
            .paragraph
            .as_ref()?
            .text()
            .get(f.bytes.clone())
    }
    /// Materialize the painted string while retaining byte offsets into
    /// the unmodified span in Fragment::bytes.
    pub fn display_fragment(&self, f: &Fragment) -> Option<std::borrow::Cow<'_, str>> {
        let p = self.data.parts.get(f.item)?.paragraph.as_ref()?;
        let raw = p.text().get(f.bytes.clone())?;
        Some(if p.has_markers() {
            crate::text::display_text(raw, f.hyphenated)
        } else {
            std::borrow::Cow::Borrowed(raw)
        })
    }
    pub fn next_line(&self, cursor: &mut InlineCursor, width: f32) -> Option<InlineLine> {
        let units = &self.data.units;
        if cursor.done || cursor.unit > units.len() {
            return None;
        }
        let mut i = cursor.unit;
        if self.data.white == WhiteSpace::Normal {
            while i < units.len() && units[i].space {
                i += 1
            }
        }
        let start = i;
        let (mut end, mut x, mut ink, mut prev) = (start, 0f32, 0f32, None);
        let mut last_break = None;
        let mut hard = false;
        let mut hyphenated = false;
        while i < units.len() {
            let u = &units[i];
            let part = &self.data.parts[u.item];
            if u.hard {
                i += 1;
                hard = true;
                break;
            }
            let new = prev != Some(u.item);
            let pad = if new { 2. * part.pad } else { 0. };
            if new && part.atomic && i > start {
                last_break = Some((i, end, ink, false))
            }
            let adv = if u.tab {
                part.paragraph.as_ref().unwrap().advance(u.cluster, x)
            } else {
                u.advance
            };
            let next = x + adv + pad;
            if next > width.max(0.) + 0.001 && i > start && x > 0. && !u.space {
                if let Some((after, visible, w, shy)) = last_break {
                    i = after;
                    end = visible;
                    ink = w;
                    hyphenated = shy;
                }
                break;
            }
            prev = Some(u.item);
            x = next;
            i += 1;
            if !u.space {
                end = i;
                ink = x
            }
            if u.can_wrap && end > start && ink > 0. {
                let candidate = if u.shy {
                    ink + part.paragraph.as_ref().unwrap().hyphen()
                } else {
                    ink
                };
                if !u.shy || candidate <= width.max(0.) + 0.001 {
                    last_break = Some((i, end, candidate, u.shy))
                }
            }
        }
        if self.data.white == WhiteSpace::PreWrap {
            end = i - hard as usize
        }
        cursor.unit = i;
        cursor.done = i == units.len() && !hard;
        let mut height = self.leading();
        if self.variable() {
            for unit in &units[start..end] {
                height = height.max(self.data.parts[unit.item].height);
            }
            if hard && start == end {
                height = height.max(self.data.parts[units[i - 1].item].height)
            }
        }
        Some(InlineLine {
            units: start..end,
            width: ink,
            hyphenated,
            last: hard || cursor.done,
            region: rect(0., 0., width.max(0.), height),
        })
    }
    /// Emit one or several runs per y-band, excluding all intersecting
    /// intervals. No sorting or scratch buffers are required for simple floats.
    pub fn walk(&self, width: f32, mut visit: impl FnMut(&InlineLine)) -> TextMetrics {
        let w = width.max(0.);
        let frame = rect(0., 0., w, f32::INFINITY);
        let mut m = self.walk_region(&mut InlineCursor::default(), frame, frame, &mut visit);
        for f in &self.floats {
            let b = f.bounds(w);
            if !b.empty() {
                m.height = m.height.max(b.bottom());
                m.width = m.width.max(b.right())
            }
        }
        m
    }
    /// Flow across regions on one page, in the supplied order. Regions and
    /// emitted line boxes use page coordinates. Floats are relative to the
    /// frame and may straddle a gutter. Resume the cursor on the next page.
    pub fn columns(
        &self,
        cursor: &mut InlineCursor,
        frame: Rect,
        regions: &[Rect],
        mut visit: impl FnMut(&InlineLine),
    ) {
        for area in regions {
            if cursor.done {
                return;
            }
            let column = area.clip(frame);
            if !column.empty() {
                self.walk_region(cursor, frame, column, &mut visit);
            }
        }
    }
    /// Find the shortest common column height that fits all remaining
    /// fragments, preserving individual height limits. No new buffers or
    /// shaping passes. Returns false without modifying the page if it overflows.
    pub fn balance_columns(&self, cursor: InlineCursor, frame: Rect, columns: &mut [Rect]) -> bool {
        let step = if self.variable() { 1. } else { self.leading() };
        if !step.is_finite() || step <= 0. {
            return false;
        }
        let mut hi = columns
            .iter()
            .map(|c| (c.h.min(frame.h) / step).ceil() as usize)
            .max()
            .unwrap_or(0);
        let fits = |rows: usize| {
            let mut cur = cursor;
            for column in columns.iter() {
                if cur.done {
                    break;
                }
                let mut r = *column;
                r.h = r.h.min(rows as f32 * step);
                let a = r.clip(frame);
                if !a.empty() {
                    self.walk_region(&mut cur, frame, a, &mut |_| {});
                }
            }
            cur.finished()
        };
        if !fits(hi) {
            return false;
        }
        let mut lo = 0;
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if fits(mid) {
                hi = mid
            } else {
                lo = mid + 1
            }
        }
        for region in columns {
            region.h = region.h.min(hi as f32 * step)
        }
        true
    }
    // A band may contain several lanes split by floats. Each lane begins at
    // the same y and excludes the full height occupied by the tallest member.
    fn band(
        &self,
        mut cursor: InlineCursor,
        frame: Rect,
        area: Rect,
        y: f32,
        step: f32,
        row_height: f32,
        visit: &mut impl FnMut(&InlineLine),
    ) -> Band {
        let w = area.w;
        let base = self.leading();
        let mut x = 0f32;
        let mut drew = false;
        let mut skip = base;
        let mut tallest = base;
        let mut max_width = 0f32;
        loop {
            let mut next = w;
            let mut blocked = x;
            for f in &self.floats {
                if let Some((l, r)) = f.interval(frame.w, area.y - frame.y + y, step) {
                    let a = l + frame.x - area.x;
                    let b = (r + frame.x - area.x).min(w);
                    if b <= x || a >= w {
                        continue;
                    }
                    if a <= x + 0.001 {
                        blocked = blocked.max(b)
                    } else {
                        next = next.min(a)
                    }
                    if a <= 0. && b >= w && matches!(f.contour, Contour::Rectangle) {
                        let until =
                            f.bounds(frame.w).bottom() + f.gap * f.progress + frame.y - area.y;
                        skip = skip.max(((until - y) / base).ceil() * base)
                    }
                }
            }
            if blocked > x {
                x = blocked;
                if x >= w {
                    break;
                }
                continue;
            }
            let lane = next - x;
            if lane + 0.001 >= self.min_width().max(self.min_lane) || lane >= w {
                if let Some(mut line) = self.next_line(&mut cursor, lane) {
                    drew = true;
                    tallest = tallest.max(line.region.h);
                    line.region = rect(area.x + x, area.y + y, lane, row_height);
                    max_width = max_width.max(x + line.width);
                    visit(&line);
                    if line.last {
                        break;
                    }
                }
            }
            if cursor.done || next >= w {
                break;
            }
            x = next;
        }
        Band {
            after: cursor,
            height: tallest,
            skip,
            width: max_width,
            drew,
        }
    }
    fn walk_region(
        &self,
        cursor: &mut InlineCursor,
        frame: Rect,
        area: Rect,
        visit: &mut impl FnMut(&InlineLine),
    ) -> TextMetrics {
        let step = self.leading();
        let mut m = TextMetrics::default();
        if !step.is_finite() || step <= 0. {
            return m;
        }
        while !cursor.done && m.height + step <= area.h + 0.001 {
            let y = m.height;
            if self.floats.is_empty() {
                // Plain paragraphs never need an extra pass. Commit the
                // cursor only if the whole row fits in this column.
                let mut after = *cursor;
                let Some(mut line) = self.next_line(&mut after, area.w) else {
                    break;
                };
                if y + line.region.h > area.h + 0.001 {
                    break;
                }
                line.region = line.region.offset(area.x, area.y + y);
                m.height += line.region.h;
                m.width = m.width.max(line.width);
                m.lines += 1;
                *cursor = after;
                visit(&line);
            } else {
                let mut probe = step;
                let mut height = step;
                if self.variable() {
                    // Increasing the exclusion height can only remove space.
                    // Stop once every lane fits the probed band. There are
                    // finitely many candidate heights in a prepared paragraph.
                    loop {
                        let trial = self.band(*cursor, frame, area, y, probe, probe, &mut |_| {});
                        height = trial.height;
                        if height <= probe {
                            break;
                        }
                        probe = height;
                    }
                    if y + height > area.h + 0.001 {
                        break;
                    }
                }
                let band = self.band(*cursor, frame, area, y, probe, height, visit);
                *cursor = band.after;
                m.width = m.width.max(band.width);
                if band.drew {
                    m.lines += 1;
                    m.height += height;
                } else {
                    m.lines = m.lines.saturating_add((band.skip / step).round() as usize);
                    m.height += band.skip;
                }
            }
            if m.height <= y || !m.height.is_finite() {
                break;
            }
        }
        m
    }
    pub fn measure(&self, width: f32) -> TextMetrics {
        self.walk(width, |_| {})
    }
    /// Return the individual color/link/image fragments of a line, and the
    /// source ownership of inter-word gaps. Cursive scripts stay in runs.
    pub fn fragments(&self, line: &InlineLine, mut visit: impl FnMut(Fragment)) {
        let units = &self.data.units[line.units.clone()];
        let plain_spaces = units.iter().filter(|u| u.space && !u.tab).count();
        let distribute = self.justify && !line.last;
        let between_cjk = distribute && plain_spaces == 0;
        let slots = if between_cjk {
            units.windows(2).filter(|p| p[0].cjk && p[1].cjk).count()
        } else {
            plain_spaces
        };
        let extra = if distribute && slots > 0 {
            ((line.region.w - line.width) / slots as f32).clamp(0., line.region.h * 0.91)
        } else {
            0.
        };
        let space = (line.region.w - line.width - extra * slots as f32).max(0.);
        let origin = line.region.x
            + match self.align {
                Align::Start => 0.,
                Align::Center => space / 2.,
                Align::End => space,
            };
        let mut i = 0;
        let mut x = 0f32;
        let mut gap = 0f32;
        let mut gap_item = None;
        let mut previous_item = None;
        while i < units.len() {
            let u = &units[i];
            if u.space && (extra > 0. || self.data.white == WhiteSpace::Normal || u.tab) {
                gap_item = Some(u.item);
                let adv = if u.tab {
                    self.data.parts[u.item]
                        .paragraph
                        .as_ref()
                        .unwrap()
                        .advance(u.cluster, x)
                } else {
                    u.advance + extra
                };
                gap += adv;
                x += adv;
                i += 1;
                continue;
            }
            let part = &self.data.parts[u.item];
            let start = i;
            let left = x;
            if previous_item != Some(u.item) {
                x += part.pad
            }
            loop {
                x += units[i].advance;
                i += 1;
                if i >= units.len()
                    || u.item != units[i].item
                    || units[i].tab
                    || units[i].start != units[i - 1].end
                    || (units[i].space
                        && (extra > 0.
                            || self.data.white == WhiteSpace::Normal
                                && part.paragraph.as_ref().is_none_or(|p| {
                                    &p.text()[units[i].start..units[i].end] != " "
                                })))
                    || (between_cjk && extra > 0. && units[i - 1].cjk && units[i].cjk)
                {
                    break;
                }
            }
            let end = i;
            let changes = units[i..]
                .iter()
                .find(|u| !u.space)
                .is_none_or(|v| v.item != u.item);
            if changes {
                x += part.pad
            }
            let hyphenated = line.hyphenated && i == units.len();
            if hyphenated {
                x += part.paragraph.as_ref().unwrap().hyphen()
            }
            visit(Fragment {
                hyphenated,
                item: u.item,
                bytes: units[start].start..units[end - 1].end,
                bounds: rect(
                    origin + left,
                    line.region.y,
                    (x - left).max(0.),
                    line.region.h,
                ),
                gap_before: gap,
                gap_item,
            });
            previous_item = Some(u.item);
            gap = 0.;
            gap_item = None;
            if between_cjk && i < units.len() && units[i - 1].cjk && units[i].cjk {
                x += extra;
                gap = extra;
                gap_item = Some(u.item)
            }
        }
    }
}

type Art<'a, A> = Rc<dyn Fn(&mut Scene<A>, Rect) + 'a>;
#[derive(Clone)]
enum Item<'a, A> {
    Run(TextSpan, Option<A>),
    Object {
        width: f32,
        height: f32,
        draw: Art<'a, A>,
    },
}
/// Rich text, inline objects and figures. Ordinary components can embed it
/// with into_element, or draw it directly against a precomputed text area.
#[derive(Clone)]
pub struct RichText<'a, A> {
    font: Font,
    options: TextOptions,
    leading: f32,
    items: Vec<Item<'a, A>>,
    figures: Vec<(Exclusion, Art<'a, A>)>,
    justify: bool,
    focus: Option<(Color, Color)>,
    min_lane: f32,
}
impl<'a, A> RichText<'a, A> {
    pub fn new(f: Font) -> Self {
        Self {
            font: f,
            options: TextOptions {
                white_space: WhiteSpace::Normal,
                ..Default::default()
            },
            leading: 0.,
            items: vec![],
            figures: vec![],
            justify: false,
            focus: None,
            min_lane: 0.,
        }
    }
    pub fn options(mut self, v: TextOptions) -> Self {
        self.options = v;
        self
    }
    pub fn line_height(mut self, h: f32) -> Self {
        self.leading = h;
        self
    }
    /// Skip narrow slivers next to a figure. An unobstructed line may
    /// still use the full column width on small screens.
    pub fn min_lane(mut self, dips: f32) -> Self {
        self.min_lane = dips.max(0.);
        self
    }
    pub fn justified(mut self) -> Self {
        self.justify = true;
        self
    }
    pub fn highlight(mut self, bg: Color, ink: Color) -> Self {
        self.focus = Some((bg, ink));
        self
    }
    pub fn text(self, s: impl Into<String>) -> Self {
        let f = self.font;
        self.span(TextSpan::new(s, f))
    }
    pub fn span(mut self, s: TextSpan) -> Self {
        self.items.push(Item::Run(s, None));
        self
    }
    pub fn link(mut self, id: A, s: impl Into<String>) -> Self {
        self.items
            .push(Item::Run(TextSpan::new(s, self.font).underline(), Some(id)));
        self
    }
    pub fn action(mut self, id: A, span: TextSpan) -> Self {
        self.items.push(Item::Run(span, Some(id)));
        self
    }
    pub fn inline(mut self, w: f32, h: f32, draw: impl Fn(&mut Scene<A>, Rect) + 'a) -> Self {
        self.items.push(Item::Object {
            width: w.max(0.),
            height: h.max(0.),
            draw: Rc::new(draw),
        });
        self
    }
    pub fn image(self, w: f32, h: f32, image: Image) -> Self
    where
        A: Clone + PartialEq,
    {
        self.inline(w, h, move |s, r| s.image(r, &image))
    }
    pub fn float(mut self, v: Exclusion, draw: impl Fn(&mut Scene<A>, Rect) + 'a) -> Self {
        self.figures.push((v, Rc::new(draw)));
        self
    }
    pub fn prepare(self) -> PreparedRich<'a, A> {
        let mut parts = Vec::with_capacity(self.items.len());
        let mut units: Vec<Unit> = Vec::new();
        let mut tallest = self.leading.max(1.);
        let mut shortest = f32::INFINITY;
        let mut minimum = 0f32;
        let normal = self.options.white_space == WhiteSpace::Normal;
        for (idx, item) in self.items.iter().enumerate() {
            let push = |units: &mut Vec<Unit>, advance: f32, end: usize| {
                units.push(Unit {
                    item: idx,
                    start: 0,
                    end,
                    cluster: 0,
                    advance,
                    space: false,
                    hard: false,
                    can_wrap: true,
                    tab: false,
                    cjk: false,
                    shy: false,
                })
            };
            match item {
                Item::Object {
                    width: w,
                    height: h,
                    ..
                } => {
                    parts.push(Part {
                        paragraph: None,
                        pad: 0.,
                        height: *h,
                        atomic: true,
                    });
                    push(&mut units, *w, 0);
                    minimum = minimum.max(*w);
                    tallest = tallest.max(*h);
                }
                Item::Run(span, _) => {
                    let para = Paragraph::prepare(&span.text, span.font.wrap());
                    tallest = tallest.max(para.leading());
                    shortest = shortest.min(para.leading());
                    if span.atomic {
                        push(&mut units, para.natural_width(), para.text().len());
                        minimum = minimum.max(para.natural_width() + 2. * span.padding);
                    } else {
                        minimum = minimum.max(para.min_width() + 2. * span.padding);
                        for (i, c) in para.clusters().iter().enumerate() {
                            let start = para.byte(i);
                            let v = &para.text()[start..c.end];
                            let white = matches!(v, " " | "\t" | "\n" | "\r" | "\r\n" | "\x0c");
                            if normal && white && units.last().is_none_or(|u| u.space) {
                                continue;
                            }
                            let prev = units.last().is_some_and(|u| u.cjk);
                            let cjk = crate::text::is_cjk(v);
                            if cjk && prev && self.options.word_break == WordBreak::KeepAll {
                                units.last_mut().unwrap().can_wrap = false
                            }
                            let advance = if normal && white && v != " " {
                                Paragraph::prepare(" ", span.font).natural_width()
                            } else {
                                c.advance
                            };
                            units.push(Unit {
                                item: idx,
                                start,
                                end: c.end,
                                cluster: i,
                                advance,
                                space: if normal { white } else { c.space },
                                shy: c.kind == SegmentKind::SoftHyphen,
                                hard: c.kind == SegmentKind::LineBreak && !normal,
                                can_wrap: c.can_wrap || white,
                                tab: !normal && v == "\t",
                                cjk,
                            })
                        }
                    }
                    parts.push(Part {
                        height: para.leading(),
                        paragraph: Some(para),
                        pad: span.padding,
                        atomic: span.atomic,
                    });
                }
            }
        }
        if normal && units.last().is_some_and(|u| u.space) {
            units.pop();
        }
        let mut natural = 0f32;
        let mut x = 0f32;
        let mut last = None;
        for u in &units {
            if u.hard {
                natural = natural.max(x);
                last = None;
                x = 0.;
                continue;
            }
            let part = &parts[u.item];
            if last != Some(u.item) {
                x += 2. * part.pad
            }
            x += if u.tab {
                part.paragraph.as_ref().unwrap().advance(u.cluster, x)
            } else {
                u.advance
            };
            last = Some(u.item);
        }
        if !shortest.is_finite() {
            shortest = parts.iter().map(|p| p.height).fold(tallest, f32::min);
        }
        let height = self.leading.max(shortest).max(1.);
        let layout = InlineLayout {
            data: Arc::new(Prepared {
                parts,
                units,
                min: minimum,
                natural: natural.max(x),
                height,
                tallest,
                white: self.options.white_space,
            }),
            floats: self.figures.iter().map(|v| v.0.clone()).collect(),
            justify: self.justify,
            align: self.font.align,
            min_lane: self.min_lane,
        };
        PreparedRich {
            layout,
            items: Rc::new(self.items),
            figures: self.figures.into_iter().map(|v| v.1).collect(),
            focus: self.focus,
        }
    }
    pub fn into_element(self) -> Element<'a, A> {
        self.prepare().into_element()
    }
}
#[derive(Clone)]
pub struct PreparedRich<'a, A> {
    layout: InlineLayout,
    items: Rc<Vec<Item<'a, A>>>,
    figures: Vec<Art<'a, A>>,
    focus: Option<(Color, Color)>,
}
impl<'a, A> PreparedRich<'a, A> {
    pub fn layout(&self) -> &InlineLayout {
        &self.layout
    }
    pub fn figure_mut(&mut self, i: usize) -> Option<&mut Exclusion> {
        self.layout.floats.get_mut(i)
    }
    pub fn into_element(self) -> Element<'a, A> {
        crate::element::rich_element(self)
    }
}
impl<A: Clone + PartialEq> PreparedRich<'_, A> {
    pub fn draw(&self, s: &mut Scene<A>, r: Rect, ink: Color) {
        self.paint(s, r, ink, true)
    }
    pub(crate) fn paint(&self, s: &mut Scene<A>, r: Rect, ink: Color, enabled: bool) {
        s.clipped(r, |s| {
            let full = rect(r.x, r.y, r.w, r.h + self.layout.tallest_line());
            self.layout
                .walk_region(&mut InlineCursor::default(), r, full, &mut |line| {
                    self.paint_line(s, line, ink, enabled)
                });
            self.figures(s, r)
        })
    }
    /// Paint the next page, advancing the cursor by complete lines only.
    /// The caller may retain the cursor for pagination or start over after a resize.
    pub fn draw_columns(
        &self,
        s: &mut Scene<A>,
        cursor: &mut InlineCursor,
        frame: Rect,
        columns: &[Rect],
        ink: Color,
    ) {
        for column in columns {
            if cursor.finished() {
                break;
            }
            let area = frame.clip(*column);
            if area.empty() {
                continue;
            }
            // Advance the cursor even if this column is outside the viewport.
            self.layout.walk_region(cursor, frame, area, &mut |line| {
                s.clipped(area, |s| self.paint_line(s, line, ink, true))
            });
        }
        s.clipped(frame, |s| self.figures(s, frame))
    }
    fn paint_line(&self, s: &mut Scene<A>, line: &InlineLine, ink: Color, enabled: bool) {
        if !s.visible(line.region) {
            return;
        }
        self.layout.fragments(line, |frag| {
            let mut b = frag.bounds;
            match &self.items[frag.item] {
                Item::Object { height, draw, .. } => draw(s, b.center(b.w, *height)),
                Item::Run(span, act) => {
                    let Some(label) = self.layout.display_fragment(&frag) else {
                        return;
                    };
                    let hot = if let Some(a) = act.as_ref().filter(|_| enabled) {
                        let v = s.interact(a.clone(), b, 2., Role::Link, &span.text);
                        v.hovered || v.pressed || v.focused && s.input.keyboard
                    } else {
                        false
                    };
                    let mut color = span.ink.unwrap_or(ink);
                    if hot {
                        let (bg, fg) = self.focus.unwrap_or((color, rgb(0xffffff)));
                        s.fill(b.pad(-1.5, 0.5), 2.5, bg);
                        color = fg;
                    } else if let Some(bg) = span.background {
                        s.fill(b.pad(0., 1.), 4., bg)
                    }
                    b = b.pad(span.padding, 0.);
                    let mut f = span.font;
                    f.wrap = false;
                    f.align = Align::Start;
                    // Subpixel advance widths can differ slightly when
                    // a run is isolated. Avoid ellipsizing the last glyph.
                    s.text(rect(b.x, b.y, b.w + 1., b.h), label, f, color);
                    if span.underline && !hot {
                        let y = b.cy() + f.size * 0.59;
                        s.line(pt(b.x, y), pt(b.right(), y), 1.2, color)
                    }
                }
            }
        })
    }
    fn figures(&self, s: &mut Scene<A>, r: Rect) {
        for (v, draw) in self.layout.floats.iter().zip(&self.figures) {
            let dest = v.bounds(r.w).offset(r.x, r.y);
            if !dest.empty() && s.visible(dest) {
                s.opacity(v.progress, |s| draw(s, dest))
            }
        }
    }
}
