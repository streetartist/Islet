//! DirectWrite only runs in the cold prepare path. Merge clusters with
//! Unicode extended graphemes so even emergency breaks preserve ZWJ emoji.
use crate::{text::Cluster, Font};
use std::{cell::RefCell, collections::HashMap};
use unicode_segmentation::UnicodeSegmentation;
use windows::{
    core::{Interface, Result, HSTRING},
    Win32::Graphics::DirectWrite::*,
};

struct Shaper {
    factory: IDWriteFactory,
    faces: HashMap<(&'static str, u32, u16, &'static str, bool, u32), (IDWriteTextFormat, f32)>,
}
pub(super) unsafe fn spacing(layout: &IDWriteTextLayout, f: Font, len: usize) -> Result<()> {
    if len > 0 && f.letter_spacing != 0. {
        let extended: IDWriteTextLayout1 = layout.cast()?;
        extended.SetCharacterSpacing(
            0.,
            f.letter_spacing,
            0.,
            DWRITE_TEXT_RANGE {
                startPosition: 0,
                length: len as u32,
            },
        )?;
    }
    Ok(())
}
pub(super) unsafe fn configure(
    factory: &IDWriteFactory,
    format: &IDWriteTextFormat,
    f: Font,
) -> Result<f32> {
    if f.rtl {
        format.SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT)?
    }
    let space = factory.CreateTextLayout(&[32u16], format, 2048., 2048.)?;
    spacing(&space, f, 1)?;
    let mut m = DWRITE_TEXT_METRICS::default();
    space.GetMetrics(&mut m)?;
    let interval = (8. * m.widthIncludingTrailingWhitespace).max(1.);
    format.SetIncrementalTabStop(interval)?;
    Ok(interval)
}
thread_local! {static SHAPER:RefCell<Option<Shaper>>=const{RefCell::new(None)};}
pub(crate) fn shape(s: &str, f: Font) -> Option<(Vec<Cluster>, f32, f32)> {
    SHAPER.with(|cell| unsafe {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            *slot = Some(Shaper {
                factory: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).ok()?,
                faces: HashMap::new(),
            });
        }
        slot.as_mut()?.prepare(s, f).ok().flatten()
    })
}
impl Shaper {
    unsafe fn prepare(&mut self, s: &str, f: Font) -> Result<Option<(Vec<Cluster>, f32, f32)>> {
        let key = (
            f.family,
            f.size.to_bits(),
            f.weight,
            f.locale,
            f.rtl,
            f.letter_spacing.to_bits(),
        );
        if !self.faces.contains_key(&key) {
            let face = self.factory.CreateTextFormat(
                &HSTRING::from(f.family),
                None,
                DWRITE_FONT_WEIGHT(f.weight.into()),
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                f.size,
                &HSTRING::from(f.locale),
            )?;
            // Stay in natural (DIP) measuring mode, as does the painter.
            face.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP)?;
            if self.faces.len() >= 128 {
                self.faces.clear()
            }
            let interval = configure(&self.factory, &face, f)?;
            self.faces.insert(key, (face, interval));
        }
        let utf16: Vec<_> = s.encode_utf16().collect();
        let (face, tab) = &self.faces[&key];
        let layout = self
            .factory
            .CreateTextLayout(&utf16, face, 1_000_000., 1_000_000.)?;
        spacing(&layout, f, utf16.len())?;
        let mut metrics = DWRITE_TEXT_METRICS::default();
        layout.GetMetrics(&mut metrics)?;
        let mut lines = vec![DWRITE_LINE_METRICS::default(); metrics.lineCount.max(1) as usize];
        let mut count = 0;
        layout.GetLineMetrics(Some(&mut lines), &mut count)?;
        let h = lines.iter().fold(0f32, |a, b| a.max(b.height));
        let mut clusters = vec![DWRITE_CLUSTER_METRICS::default(); utf16.len().max(1)];
        layout.GetClusterMetrics(Some(&mut clusters), &mut count)?;
        // Only request native bidi runs when the text needs them. Width
        // changes subsequently reorder the stored levels without DirectWrite.
        let mut bidi = Vec::new();
        if !utf16.is_empty()
            && (f.rtl
                || clusters[..count as usize]
                    .iter()
                    .any(|c| c._bitfield & 16 != 0))
        {
            let mut used = 0;
            let len = utf16.len() as u32;
            let _ = layout.HitTestTextRange(0, len, 0., 0., None, &mut used);
            if used > 0 {
                bidi.resize(used as usize, DWRITE_HIT_TEST_METRICS::default());
                if layout
                    .HitTestTextRange(0, len, 0., 0., Some(&mut bidi), &mut used)
                    .is_err()
                {
                    bidi.clear()
                } else {
                    bidi.truncate(used as usize);
                    bidi.sort_unstable_by_key(|r| r.textPosition)
                }
            }
        }
        let mut run = 0;
        let mut result = Vec::with_capacity(count as usize);
        let mut gs = s.grapheme_indices(true);
        let (mut units, mut needed, mut end, mut advance) = (0, 0, 0, 0.);
        for c in clusters.into_iter().take(count as usize) {
            units += usize::from(c.length);
            advance += c.width;
            while needed < units {
                let Some((pos, g)) = gs.next() else {
                    return Ok(None);
                };
                end = pos + g.len();
                needed += g.encode_utf16().count();
            }
            if units != needed {
                continue;
            }
            // DWRITE_CLUSTER_METRICS: canWrapLineAfter, isWhitespace, isNewline.
            let flags = c._bitfield;
            while run + 1 < bidi.len() && bidi[run + 1].textPosition < units as u32 {
                run += 1
            }
            let level = bidi
                .get(run)
                .map_or(u8::from(flags & 16 != 0), |r| r.bidiLevel.min(125) as u8);
            result.push(Cluster {
                end,
                advance,
                level,
                can_wrap: flags & 1 != 0,
                space: flags & 2 != 0,
                kind: if flags & 4 != 0 {
                    crate::SegmentKind::LineBreak
                } else {
                    crate::SegmentKind::Text
                },
            });
            advance = 0.;
        }
        Ok((end == s.len() && h > 0.).then_some((result, h, *tab)))
    }
}
