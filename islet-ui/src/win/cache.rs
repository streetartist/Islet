//! Device-level caches must never share a bitmap across unrelated WIC
//! render targets. The resource domain is the host's D2D device.
use super::paint::FormatKey;
use crate::Image;
use std::{
    collections::HashMap,
    sync::{Arc, Weak},
};
use windows::{
    core::Result,
    Win32::Graphics::{
        Direct2D::{Common::D2D_SIZE_U, ID2D1Bitmap, ID2D1RenderTarget, D2D1_BITMAP_PROPERTIES},
        DirectWrite::IDWriteTextLayout,
    },
};

#[derive(Debug, Copy, Clone, Default)]
pub struct ResourceStats {
    pub layout_hits: u64,
    pub geometry_hits: u64,
    pub geometries: u64,
    pub text_layouts: u64,
    pub image_hits: u64,
    pub image_uploads: u64,
    pub image_bytes: u64,
    pub shader_hits: u64,
    /// 直接通过静态切片地址命中的程序查找次数，不含纹理内容命中。
    pub program_address_hits: u64,
    /// 首次遇到不同地址时，通过完整源码和字节码复用已有程序的次数。
    pub program_content_hits: u64,
    pub shader_bytes: u64,
    pub shader_allocations: u64,
    /// Material textures still held after the last completed pass.
    pub shader_targets: usize,
    pub shader_evictions: u64,
    /// Successfully loaded the shared vertex program from DXBC.
    pub vertex_baked: bool,
    /// Number of pixel programs loaded from supplied bytecode.
    pub baked_shaders: u64,
    /// HLSL compiler invocations on the active pipeline, including the vertex stage.
    pub runtime_compilations: u64,
    pub software_shaders: bool,
    pub surfaces: u64,
}
#[derive(Hash, Clone, Copy, PartialEq, Eq)]
pub(super) struct LayoutKey(pub FormatKey, pub u32, pub u32);
type Page = HashMap<LayoutKey, HashMap<String, IDWriteTextLayout>>;
#[derive(Default)]
pub(super) struct Layouts {
    recent: Page,
    older: Page,
    count: usize,
    bytes: usize,
}
impl Layouts {
    pub fn get(&mut self, k: LayoutKey, text: &str) -> Option<IDWriteTextLayout> {
        if let Some(layout) = self.recent.get(&k).and_then(|p| p.get(text)) {
            return Some(layout.clone());
        }
        let (value, layout) = self.older.get_mut(&k)?.remove_entry(text)?;
        self.insert(k, value, layout.clone());
        Some(layout)
    }
    pub fn insert(&mut self, k: LayoutKey, text: String, layout: IDWriteTextLayout) {
        // Bound both entry count and text length. Editing buffers bypass
        // this cache entirely. Promote still-visible rows between pages.
        if self.count >= 320 || self.bytes + text.len() > 256 * 1024 {
            self.older.clear();
            std::mem::swap(&mut self.older, &mut self.recent);
            self.bytes = 0;
            self.count = 0;
        }
        self.bytes += text.len();
        self.count += 1;
        self.recent.entry(k).or_default().insert(text, layout);
    }
}

struct Resident {
    owner: Weak<[u8]>,
    bitmap: ID2D1Bitmap,
    bytes: u64,
    tick: u64,
}
#[derive(Default)]
pub(super) struct Images {
    entries: HashMap<(usize, u32, u32), Resident>,
    clock: u64,
}
impl Images {
    pub unsafe fn resolve(
        &mut self,
        rt: &ID2D1RenderTarget,
        image: &Image,
        shared: bool,
        c: &mut ResourceStats,
    ) -> Result<ID2D1Bitmap> {
        const BUDGET: u64 = 32 * 1024 * 1024;
        let size = image.pixels.len() as u64;
        if image.width == 0
            || image.height == 0
            || image
                .width
                .checked_mul(image.height)
                .and_then(|n| n.checked_mul(4))
                .map(u64::from)
                != Some(size)
        {
            return Err(windows::core::Error::from(
                windows::Win32::Foundation::E_INVALIDARG,
            ));
        }
        let key = (image.pixels.as_ptr() as usize, image.width, image.height);
        let cache = shared && size <= BUDGET;
        if cache {
            self.clock = self.clock.wrapping_add(1);
            if let Some(item) = self.entries.get_mut(&key) {
                // A Weak keeps this allocation's address unique until eviction.
                item.tick = self.clock;
                c.image_hits += 1;
                return Ok(item.bitmap.clone());
            }
        }
        let bitmap = rt.CreateBitmap(
            D2D_SIZE_U {
                width: image.width,
                height: image.height,
            },
            Some(image.pixels.as_ptr().cast()),
            image.width * 4,
            &D2D1_BITMAP_PROPERTIES {
                pixelFormat: super::surface::pixel_format(),
                dpiX: 96.,
                dpiY: 96.,
            },
        )?;
        c.image_uploads += 1;
        if cache {
            if self.entries.len() >= 128 || c.image_bytes + size > BUDGET || self.clock % 64 == 0 {
                self.entries.retain(|_, v| {
                    if v.owner.strong_count() == 0 {
                        c.image_bytes -= v.bytes;
                        false
                    } else {
                        true
                    }
                });
            }
            while self.entries.len() >= 128 || c.image_bytes + size > BUDGET {
                let Some(oldest) = self
                    .entries
                    .iter()
                    .min_by_key(|(_, v)| v.tick)
                    .map(|(key, _)| *key)
                else {
                    break;
                };
                if let Some(v) = self.entries.remove(&oldest) {
                    c.image_bytes -= v.bytes;
                }
            }
            self.entries.insert(
                key,
                Resident {
                    owner: Arc::downgrade(&image.pixels),
                    bitmap: bitmap.clone(),
                    bytes: size,
                    tick: self.clock,
                },
            );
            c.image_bytes += size;
        }
        Ok(bitmap)
    }
}
/// Device-independent geometries belong to the Direct2D factory. Reuse
/// is safe across window surfaces and WIC targets from the same painter.
/// Store a structural check with each fingerprint, including path verbs.
type ShapePage = HashMap<
    u64,
    (
        crate::Path,
        windows::Win32::Graphics::Direct2D::ID2D1PathGeometry,
    ),
>;
#[derive(Default)]
pub(super) struct Shapes {
    current: ShapePage,
    older: ShapePage,
    ops: usize,
}
impl Shapes {
    pub fn key(path: &crate::Path) -> Option<u64> {
        use crate::PathOp::*;
        use std::hash::{DefaultHasher, Hasher};
        if path.0.len() > 2048 {
            return None;
        }
        let mut state = DefaultHasher::new();
        let point = |h: &mut DefaultHasher, p: crate::Point| {
            h.write_u32(p.x.to_bits());
            h.write_u32(p.y.to_bits());
        };
        for op in &path.0 {
            match *op {
                Move(a) => {
                    state.write_u8(0);
                    point(&mut state, a)
                }
                Line(a) => {
                    state.write_u8(1);
                    point(&mut state, a)
                }
                Quad(a, b) => {
                    state.write_u8(2);
                    point(&mut state, a);
                    point(&mut state, b)
                }
                Cubic(a, b, c) => {
                    state.write_u8(3);
                    point(&mut state, a);
                    point(&mut state, b);
                    point(&mut state, c)
                }
                Close => state.write_u8(4),
            }
        }
        Some(state.finish())
    }
    pub fn get(
        &mut self,
        k: u64,
        path: &crate::Path,
    ) -> Option<windows::Win32::Graphics::Direct2D::ID2D1PathGeometry> {
        if let Some((_, g)) = self.current.get(&k).filter(|(v, _)| v == path) {
            return Some(g.clone());
        }
        let (saved, g) = self.older.remove(&k)?;
        if &saved != path {
            return None;
        }
        self.insert(k, saved, g.clone());
        Some(g)
    }
    pub fn insert(
        &mut self,
        k: u64,
        path: crate::Path,
        g: windows::Win32::Graphics::Direct2D::ID2D1PathGeometry,
    ) {
        if self.current.len() >= 128 || self.ops + path.0.len() > 8192 {
            self.older.clear();
            std::mem::swap(&mut self.current, &mut self.older);
            self.ops = 0;
        }
        self.ops += path.0.len();
        self.current.insert(k, (path, g));
    }
}
