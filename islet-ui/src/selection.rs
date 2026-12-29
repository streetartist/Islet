//! Optional read-only selection. Text editing continues to use the host
//! IME. Selection targets use their own local geometry and the scene's transform.
use crate::*;
use std::{ops::Range, rc::Rc};

#[derive(Clone, Debug)]
pub struct TextSelection<A> {
    id: A,
    paragraph: Paragraph,
    anchor: usize,
    head: usize,
    row: usize,
}
impl<A> TextSelection<A> {
    pub fn range(&self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }
    pub fn head(&self) -> usize {
        self.head
    }
    pub fn target(&self) -> &A {
        &self.id
    }
}
#[derive(Debug)]
pub(crate) struct Document {
    origin: Point,
    layout: Rc<ParagraphLayout>,
}
impl PartialEq for Document {
    fn eq(&self, other: &Self) -> bool {
        self.origin == other.origin
            && (Rc::ptr_eq(&self.layout, &other.layout)
                || self.layout.width() == other.layout.width()
                    && self.layout.paragraph() == other.layout.paragraph())
    }
}
impl Document {
    fn last(&self) -> usize {
        self.layout.rows().last().map_or(0, |r| r.line.bytes.end)
    }
    fn matches<A: PartialEq>(&self, id: &A, sel: &TextSelection<A>) -> bool {
        &sel.id == id
            && &sel.paragraph == self.layout.paragraph()
            && sel.head.max(sel.anchor) <= self.last()
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextMove {
    Previous,
    Next,
    Up,
    Down,
    LineStart,
    LineEnd,
    Start,
    End,
}
impl<A: Clone + PartialEq> Input<A> {
    fn set_range(&mut self, hit: &Hit<A>, anchor: usize, head: usize, row: usize) {
        let Some(doc) = &hit.document else { return };
        self.selection = Some(Rc::new(TextSelection {
            id: hit.id.clone(),
            paragraph: doc.layout.paragraph().clone(),
            anchor,
            head,
            row,
        }));
    }
    pub fn select_at(&mut self, hit: &Hit<A>, point: Point, extend: bool) {
        let Some(doc) = &hit.document else { return };
        let Some(transform) = hit.transform.inverse() else {
            return;
        };
        let local = transform.point(point);
        let pos = doc
            .layout
            .hit_test(pt(local.x - doc.origin.x, local.y - doc.origin.y));
        let start = self
            .selection
            .as_ref()
            .filter(|prev| extend && doc.matches(&hit.id, prev))
            .map_or(pos.byte, |prev| prev.anchor);
        self.set_range(hit, start, pos.byte, pos.row);
    }
    pub fn select_all(&mut self, hit: &Hit<A>) {
        if let Some(doc) = &hit.document {
            self.set_range(
                hit,
                0,
                doc.last(),
                doc.layout.rows().len().saturating_sub(1),
            )
        }
    }
    /// Resolve only against the current view. Recycled rows and changed
    /// text cannot copy content retained from an earlier frame.
    pub fn selected_text<'h>(&self, hit: &'h Hit<A>) -> Option<&'h str> {
        let d = hit.document.as_ref()?;
        let sel = self
            .selection
            .as_ref()
            .filter(|v| d.matches(&hit.id, v) && v.head != v.anchor)?;
        d.layout.paragraph().text().get(sel.range())
    }
    pub fn move_selection(&mut self, hit: &Hit<A>, motion: TextMove, extend: bool) {
        let Some(doc) = &hit.document else { return };
        let layout = &doc.layout;
        let rows = layout.rows();
        if rows.is_empty() {
            return;
        }
        let current = self.selection.as_ref().filter(|v| doc.matches(&hit.id, v));
        let head = current.map_or(0, |v| v.head);
        let anchor = current.map_or(0, |v| v.anchor);
        let row = layout.row_for(head, current.map(|v| v.row));
        let line = &rows[row].line;
        let clusters = layout.paragraph().clusters();
        let index = clusters.partition_point(|v| v.end <= head);
        let mut specific = None;
        let edge = match motion {
            TextMove::Start => 0,
            TextMove::End => doc.last(),
            TextMove::LineStart => {
                specific = Some(row);
                line.bytes.start
            }
            TextMove::LineEnd => {
                specific = Some(row);
                line.bytes.end
            }
            TextMove::Previous if !extend && head != anchor => head.min(anchor),
            TextMove::Next if !extend && head != anchor => head.max(anchor),
            TextMove::Previous => layout.paragraph().byte(index.saturating_sub(1)),
            TextMove::Next => clusters
                .get(index)
                .map_or(doc.last(), |v| v.end.min(doc.last())),
            TextMove::Up | TextMove::Down => {
                let next = if motion == TextMove::Up {
                    row.saturating_sub(1)
                } else {
                    (row + 1).min(rows.len() - 1)
                };
                let p = layout.caret_in(row, head);
                specific = Some(next);
                layout.hit_test(pt(p.x, rows[next].bounds.cy())).byte
            }
        };
        self.set_range(
            hit,
            if extend { anchor } else { edge },
            edge,
            layout.row_for(edge, specific),
        );
    }
}
impl ParagraphLayout {
    fn row_for(&self, byte: usize, prefer: Option<usize>) -> usize {
        if let Some(i) = prefer.filter(|&i| {
            self.rows()
                .get(i)
                .is_some_and(|l| l.line.bytes.start <= byte && byte <= l.line.bytes.end)
        }) {
            return i;
        }
        self.rows()
            .partition_point(|l| l.line.bytes.start <= byte)
            .saturating_sub(1)
    }
}
impl<A: Clone + PartialEq> Scene<A> {
    /// Paint, label and register a prepared paragraph in one call.
    pub fn selectable(
        &mut self,
        id: A,
        area: Rect,
        layout: Rc<ParagraphLayout>,
        ink: Color,
    ) -> Response {
        let before = self.hits.len();
        let response = self.interact(id, area, 0., Role::Selectable, String::new());
        self.document(before, area, layout, ink);
        response
    }
    pub(crate) fn document(
        &mut self,
        index: usize,
        area: Rect,
        layout: Rc<ParagraphLayout>,
        ink: Color,
    ) {
        let Some(hit) = self.hits.get_mut(index) else {
            return;
        };
        let origin = pt(area.x, area.y + ((area.h - layout.height()) / 2.).max(0.));
        let doc = Rc::new(Document { origin, layout });
        hit.label = doc.layout.paragraph().text()[..doc.last()].to_owned();
        hit.document = Some(doc.clone());
        let selected = self
            .input
            .selection
            .clone()
            .filter(|v| doc.matches(&hit.id, v));
        let keyboard = self.input.keyboard && self.input.focus.as_ref() == Some(&hit.id);
        let color = self.palette().accent;
        self.clipped(area, |s| {
            if let Some(range) = selected {
                let bytes = range.range();
                if bytes.is_empty() && keyboard {
                    let row = doc.layout.row_for(range.head, Some(range.row));
                    let r = doc
                        .layout
                        .caret_in(row, range.head)
                        .offset(origin.x, origin.y);
                    s.fill(r, 0., color)
                } else {
                    doc.layout.selection(bytes, |r| {
                        s.fill(r.offset(origin.x, origin.y), 1.5, color.alpha(0.28))
                    })
                }
            }
            doc.layout.draw(s, origin, ink);
        })
    }
}
