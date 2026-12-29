//! Per-cluster typography for animated headlines. The transformation keeps
//! combining marks, ligatures and joined emoji attached to the same glyph.
use crate::*;
#[derive(Debug, Clone, Copy)]
pub struct Glyph {
    pub index: usize,
    pub count: usize,
    pub bounds: Rect,
}
#[derive(Debug, Clone, Copy)]
pub struct Pose {
    pub offset: Point,
    pub rotation: f32,
    pub scale: Point,
    pub opacity: f32,
}
impl Default for Pose {
    fn default() -> Self {
        Self {
            offset: Point::default(),
            rotation: 0.,
            scale: pt(1., 1.),
            opacity: 1.,
        }
    }
}
impl Pose {
    pub fn matrix(self, pivot: Point) -> Transform {
        Transform::translate(self.offset.x, self.offset.y).child(
            Transform::rotate(self.rotation)
                .child(Transform::scale(self.scale.x, self.scale.y))
                .around(pivot),
        )
    }
}
impl<A: Clone + PartialEq> Scene<A> {
    /// Lay out decorative type along a measured guide. Offset is measured
    /// along the path in logical pixels. Alignment is relative to its full length.
    pub fn text_on_path(
        &mut self,
        guide: &MeasuredPath,
        offset: f32,
        p: &Paragraph,
        ink: impl Into<Fill>,
    ) {
        let len = guide.length();
        if len <= 0. {
            return;
        }
        self.kinetic_text(rect(0., 0., len, p.leading()), p, ink, |g| {
            let center = pt(g.bounds.cx(), g.bounds.cy());
            let t = (center.x + offset) / len;
            if (0.0..=1.0).contains(&t) {
                if let Some((at, rotation)) = guide.pose(t) {
                    return Pose {
                        offset: pt(at.x - center.x, at.y - center.y),
                        rotation,
                        ..Default::default()
                    };
                }
            }
            Pose {
                opacity: 0.,
                ..Default::default()
            }
        })
    }
    /// Decorative single-line typography. For joining scripts, transform an
    /// entire shaped paragraph with Scene::transform to retain contextual forms.
    pub fn kinetic_text(
        &mut self,
        r: Rect,
        p: &Paragraph,
        ink: impl Into<Fill>,
        mut pose: impl FnMut(Glyph) -> Pose,
    ) {
        let ink = ink.into();
        let mut f = p.font();
        f.wrap = false;
        let mut x = match f.align {
            Align::Start => r.x,
            Align::Center => r.cx() - p.natural_width() * 0.5,
            Align::End => r.right() - p.natural_width(),
        };
        f.align = Align::Center;
        let start = x;
        for (index, c) in p.clusters().iter().enumerate() {
            let advance = p.advance(index, x - start);
            let area = rect(x, r.y, advance, r.h);
            x += advance;
            if c.kind != SegmentKind::Text {
                continue;
            }
            let v = pose(Glyph {
                index,
                count: p.clusters().len(),
                bounds: area,
            });
            let glyph = &p.text()[p.byte(index)..c.end];
            self.opacity(v.opacity, |s| {
                s.transform(v.matrix(pt(area.cx(), area.cy())), |s| {
                    s.text_fill(area.pad(-f.size * 0.33, 0.), glyph, f, ink)
                })
            })
        }
    }
}
