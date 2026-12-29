use super::cache::{Images, LayoutKey, Layouts, ResourceStats, Shapes};
use crate::*;
use std::collections::HashMap;
use windows::{
    core::{Result, HSTRING},
    Win32::Graphics::{
        Direct2D::{Common::*, *},
        DirectWrite::*,
    },
};
use windows_numerics::{Matrix3x2, Vector2};

pub(super) fn color(c: Color) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: c.0 as f32 / 255.,
        g: c.1 as f32 / 255.,
        b: c.2 as f32 / 255.,
        a: c.3 as f32 / 255.,
    }
}
fn point(p: Point) -> Vector2 {
    Vector2 { X: p.x, Y: p.y }
}
fn bounds(r: Rect) -> D2D_RECT_F {
    D2D_RECT_F {
        left: r.x,
        top: r.y,
        right: r.right(),
        bottom: r.bottom(),
    }
}
fn rounded(r: Rect, radius: f32) -> D2D1_ROUNDED_RECT {
    let radius = radius.clamp(0., r.w.min(r.h).max(0.) * 0.5);
    D2D1_ROUNDED_RECT {
        rect: bounds(r),
        radiusX: radius,
        radiusY: radius,
    }
}

#[derive(Hash, PartialEq, Eq, Clone, Copy)]
pub(super) struct FormatKey(
    &'static str,
    u32,
    u16,
    Align,
    bool,
    bool,
    &'static str,
    u32,
    bool,
);
pub(super) struct Painter {
    pub shaders: super::shaders::Shaders,
    pub factory: ID2D1Factory1,
    write: IDWriteFactory,
    formats: HashMap<FormatKey, IDWriteTextFormat>,
    layouts: Layouts,
    images: Images,
    shapes: Shapes,
    pub stats: ResourceStats,
    stroke: ID2D1StrokeStyle,
}
impl Painter {
    pub unsafe fn new() -> Result<Self> {
        let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let write = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let base: &ID2D1Factory = &factory;
        let stroke = base.CreateStrokeStyle(
            &D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                lineJoin: D2D1_LINE_JOIN_ROUND,
                miterLimit: 10.,
                ..Default::default()
            },
            None,
        )?;
        Ok(Self {
            factory,
            shaders: Default::default(),
            write,
            stroke,
            formats: HashMap::new(),
            layouts: Layouts::default(),
            images: Images::default(),
            shapes: Shapes::default(),
            stats: ResourceStats::default(),
        })
    }
    pub fn purge(&mut self) {
        self.layouts = Layouts::default();
        self.images = Images::default();
        self.shapes = Shapes::default();
        self.stats.image_bytes = 0;
        self.shaders.purge();
    }
    unsafe fn layout(
        &mut self,
        value: &str,
        f: Font,
        r: Rect,
        editing: bool,
    ) -> Result<IDWriteTextLayout> {
        let key = || {
            FormatKey(
                f.family,
                f.size.to_bits(),
                f.weight,
                f.align,
                f.wrap,
                editing,
                f.locale,
                f.letter_spacing.to_bits(),
                f.rtl,
            )
        };
        let cache_key = (!editing && value.len() < 4096)
            .then(|| LayoutKey(key(), r.w.to_bits(), r.h.to_bits()));
        if let Some(v) = cache_key.and_then(|k| self.layouts.get(k, value)) {
            self.stats.layout_hits += 1;
            return Ok(v);
        }
        if !self.formats.contains_key(&key()) {
            let format = self.write.CreateTextFormat(
                &HSTRING::from(f.family),
                None,
                DWRITE_FONT_WEIGHT(f.weight.into()),
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                f.size,
                &HSTRING::from(f.locale),
            )?;
            super::shape::configure(&self.write, &format, f)?;
            format.SetTextAlignment(match f.align {
                Align::Start => DWRITE_TEXT_ALIGNMENT_LEADING,
                Align::End => DWRITE_TEXT_ALIGNMENT_TRAILING,
                Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
            })?;
            format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            format.SetWordWrapping(if f.wrap {
                DWRITE_WORD_WRAPPING_WRAP
            } else {
                DWRITE_WORD_WRAPPING_NO_WRAP
            })?;
            if !editing {
                let ellipsis = self.write.CreateEllipsisTrimmingSign(&format)?;
                format.SetTrimming(
                    &DWRITE_TRIMMING {
                        granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                        ..Default::default()
                    },
                    &ellipsis,
                )?;
            }
            if self.formats.len() >= 128 {
                self.formats.clear()
            }
            self.formats.insert(key(), format);
        }
        let format = &self.formats[&key()];
        let text: Vec<u16> = value.encode_utf16().collect();
        let layout = self.write.CreateTextLayout(
            &text,
            format,
            if editing { 1_000_000. } else { r.w.max(1.) },
            r.h.max(1.),
        )?;
        super::shape::spacing(&layout, f, text.len())?;
        self.stats.text_layouts += 1;
        if let Some(k) = cache_key {
            self.layouts.insert(k, value.to_owned(), layout.clone());
        }
        Ok(layout)
    }
    unsafe fn pos(layout: &IDWriteTextLayout, i: u32) -> f32 {
        let (mut x, mut y) = (0., 0.);
        let mut hit = DWRITE_HIT_TEST_METRICS::default();
        let _ = layout.HitTestTextPosition(i, false, &mut x, &mut y, &mut hit);
        x
    }
    pub unsafe fn edit_hit(&mut self, value: &str, f: Font, r: Rect, x: f32, caret: u32) -> u32 {
        let Ok(layout) = self.layout(value, f, r, true) else {
            return caret;
        };
        let shift = (Self::pos(&layout, caret) - r.w + 3.).max(0.);
        let (mut trailing, mut inside) = (Default::default(), Default::default());
        let mut hit = DWRITE_HIT_TEST_METRICS::default();
        if layout
            .HitTestPoint(
                x - r.x + shift,
                r.h * 0.5,
                &mut trailing,
                &mut inside,
                &mut hit,
            )
            .is_err()
        {
            return caret;
        }
        hit.textPosition + if trailing.as_bool() { hit.length } else { 0 }
    }
    pub unsafe fn caret_x(&mut self, value: &str, f: Font, r: Rect, caret: u32) -> f32 {
        self.layout(value, f, r, true)
            .map(|l| Self::pos(&l, caret).min(r.w - 3.) + r.x)
            .unwrap_or(r.x)
    }
    unsafe fn path(&mut self, path: &Path) -> Result<ID2D1PathGeometry> {
        let key = Shapes::key(path);
        if let Some(g) = key.and_then(|k| self.shapes.get(k, path)) {
            self.stats.geometry_hits += 1;
            return Ok(g);
        }
        let factory: &ID2D1Factory = &self.factory;
        let g = factory.CreatePathGeometry()?;
        let s = g.Open()?;
        // The same nonzero winding rule as Path::contains and interact_path.
        s.SetFillMode(D2D1_FILL_MODE_WINDING);
        let mut open = false;
        for op in &path.0 {
            match *op {
                PathOp::Move(p) => {
                    if open {
                        s.EndFigure(D2D1_FIGURE_END_OPEN)
                    }
                    s.BeginFigure(point(p), D2D1_FIGURE_BEGIN_FILLED);
                    open = true;
                }
                PathOp::Line(p) if open => s.AddLine(point(p)),
                PathOp::Quad(c, p) if open => {
                    s.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                        point1: point(c),
                        point2: point(p),
                    })
                }
                PathOp::Cubic(a, b, p) if open => s.AddBezier(&D2D1_BEZIER_SEGMENT {
                    point1: point(a),
                    point2: point(b),
                    point3: point(p),
                }),
                PathOp::Close if open => {
                    s.EndFigure(D2D1_FIGURE_END_CLOSED);
                    open = false;
                }
                _ => {}
            }
        }
        if open {
            s.EndFigure(D2D1_FIGURE_END_OPEN)
        }
        s.Close()?;
        self.stats.geometries += 1;
        if let Some(k) = key {
            self.shapes.insert(k, path.clone(), g.clone())
        }
        Ok(g)
    }
    unsafe fn layer(
        &mut self,
        rt: &ID2D1RenderTarget,
        brush: &ID2D1SolidColorBrush,
        layer: &Layer,
    ) -> Result<()> {
        let r = layer.bounds;
        brush.SetOpacity(layer.opacity);
        let material = |fill: Fill| -> Result<ID2D1Brush> {
            use windows::core::Interface;
            match fill {
                Fill::Solid(c) => {
                    brush.SetColor(&color(c));
                    brush.cast()
                }
                Fill::Radial(area, offset, a, b) => {
                    let stops = rt.CreateGradientStopCollection(
                        &[
                            D2D1_GRADIENT_STOP {
                                position: 0.,
                                color: color(a),
                            },
                            D2D1_GRADIENT_STOP {
                                position: 0.42,
                                color: color(a.blend(b, 0.45)),
                            },
                            D2D1_GRADIENT_STOP {
                                position: 0.81,
                                color: color(a.blend(b, 0.92)),
                            },
                            D2D1_GRADIENT_STOP {
                                position: 1.,
                                color: color(b),
                            },
                        ],
                        D2D1_GAMMA_2_2,
                        D2D1_EXTEND_MODE_CLAMP,
                    )?;
                    let g = rt.CreateRadialGradientBrush(
                        &D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                            center: point(pt(area.cx(), area.cy())),
                            gradientOriginOffset: point(offset),
                            radiusX: (area.w * 0.5).max(0.01),
                            radiusY: (area.h * 0.5).max(0.01),
                        },
                        None,
                        &stops,
                    )?;
                    g.SetOpacity(layer.opacity);
                    g.cast()
                }
                Fill::Linear(p, q, a, b) => {
                    let stops = rt.CreateGradientStopCollection(
                        &[
                            D2D1_GRADIENT_STOP {
                                position: 0.,
                                color: color(a),
                            },
                            D2D1_GRADIENT_STOP {
                                position: 1.,
                                color: color(b),
                            },
                        ],
                        D2D1_GAMMA_2_2,
                        D2D1_EXTEND_MODE_CLAMP,
                    )?;
                    let gradient = rt.CreateLinearGradientBrush(
                        &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                            startPoint: point(p),
                            endPoint: point(q),
                        },
                        None,
                        &stops,
                    )?;
                    gradient.SetOpacity(layer.opacity);
                    gradient.cast()
                }
            }
        };
        match &layer.paint {
            Paint::Shader(shader) => match self.shaders.bitmap(rt, r, shader, layer.transform) {
                Ok(bitmap) => rt.DrawBitmap(
                    &bitmap,
                    Some(&bounds(r)),
                    layer.opacity,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    None,
                ),
                Err(_) => {
                    self.shaders.failures += 1;
                    brush.SetColor(&color(shader.fallback));
                    rt.FillRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: bounds(r),
                            radiusX: shader.radius,
                            radiusY: shader.radius,
                        },
                        brush,
                    );
                }
            },
            Paint::Box {
                radius,
                fill,
                stroke,
            } => {
                let b = material(*fill)?;
                if *stroke > 0. {
                    rt.DrawRoundedRectangle(
                        &rounded(r.inset(*stroke * 0.5), radius - stroke * 0.5),
                        &b,
                        *stroke,
                        None,
                    )
                } else {
                    rt.FillRoundedRectangle(&rounded(r, *radius), &b)
                }
            }
            Paint::Line(a, b, width, c) => {
                brush.SetColor(&color(*c));
                rt.DrawLine(point(*a), point(*b), brush, *width, &self.stroke)
            }
            Paint::Path(p, fill, width) => {
                let b = material(*fill)?;
                let g = self.path(p)?;
                if *width == 0. {
                    rt.FillGeometry(&g, &b, None)
                } else {
                    rt.DrawGeometry(&g, &b, *width, &self.stroke)
                }
            }
            Paint::Text {
                value,
                font,
                ink,
                edit,
                material: fill,
            } => {
                let layout = self.layout(value, *font, r, edit.is_some())?;
                let mut x = r.x;
                if let Some(sel) = edit {
                    rt.PushAxisAlignedClip(&bounds(r), D2D1_ANTIALIAS_MODE_ALIASED);
                    let left = Self::pos(&layout, sel.first);
                    let right = Self::pos(&layout, sel.last);
                    x -= (right - r.w + 3.).max(0.);
                    let y = r.cy() - font.size * 0.7;
                    if sel.first != sel.last {
                        brush.SetColor(&color(rgb(0x548fff).alpha(0.38)));
                        rt.FillRectangle(
                            &bounds(rect(
                                x + left.min(right),
                                y,
                                (left - right).abs(),
                                font.size * 1.4,
                            )),
                            brush,
                        )
                    } else if sel.caret_visible {
                        brush.SetColor(&color(*ink));
                        rt.FillRectangle(&bounds(rect(x + right, y, 1.3, font.size * 1.4)), brush)
                    }
                }
                let ink_brush = material(fill.unwrap_or(Fill::Solid(*ink)))?;
                rt.DrawTextLayout(
                    point(pt(x, r.y)),
                    &layout,
                    &ink_brush,
                    D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
                );
                if edit.is_some() {
                    rt.PopAxisAlignedClip()
                }
            }
            Paint::Image(v) => {
                let bitmap = self
                    .images
                    .resolve(rt, v, self.shaders.shared(), &mut self.stats)?;
                let mode = if v.nearest {
                    D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR
                } else {
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR
                };
                if v.radius > 0. {
                    let src = v.source_rect();
                    let (sx, sy) = (r.w / src.w, r.h / src.h);
                    let brush = rt.CreateBitmapBrush(
                        &bitmap,
                        Some(&D2D1_BITMAP_BRUSH_PROPERTIES {
                            extendModeX: D2D1_EXTEND_MODE_CLAMP,
                            extendModeY: D2D1_EXTEND_MODE_CLAMP,
                            interpolationMode: mode,
                        }),
                        Some(&D2D1_BRUSH_PROPERTIES {
                            opacity: layer.opacity,
                            transform: Matrix3x2 {
                                M11: sx,
                                M12: 0.,
                                M21: 0.,
                                M22: sy,
                                M31: r.x - src.x * sx,
                                M32: r.y - src.y * sy,
                            },
                        }),
                    )?;
                    rt.FillRoundedRectangle(&rounded(r, v.radius), &brush)
                } else {
                    let source = v.crop.map(bounds);
                    rt.DrawBitmap(
                        &bitmap,
                        Some(&bounds(r)),
                        layer.opacity,
                        mode,
                        source.as_ref().map(|r| r as *const _),
                    )
                }
            }
        }
        Ok(())
    }
    pub unsafe fn draw<A>(
        &mut self,
        rt: &ID2D1RenderTarget,
        scene: &Scene<A>,
        scale: f32,
        origin: Point,
        damage: Rect,
    ) -> Result<()> {
        rt.SetDpi(96. * scale, 96. * scale);
        let base = Matrix3x2::translation(origin.x / scale, origin.y / scale);
        rt.SetTransform(&base);
        rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        let brush = rt.CreateSolidColorBrush(&color(Color::CLEAR), None)?;
        rt.PushAxisAlignedClip(&bounds(damage), D2D1_ANTIALIAS_MODE_ALIASED);
        rt.Clear(Some(&color(Color::CLEAR)));
        let mut current = damage;
        let mut transform = Transform::IDENTITY;
        let mut result = Ok(());
        for layer in &scene.layers {
            if layer.extent().clip(damage).empty() {
                continue;
            }
            let clip = layer.clip.clip(damage);
            if current != clip {
                // All scene clips are in window space, independent of the
                // child transform used for a run of paths or text.
                if transform != Transform::IDENTITY {
                    rt.SetTransform(&base);
                    transform = Transform::IDENTITY;
                }
                if current != damage {
                    rt.PopAxisAlignedClip()
                }
                if clip != damage {
                    rt.PushAxisAlignedClip(&bounds(clip), D2D1_ANTIALIAS_MODE_ALIASED)
                }
                current = clip;
            }
            let m = layer.transform;
            if m != transform {
                transform = m;
                rt.SetTransform(&Matrix3x2 {
                    M11: m.xx,
                    M12: m.xy,
                    M21: m.yx,
                    M22: m.yy,
                    M31: m.dx + base.M31,
                    M32: m.dy + base.M32,
                });
            }
            result = self.layer(rt, &brush, layer);
            if result.is_err() {
                break;
            }
        }
        if transform != Transform::IDENTITY {
            rt.SetTransform(&base)
        }
        if current != damage {
            rt.PopAxisAlignedClip()
        }
        rt.PopAxisAlignedClip();
        result
    }
}
