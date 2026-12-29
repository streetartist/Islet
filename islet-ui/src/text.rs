//! Shape once, reflow without touching a renderer. Indices are UTF-8 byte
//! offsets. A break must be both a glyph-cluster and a grapheme boundary.
use crate::{rect, Font, Rect};
use std::{borrow::Cow, cell::RefCell, collections::HashMap, ops::Range, sync::Arc};
use unicode_segmentation::UnicodeSegmentation;

thread_local! {static LOCALE:std::cell::Cell<&'static str>=const{std::cell::Cell::new("zh-CN")};}
/// Set the default locale for subsequently created fonts on this thread.
pub fn set_locale(v: &'static str) {
    LOCALE.with(|l| l.set(v))
}
pub(crate) fn locale() -> &'static str {
    LOCALE.with(std::cell::Cell::get)
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum WhiteSpace {
    Normal,
    #[default]
    PreWrap,
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum WordBreak {
    #[default]
    Normal,
    KeepAll,
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct TextOptions {
    pub white_space: WhiteSpace,
    pub word_break: WordBreak,
}
impl TextOptions {
    pub(crate) fn normalize(self, s: &str) -> std::borrow::Cow<'_, str> {
        use std::borrow::Cow;
        match self.white_space {
            WhiteSpace::PreWrap if s.contains('\r') => {
                Cow::Owned(s.replace("\r\n", "\n").replace('\r', "\n"))
            }
            WhiteSpace::PreWrap => Cow::Borrowed(s),
            WhiteSpace::Normal => {
                let mut result = String::with_capacity(s.len());
                let mut gap = false;
                for c in s.chars() {
                    if matches!(c, '\r' | '\n' | '\t' | ' ' | '\x0c') {
                        gap = !result.is_empty();
                        continue;
                    }
                    if gap {
                        result.push(' ');
                        gap = false
                    }
                    result.push(c)
                }
                Cow::Owned(result)
            }
        }
    }
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct LineCursor {
    pub(crate) index: usize,
    done: bool,
}
impl LineCursor {
    pub fn finished(&self) -> bool {
        self.done
    }
}
pub(crate) fn is_cjk(s: &str) -> bool {
    s.chars().next().is_some_and(|c|
    matches!(c as u32,0x2e80..=0x2fff|0x3040..=0x30ff|0x3100..=0x31ff|0x3400..=0x9fff|0xac00..=0xd7af|0xf900..=0xfaff|0x20000..=0x323af))
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextMetrics {
    pub width: f32,
    pub height: f32,
    pub lines: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextLine {
    pub bytes: Range<usize>,
    pub width: f32,
    /// Last visible row when line clamping was requested.
    pub truncated: bool,
    /// The last soft hyphen was selected as a visible line break.
    pub hyphenated: bool,
}
/// Native break units. A segment may contain multiple Unicode scalars,
/// for example a ligature, emoji sequence, or base plus combining marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SegmentKind {
    Text,
    Space,
    Tab,
    LineBreak,
    SoftHyphen,
    ZeroWidthSpace,
    NonBreakingSpace,
    WordJoiner,
}
#[derive(Debug, Clone, PartialEq)]
pub struct TextSegment<'a> {
    pub bytes: Range<usize>,
    pub text: &'a str,
    pub kind: SegmentKind,
    /// Natural advance before reflow. Tabs depend on the current pen position.
    pub advance: f32,
    pub break_after: bool,
    pub bidi_level: u8,
}
pub(crate) fn display_text(text: &str, hyphenated: bool) -> Cow<'_, str> {
    if !hyphenated && !text.contains(['\u{ad}', '\u{200b}']) {
        return Cow::Borrowed(text);
    }
    let mut clean = String::with_capacity(text.len());
    clean.extend(text.chars().filter(|c| !matches!(c, '\u{ad}' | '\u{200b}')));
    if hyphenated {
        clean.push('-')
    }
    Cow::Owned(clean)
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct Cluster {
    pub end: usize,
    pub advance: f32,
    pub can_wrap: bool,
    pub space: bool,
    pub kind: SegmentKind,
    pub level: u8,
}
#[derive(Debug)]
struct Run {
    value: Arc<str>,
    clusters: Box<[Cluster]>,
    line_height: f32,
    width: f32,
    min_width: f32,
    paragraphs: usize,
    native: bool,
    tab: f32,
    hyphen: f32,
    markers: bool,
}
/// Immutable and shareable. The font is stored alongside the shaped metrics.
/// Width, alignment and paint color do not enter the shaping cache.
#[derive(Clone, Debug)]
pub struct Paragraph {
    run: Arc<Run>,
    pub(crate) font: Font,
    line_height: f32,
    max_lines: usize,
    options: TextOptions,
}
impl PartialEq for Paragraph {
    fn eq(&self, rhs: &Self) -> bool {
        (Arc::ptr_eq(&self.run, &rhs.run) || self.run.value == rhs.run.value)
            && self.options == rhs.options
            && self.font == rhs.font
            && self.max_lines == rhs.max_lines
            && self.line_height == rhs.line_height
    }
}

#[derive(Clone, Copy, Eq, PartialEq, Hash)]
struct Face(&'static str, u32, u16, &'static str, bool, u32);
type Generation = HashMap<Face, HashMap<Arc<str>, Arc<Run>>>;
#[derive(Default)]
struct Cache {
    young: Generation,
    old: Generation,
    bytes: usize,
    hits: u64,
    shaped: u64,
}
thread_local! {static CACHE:RefCell<Cache>=RefCell::new(Cache::default());}
#[derive(Debug, Copy, Clone, Default)]
pub struct TextCacheStats {
    pub shaped: u64,
    pub hits: u64,
    pub entries: usize,
}
pub fn text_cache_stats() -> TextCacheStats {
    CACHE.with(|cache| {
        let c = cache.borrow();
        TextCacheStats {
            shaped: c.shaped,
            hits: c.hits,
            entries: c
                .young
                .values()
                .chain(c.old.values())
                .map(HashMap::len)
                .sum(),
        }
    })
}
pub fn clear_text_cache() {
    CACHE.with(|cache| *cache.borrow_mut() = Cache::default())
}

impl Cache {
    fn prepare(&mut self, value: &str, f: Font) -> Arc<Run> {
        let face = Face(
            f.family,
            f.size.to_bits(),
            f.weight,
            f.locale,
            f.rtl,
            f.letter_spacing.to_bits(),
        );
        if let Some(hit) = self.young.get(&face).and_then(|m| m.get(value)) {
            self.hits += 1;
            return hit.clone();
        }
        let run = if let Some(hit) = self.old.get_mut(&face).and_then(|m| m.remove(value)) {
            self.hits += 1;
            hit
        } else {
            let hyphen = if value.contains('\u{ad}') {
                self.prepare("-", f).width
            } else {
                0.
            };
            self.shaped += 1;
            Arc::new(Run::shape(value, f, hyphen))
        };
        const BUDGET: usize = 2 * 1024 * 1024;
        let cost = run.value.len() + std::mem::size_of_val(&*run.clusters) + 192;
        if cost <= BUDGET / 4 {
            if self.bytes + cost > BUDGET {
                self.old = std::mem::take(&mut self.young);
                self.bytes = 0;
            }
            self.bytes += cost;
            self.young
                .entry(face)
                .or_default()
                .insert(run.value.clone(), run.clone());
        }
        run
    }
}
impl Run {
    fn shape(value: &str, f: Font, hyphen: f32) -> Self {
        #[cfg(windows)]
        let shaped = crate::win::shape(value, f);
        #[cfg(not(windows))]
        let shaped: Option<(Vec<Cluster>, f32, f32)> = None;
        let native = shaped.is_some();
        let (mut clusters, line_height, tab) = shaped.unwrap_or_else(|| {
            // Headless fallback for platform-independent layout tests.
            let list = value
                .grapheme_indices(true)
                .map(|(i, g)| {
                    let newline = matches!(g, "\n" | "\r" | "\r\n");
                    let space = !newline && g.chars().all(char::is_whitespace);
                    Cluster {
                        end: i + g.len(),
                        advance: if newline {
                            0.
                        } else if g.is_ascii() {
                            f.size * 0.56
                        } else {
                            f.size
                        },
                        can_wrap: space || !g.is_ascii() || g == "-",
                        space,
                        kind: if newline {
                            SegmentKind::LineBreak
                        } else {
                            SegmentKind::Text
                        },
                        level: u8::from(f.rtl),
                    }
                })
                .collect();
            (list, (f.size * 1.45).ceil(), f.size * 4.48)
        });
        let (mut line, mut width, mut min_width, mut paragraphs) = (0f32, 0f32, 0f32, 1);
        let mut start = 0;
        let mut markers = false;
        for c in &mut clusters {
            use SegmentKind::*;
            c.kind = match &value[start..c.end] {
                "\t" => Tab,
                "\u{ad}" => SoftHyphen,
                "\u{200b}" => ZeroWidthSpace,
                "\u{2060}" | "\u{feff}" => WordJoiner,
                "\u{a0}" | "\u{202f}" => NonBreakingSpace,
                _ if c.kind == LineBreak => LineBreak,
                _ if c.space => Space,
                _ => Text,
            };
            c.space = matches!(c.kind, Space | Tab);
            match c.kind {
                SoftHyphen | ZeroWidthSpace => {
                    c.advance = 0.;
                    c.can_wrap = true;
                    markers = true
                }
                WordJoiner => {
                    c.advance = 0.;
                    c.can_wrap = false
                }
                NonBreakingSpace => c.can_wrap = false,
                _ => {}
            }
            if c.kind == LineBreak {
                width = width.max(line);
                line = 0.;
                paragraphs += 1
            } else {
                let advance = if c.kind == Tab && tab > 0. {
                    tab - line.rem_euclid(tab)
                } else {
                    c.advance
                };
                line += advance;
                min_width = min_width.max(advance)
            }
            start = c.end;
        }
        Self {
            value: value.into(),
            clusters: clusters.into_boxed_slice(),
            line_height: line_height.ceil().max(1.),
            width: width.max(line),
            min_width,
            paragraphs,
            native,
            tab,
            hyphen,
            markers,
        }
    }
}
impl Paragraph {
    pub fn prepare(value: &str, f: Font) -> Self {
        Self::with_options(value, f, TextOptions::default())
    }
    pub fn with_options(value: &str, f: Font, options: TextOptions) -> Self {
        let normalized = options.normalize(value);
        let run = CACHE.with(|c| c.borrow_mut().prepare(&normalized, f));
        Self {
            line_height: run.line_height,
            options,
            run,
            font: f,
            max_lines: if f.wrap { usize::MAX } else { 1 },
        }
    }
    pub fn text(&self) -> &str {
        &self.run.value
    }
    pub fn font(&self) -> Font {
        self.font
    }
    /// Iterate cached, grapheme-safe shaping units in logical order.
    pub fn segments(
        &self,
    ) -> impl ExactSizeIterator<Item = TextSegment<'_>> + DoubleEndedIterator + '_ {
        self.clusters().iter().enumerate().map(|(i, c)| {
            let bytes = self.byte(i)..c.end;
            TextSegment {
                text: &self.text()[bytes.clone()],
                bytes,
                kind: c.kind,
                advance: c.advance,
                break_after: self.break_after(i),
                bidi_level: c.level,
            }
        })
    }
    /// Original byte ranges and copied text keep discretionary marks. Use
    /// this accessor when drawing a line in a custom renderer.
    pub fn display_line(&self, line: &TextLine) -> Option<Cow<'_, str>> {
        let text = self.materialize(line)?;
        Some(if self.run.markers {
            display_text(text, line.hyphenated)
        } else {
            Cow::Borrowed(text)
        })
    }
    pub(crate) fn hyphen(&self) -> f32 {
        self.run.hyphen
    }
    pub(crate) fn has_markers(&self) -> bool {
        self.run.markers
    }
    pub fn native_metrics(&self) -> bool {
        self.run.native
    }
    pub fn natural_width(&self) -> f32 {
        self.run.width
    }
    pub fn min_width(&self) -> f32 {
        self.run.min_width
    }
    pub fn leading(&self) -> f32 {
        self.line_height
    }
    pub fn line_height(mut self, h: f32) -> Self {
        self.line_height = h.max(self.run.line_height);
        self
    }
    pub fn max_lines(mut self, n: usize) -> Self {
        self.max_lines = n.max(1);
        self
    }
    pub fn measure(&self, width: f32) -> TextMetrics {
        let width = width.max(0.);
        if self.max_lines == 1 || self.run.width <= width && self.run.paragraphs <= self.max_lines {
            let lines = self.run.paragraphs.min(self.max_lines);
            return TextMetrics {
                width: self.run.width.min(width),
                lines,
                height: self.line_height * lines as f32,
            };
        }
        let mut result = TextMetrics::default();
        self.flow(
            |_, _| (0., width),
            |line, _| {
                result.width = result.width.max(line.width.min(width));
                result.lines += 1;
            },
        );
        result.height = self.line_height * result.lines as f32;
        result
    }
    /// Greedy wrapping with native break opportunities. The shape callback
    /// provides (left, available width) for each line, e.g. around an avatar.
    /// No line strings, heap allocation or OS calls in the walker.
    pub fn flow(
        &self,
        mut shape: impl FnMut(usize, f32) -> (f32, f32),
        mut visit: impl FnMut(TextLine, Rect),
    ) {
        let mut cursor = LineCursor::default();
        let mut row = 0;
        while !cursor.done && row < self.max_lines {
            let y = row as f32 * self.line_height;
            let (left, span) = shape(row, y);
            let Some(mut line) = self.next_line(&mut cursor, span) else {
                break;
            };
            if !cursor.done && row + 1 == self.max_lines {
                line.truncated = true;
                if line.hyphenated {
                    line.hyphenated = false;
                    line.width -= self.hyphen()
                }
            }
            visit(line, rect(left, y, span.max(0.), self.line_height));
            row += 1;
        }
    }
    pub fn materialize(&self, line: &TextLine) -> Option<&str> {
        self.text().get(line.bytes.clone())
    }
    pub(crate) fn clusters(&self) -> &[Cluster] {
        &self.run.clusters
    }
    pub(crate) fn byte(&self, i: usize) -> usize {
        if i == 0 {
            0
        } else {
            self.clusters()[i - 1].end
        }
    }
    pub(crate) fn advance(&self, i: usize, x: f32) -> f32 {
        let c = self.clusters()[i];
        if c.kind == SegmentKind::Tab && self.run.tab > 0. {
            self.run.tab - x.rem_euclid(self.run.tab)
        } else {
            c.advance
        }
    }
    pub(crate) fn break_after(&self, i: usize) -> bool {
        let c = self.clusters()[i];
        if self.options.word_break == WordBreak::KeepAll
            && i + 1 < self.clusters().len()
            && is_cjk(&self.text()[self.byte(i)..])
            && is_cjk(&self.text()[c.end..])
        {
            return false;
        }
        c.can_wrap
    }
    /// The cursor survives column boundaries and changes of width. Never
    /// advance it past a line before you know that line fits the column.
    pub fn next_line(&self, cursor: &mut LineCursor, width: f32) -> Option<TextLine> {
        let cs = self.clusters();
        if cursor.done || cursor.index > cs.len() {
            return None;
        }
        let span = width.max(0.);
        let start = cursor.index;
        let (mut i, mut x, mut ink, mut end) = (start, 0f32, 0f32, start);
        let mut last_break = None;
        let mut hard = false;
        let mut hyphenated = false;
        while i < cs.len() {
            let c = cs[i];
            if c.kind == SegmentKind::LineBreak {
                hard = true;
                i += 1;
                break;
            }
            let next = x + self.advance(i, x);
            if !c.space && next > span + 0.001 && i > start && x > 0. {
                if let Some((after, visible, w, shy)) = last_break {
                    i = after;
                    end = visible;
                    ink = w;
                    hyphenated = shy;
                }
                break;
            }
            x = next;
            if !c.space {
                end = i + 1;
                ink = x
            }
            if self.break_after(i) && end > start && ink > 0. {
                let shy = c.kind == SegmentKind::SoftHyphen;
                let width = if shy { ink + self.hyphen() } else { ink };
                if !shy || width <= span + 0.001 {
                    last_break = Some((i + 1, end, width, shy))
                }
            }
            i += 1;
        }
        cursor.index = i;
        cursor.done = i == cs.len() && !hard;
        if self.options.white_space == WhiteSpace::PreWrap {
            end = i - hard as usize
        }
        Some(TextLine {
            bytes: self.byte(start)..self.byte(end),
            width: ink,
            truncated: false,
            hyphenated,
        })
    }
    /// Fill independent regions in reading order. The returned cursor can
    /// continue on a later page without rescanning the prefix.
    pub fn columns(
        &self,
        cursor: &mut LineCursor,
        regions: &[Rect],
        mut visit: impl FnMut(TextLine, Rect),
    ) {
        for r in regions {
            if r.w <= 0. || r.h < self.line_height {
                continue;
            }
            for i in 0..(r.h / self.line_height).floor() as usize {
                let Some(line) = self.next_line(cursor, r.w) else {
                    return;
                };
                visit(
                    line,
                    rect(
                        r.x,
                        r.y + i as f32 * self.line_height,
                        r.w,
                        self.line_height,
                    ),
                )
            }
        }
    }
    pub fn lines(&self, width: f32) -> Vec<TextLine> {
        let mut lines = Vec::new();
        self.flow(|_, _| (0., width), |line, _| lines.push(line));
        lines
    }
    /// Find a tighter width without increasing the line count.
    pub fn balanced_width(&self, max: f32) -> f32 {
        let mut hi = max.min(self.natural_width().ceil()).max(0.);
        let rows = self.measure(hi).lines;
        let mut lo = self.min_width().min(hi);
        for _ in 0..16 {
            if hi - lo < 0.5 {
                break;
            }
            let mid = (hi + lo) * 0.5;
            if self.measure(mid).lines > rows {
                lo = mid
            } else {
                hi = mid
            }
        }
        hi.ceil().min(max.max(0.))
    }
}

impl<A: Clone + PartialEq> crate::Scene<A> {
    pub fn paragraph(&mut self, r: Rect, p: &Paragraph, ink: crate::Color) {
        if !self.visible(r) {
            return;
        }
        let mut f = p.font;
        f.wrap = false;
        if p.max_lines == 1 && p.run.paragraphs == 1
            || p.run.paragraphs == 1 && p.natural_width() <= r.w
        {
            if p.has_markers() {
                self.text(r, display_text(p.text(), false), f, ink)
            } else {
                self.text(r, p.text(), f, ink)
            }
            return;
        }
        let dy = ((r.h - p.measure(r.w).height) * 0.5).max(0.);
        self.clipped(r, |s| {
            p.flow(
                |_, _| (0., r.w),
                |line, slot| {
                    let row = slot.offset(r.x, r.y + dy);
                    if s.visible(row) {
                        let part = p.display_line(&line).unwrap();
                        if line.truncated {
                            s.text(row, format!("{}…", part.trim_end()), f, ink);
                        } else {
                            s.text(row, part, f, ink)
                        }
                    }
                },
            )
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font;
    #[test]
    fn reflow_is_arithmetic_and_reuses_shaping() {
        clear_text_cache();
        let s = "AI Island · 正在连接 开发电脑 🧑‍💻 e\u{301} C:/MyProjects/long-file-name";
        let p = Paragraph::prepare(s, font(14.).wrap());
        #[cfg(windows)]
        assert!(p.native_metrics());
        for w in 1..500 {
            let w = w as f32;
            let lines = p.lines(w);
            assert_eq!(lines.len(), p.measure(w).lines);
            for l in lines {
                let t = &s[l.bytes];
                assert!(!t.starts_with(['\u{301}', '\u{200d}', '💻']), "{t:?}");
                assert!(!t.ends_with('\u{200d}'));
            }
        }
        let same = Paragraph::prepare(s, font(14.).center());
        assert_eq!(same.natural_width(), p.natural_width());
        assert_eq!(text_cache_stats().shaped, 1);
        assert_eq!(text_cache_stats().hits, 1);
        assert!(p.measure(160.).lines >= 2);
        assert_eq!(same.measure(160.).lines, 1);
    }
    #[test]
    fn respects_hard_breaks_and_variable_width() {
        let p = Paragraph::prepare("第一行\r\n第二行\n\n", font(15.).wrap());
        assert_eq!(
            p.lines(200.)
                .iter()
                .map(|l| &p.text()[l.bytes.clone()])
                .collect::<Vec<_>>(),
            vec!["第一行", "第二行", "", ""]
        );
        let mut count = 0;
        p.flow(
            |i, _| if i == 0 { (36., 18.) } else { (0., 240.) },
            |_, slot| {
                if count == 0 {
                    assert_eq!(slot.x, 36.)
                }
                count += 1;
            },
        );
        assert!(count >= 5);
        let p = p.max_lines(2);
        assert!(p.lines(140.)[1].truncated);
        assert_eq!(p.measure(140.).lines, 2);
    }
}
