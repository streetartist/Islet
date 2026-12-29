//! Optional indexed geometry for editable or selectable paragraphs.
//! Reflow only reads the prepared advances and bidi levels. No native
//! handles or font calls live in this type.
use crate::{rect, Align, Color, Paragraph, Point, Rect, Scene, TextLine};
use std::ops::Range;

#[derive(Debug, Clone)]
pub struct LineBox {
    pub line: TextLine,
    pub bounds: Rect,
    cells: Range<usize>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextHit {
    /// A UTF-8 byte boundary in Paragraph::text(), after whitespace normalization.
    pub byte: usize,
    pub row: usize,
    pub inside: bool,
}
#[derive(Debug, Clone)]
struct Cell {
    bytes: Range<usize>,
    left: f32,
    right: f32,
    level: u8,
}
impl Cell {
    fn leading(&self) -> f32 {
        if self.level % 2 == 0 {
            self.left
        } else {
            self.right
        }
    }
    fn trailing(&self) -> f32 {
        if self.level % 2 == 0 {
            self.right
        } else {
            self.left
        }
    }
}
/// A reflowed paragraph with visual order, caret stops and selection spans.
/// Use Paragraph::flow for allocation-free measurement without hit testing.
#[derive(Clone, Debug)]
pub struct ParagraphLayout {
    paragraph: Paragraph,
    rows: Vec<LineBox>,
    cells: Vec<Cell>,
    width: f32,
}
impl Paragraph {
    pub fn layout(&self, width: f32) -> ParagraphLayout {
        let mut layout = ParagraphLayout {
            paragraph: self.clone(),
            rows: Vec::new(),
            cells: Vec::with_capacity(self.clusters().len()),
            width: width.max(0.),
        };
        layout.reflow(width);
        layout
    }
}
impl ParagraphLayout {
    pub fn rows(&self) -> &[LineBox] {
        &self.rows
    }
    pub fn height(&self) -> f32 {
        self.rows.len() as f32 * self.paragraph.leading()
    }
    pub fn width(&self) -> f32 {
        self.width
    }
    pub fn paragraph(&self) -> &Paragraph {
        &self.paragraph
    }
    /// Keep existing allocations when the container changes width.
    pub fn reflow(&mut self, width: f32) {
        self.rows.clear();
        self.cells.clear();
        let width = width.max(0.);
        self.width = width;
        let p = &self.paragraph;
        let clusters = p.clusters();
        let mut i = 0;
        let f = p.font();
        let base = u8::from(f.rtl);
        p.flow(
            |_, _| (0., width),
            |line, bounds| {
                let start = self.cells.len();
                while i < clusters.len() && clusters[i].end <= line.bytes.start {
                    i += 1
                }
                let mut advance = 0.;
                let mut highest = base;
                while i < clusters.len() && clusters[i].end <= line.bytes.end {
                    let c = clusters[i];
                    let step = if line.hyphenated && c.end == line.bytes.end {
                        p.hyphen()
                    } else {
                        p.advance(i, advance)
                    };
                    let level = if c.space && advance >= line.width - 0.001 {
                        base
                    } else {
                        c.level
                    };
                    highest = highest.max(level);
                    self.cells.push(Cell {
                        bytes: p.byte(i)..c.end,
                        left: 0.,
                        right: step,
                        level,
                    });
                    i += 1;
                    advance += step;
                }
                let end = self.cells.len();
                let cells = &mut self.cells[start..end];
                // Reorder from deepest embedding to the lowest odd level.
                for level in (1..=highest).rev() {
                    let mut pos = 0;
                    while pos < cells.len() {
                        if cells[pos].level < level {
                            pos += 1;
                            continue;
                        }
                        let first = pos;
                        while pos < cells.len() && cells[pos].level >= level {
                            pos += 1
                        }
                        cells[first..pos].reverse();
                    }
                }
                let slack = width - line.width;
                let mut x = match (f.align, f.rtl) {
                    (Align::Center, _) => slack * 0.5,
                    (Align::End, false) | (Align::Start, true) => slack,
                    _ => 0.,
                };
                if f.rtl {
                    x -= advance - line.width
                }
                for cell in cells {
                    cell.left = x;
                    x += cell.right;
                    cell.right = x;
                }
                self.rows.push(LineBox {
                    line,
                    bounds,
                    cells: start..end,
                });
            },
        );
    }
    /// Clamp to the nearest row and visual cluster. Half a cluster is the
    /// threshold for choosing its leading or trailing edge.
    pub fn hit_test(&self, p: Point) -> TextHit {
        let row = ((p.y / self.paragraph.leading()).floor() as usize)
            .min(self.rows.len().saturating_sub(1));
        let Some(line) = self.rows.get(row) else {
            return TextHit {
                byte: 0,
                row: 0,
                inside: false,
            };
        };
        let cells = &self.cells[line.cells.clone()];
        let i = cells
            .partition_point(|c| c.right <= p.x)
            .min(cells.len().saturating_sub(1));
        let Some(cell) = cells.get(i) else {
            return TextHit {
                byte: line.line.bytes.start,
                row,
                inside: false,
            };
        };
        let leading = (p.x < (cell.left + cell.right) * 0.5) == (cell.level % 2 == 0);
        let byte = if leading {
            cell.bytes.start
        } else {
            cell.bytes.end
        };
        let inside = line.bounds.contains(p) && p.x >= cell.left && p.x < cell.right;
        TextHit { byte, row, inside }
    }
    /// Downstream affinity at a soft wrap. Inside a cluster the caret
    /// snaps to its start, including emoji and combining sequences.
    pub fn caret(&self, byte: usize) -> Rect {
        let row = self
            .rows
            .partition_point(|line| line.line.bytes.start <= byte)
            .saturating_sub(1);
        self.caret_in(row, byte)
    }
    /// Preserve the line chosen by hit_test at a shared wrap boundary.
    pub fn caret_in(&self, row: usize, byte: usize) -> Rect {
        let Some(line) = self.rows.get(row) else {
            return Rect::default();
        };
        let mut x = match (self.paragraph.font().align, self.paragraph.font().rtl) {
            (Align::Center, _) => self.width * 0.5,
            (Align::End, false) | (Align::Start, true) => self.width,
            _ => 0.,
        };
        let index = byte.clamp(line.line.bytes.start, line.line.bytes.end);
        for c in &self.cells[line.cells.clone()] {
            if c.bytes.contains(&index) {
                x = c.leading();
                break;
            }
            if c.bytes.end == index {
                x = c.trailing()
            }
        }
        rect(x, line.bounds.y, 1., line.bounds.h)
    }
    /// Emit disjoint visual rectangles for one logical range, merging
    /// neighbouring glyphs and preserving gaps between bidi runs.
    pub fn selection(&self, bytes: Range<usize>, mut visit: impl FnMut(Rect)) {
        if bytes.is_empty() {
            return;
        }
        let first = self
            .rows
            .partition_point(|l| l.line.bytes.end <= bytes.start);
        for line in &self.rows[first..] {
            if line.line.bytes.start >= bytes.end {
                break;
            }
            let mut current: Option<Rect> = None;
            for cell in &self.cells[line.cells.clone()] {
                if cell.bytes.end <= bytes.start || cell.bytes.start >= bytes.end {
                    if let Some(r) = current.take() {
                        visit(r)
                    }
                    continue;
                }
                let left = cell.left.max(0.);
                let right = cell.right.min(self.width);
                if right <= left {
                    continue;
                }
                let r = current.get_or_insert_with(|| rect(left, line.bounds.y, 0., line.bounds.h));
                r.w = right - r.x;
            }
            if let Some(r) = current {
                visit(r)
            }
        }
    }
    /// Draw exactly the indexed line breaks, clipping to the supplied viewport.
    pub fn draw<A: Clone + PartialEq>(&self, scene: &mut Scene<A>, origin: Point, ink: Color) {
        let mut font = self.paragraph.font();
        font.wrap = false;
        scene.clipped(rect(origin.x, origin.y, self.width, self.height()), |s| {
            for r in &self.rows {
                let area = r.bounds.offset(origin.x, origin.y);
                if !s.visible(area) {
                    continue;
                }
                let value = self.paragraph.display_line(&r.line).unwrap();
                if r.line.truncated {
                    s.text(area, format!("{}…", value.trim_end()), font, ink)
                } else {
                    s.text(area, value, font, ink)
                }
            }
        })
    }
}
