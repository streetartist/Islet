//! Full-screen triangle -> premultiplied BGRA material. DirectComposition
//! samples the target texture in place. Offline WIC uses staging readback.
//! A deferred context isolates shader state from the host's Direct2D state.
use crate::{Point, Rect, Shader};
use std::{collections::HashMap, ffi::c_void, slice};
use windows::{
    core::{s, Error, Interface, Result, PCSTR},
    Win32::{
        Foundation::{E_FAIL, HMODULE},
        Graphics::{
            Direct2D::{Common::*, *},
            Direct3D::{Fxc::*, *},
            Direct3D11::*,
            Dxgi::{Common::*, IDXGISurface},
        },
    },
};

const VERTEX: &str = include_str!("../../support/vertex.hlsl");
const VERTEX_CODE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/islet-vs.cso"));
#[path = "../../support/material_contract.rs"]
mod contract;
use contract::{FOOTER, HEADER};
fn compile(source: &str, entry: PCSTR, profile: PCSTR) -> std::result::Result<Vec<u8>, String> {
    let mut compiled = None;
    let mut log = None;
    unsafe {
        let result = D3DCompile(
            source.as_ptr().cast(),
            source.len(),
            s!("islet.hlsl"),
            None,
            None,
            entry,
            profile,
            D3DCOMPILE_ENABLE_STRICTNESS | D3DCOMPILE_OPTIMIZATION_LEVEL3,
            0,
            &mut compiled,
            Some(&mut log),
        );
        let bytes = |b: &ID3DBlob| {
            slice::from_raw_parts(b.GetBufferPointer().cast::<u8>(), b.GetBufferSize())
        };
        if let Err(e) = result {
            return Err(log
                .as_ref()
                .map(|v| {
                    String::from_utf8_lossy(bytes(v))
                        .trim_end_matches('\0')
                        .to_owned()
                })
                .unwrap_or_else(|| e.to_string()));
        }
        let data = compiled.ok_or_else(|| "empty HLSL program".to_string())?;
        Ok(bytes(&data).to_vec())
    }
}
fn pixel(source: &str) -> std::result::Result<Vec<u8>, String> {
    compile(
        &format!("{HEADER}\n{source}\n{FOOTER}"),
        s!("pixel"),
        s!("ps_5_0"),
    )
}
/// Compile offline, returning native line-numbered diagnostics on failure.
pub fn validate_shader(source: &str) -> std::result::Result<(), String> {
    pixel(source).map(|_| ())
}
// Working textures are pinned until EndDraw. Only a bounded hot set may
// survive to the next pass, including stale sizes from a live resize.
const MAX_CACHED_TARGETS: usize = 32;
const TARGET_BUDGET: u64 = 128 * 1024 * 1024;
struct Surface {
    w: u32,
    h: u32,
    owner: usize,
    texture: ID3D11Texture2D,
    output: ID3D11RenderTargetView,
    read: Option<ID3D11Texture2D>,
    shared: Option<ID2D1Bitmap1>,
    // 程序身份与绘制参数共同决定像素内容，不能依赖源码所在的内存地址。
    contents: Option<(ProgramId, [[f32; 4]; 7])>,
}
fn required<T>(v: Option<T>) -> Result<T> {
    v.ok_or_else(|| Error::from(E_FAIL))
}
impl Surface {
    fn bytes(&self) -> u64 {
        self.w as u64 * self.h as u64 * if self.read.is_some() { 8 } else { 4 }
    }
    unsafe fn new(d: &ID3D11Device, w: u32, h: u32, shared: bool, owner: usize) -> Result<Self> {
        let mut desc = D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
            ..Default::default()
        };
        let mut texture = None;
        d.CreateTexture2D(&desc, None, Some(&mut texture))?;
        let texture = required(texture)?;
        let mut output = None;
        d.CreateRenderTargetView(&texture, None, Some(&mut output))?;
        let mut read = None;
        if !shared {
            desc.Usage = D3D11_USAGE_STAGING;
            desc.BindFlags = 0;
            desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
            d.CreateTexture2D(&desc, None, Some(&mut read))?;
        }
        Ok(Self {
            w,
            h,
            owner,
            texture,
            output: required(output)?,
            read,
            shared: None,
            contents: None,
        })
    }
    unsafe fn bitmap(
        &mut self,
        dc: &ID3D11DeviceContext,
        rt: &ID2D1RenderTarget,
    ) -> Result<ID2D1Bitmap> {
        if let Some(read) = &self.read {
            dc.CopyResource(read, &self.texture);
            let mut data = D3D11_MAPPED_SUBRESOURCE::default();
            dc.Map(read, 0, D3D11_MAP_READ, 0, Some(&mut data))?;
            let result = rt.CreateBitmap(
                D2D_SIZE_U {
                    width: self.w,
                    height: self.h,
                },
                Some(data.pData),
                data.RowPitch,
                &D2D1_BITMAP_PROPERTIES {
                    pixelFormat: super::surface::pixel_format(),
                    dpiX: 96.,
                    dpiY: 96.,
                },
            );
            dc.Unmap(read, 0);
            return result;
        }
        if self.shared.is_none() {
            let context: ID2D1DeviceContext = rt.cast()?;
            let image: IDXGISurface = self.texture.cast()?;
            self.shared = Some(context.CreateBitmapFromDxgiSurface(
                &image,
                Some(&D2D1_BITMAP_PROPERTIES1 {
                    pixelFormat: super::surface::pixel_format(),
                    dpiX: 96.,
                    dpiY: 96.,
                    ..Default::default()
                }),
            )?);
        }
        self.shared.as_ref().unwrap().cast()
    }
}

/// 只在当前管线内有效的像素程序索引。切换设备时随管线和纹理一起释放。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ProgramId(usize);

/// 静态切片的地址和长度仅用于快速查找，首次遇到的地址必须再按内容确认。
#[derive(Clone, Copy, Hash, PartialEq, Eq)]
struct ProgramAddress {
    source: (usize, usize),
    bytecode: (usize, usize),
}

/// 内容键保留完整切片，让 HashMap 在哈希相同时仍能校验源码和字节码。
#[derive(Clone, Copy, Hash, PartialEq, Eq)]
struct ProgramKey {
    source: &'static str,
    bytecode: &'static [u8],
}

/// 按设备隔离程序。不同窗口共享编译结果，各自的纹理仍按窗口和尺寸分配。
#[derive(Default)]
struct ProgramCache {
    aliases: HashMap<ProgramAddress, ProgramId>,
    identities: HashMap<ProgramKey, ProgramId>,
    // 编译失败也占一个稳定索引，避免每帧重试同一段非法源码。
    entries: Vec<Option<ID3D11PixelShader>>,
    address_hits: u64,
    content_hits: u64,
}

impl ProgramCache {
    /// 仅在首次遇到新内容时调用加载器。设备错误向上传播，供宿主切换 WARP。
    fn resolve(
        &mut self,
        key: ProgramKey,
        load: impl FnOnce() -> Result<Option<ID3D11PixelShader>>,
    ) -> Result<ProgramId> {
        use std::collections::hash_map::Entry;
        // 两个切片均为不可变的静态数据，生命周期覆盖整条管线，地址不会被重用。
        let address = ProgramAddress {
            source: (key.source.as_ptr() as usize, key.source.len()),
            bytecode: (key.bytecode.as_ptr() as usize, key.bytecode.len()),
        };
        if let Some(&id) = self.aliases.get(&address) {
            self.address_hits += 1;
            return Ok(id);
        }
        let id = match self.identities.entry(key) {
            Entry::Occupied(entry) => {
                self.content_hits += 1;
                *entry.get()
            }
            Entry::Vacant(entry) => {
                let id = ProgramId(self.entries.len());
                self.entries.push(load()?);
                entry.insert(id);
                id
            }
        };
        // 下次遇到同一份源码时，无需再次遍历 HLSL 或预编译字节码。
        self.aliases.insert(address, id);
        Ok(id)
    }
}

struct Pipeline {
    device: ID3D11Device,
    immediate: ID3D11DeviceContext,
    deferred: ID3D11DeviceContext,
    vs: ID3D11VertexShader,
    constants: ID3D11Buffer,
    programs: ProgramCache,
    targets: Vec<Surface>,
    hits: u64,
    allocations: u64,
    evictions: u64,
    software: bool,
    baked: u64,
    compiles: u64,
    vertex_baked: bool,
}
unsafe fn warp() -> Result<ID3D11Device> {
    let mut device = None;
    D3D11CreateDevice(
        None,
        D3D_DRIVER_TYPE_WARP,
        HMODULE::default(),
        D3D11_CREATE_DEVICE_BGRA_SUPPORT,
        None,
        D3D11_SDK_VERSION,
        Some(&mut device),
        None,
        None,
    )?;
    required(device)
}
impl Pipeline {
    unsafe fn new(device: ID3D11Device, software: bool) -> Result<Self> {
        let immediate = device.GetImmediateContext()?;
        let mut deferred = None;
        device.CreateDeferredContext(0, Some(&mut deferred))?;
        let mut vs = None;
        let vertex_baked = !VERTEX_CODE.is_empty()
            && device
                .CreateVertexShader(VERTEX_CODE, None, Some(&mut vs))
                .is_ok()
            && vs.is_some();
        if !vertex_baked {
            let code =
                compile(VERTEX, s!("vertex"), s!("vs_5_0")).map_err(|_| Error::from(E_FAIL))?;
            device.CreateVertexShader(&code, None, Some(&mut vs))?;
        }
        let mut constants = None;
        device.CreateBuffer(
            &D3D11_BUFFER_DESC {
                ByteWidth: 112,
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                ..Default::default()
            },
            None,
            Some(&mut constants),
        )?;
        Ok(Self {
            device,
            immediate,
            deferred: required(deferred)?,
            vs: required(vs)?,
            constants: required(constants)?,
            programs: ProgramCache::default(),
            targets: vec![],
            hits: 0,
            allocations: 0,
            evictions: 0,
            baked: 0,
            compiles: u64::from(!vertex_baked),
            vertex_baked,
            software,
        })
    }
    /// 预加载与按需绘制共用同一个查找入口，优先使用已编译的像素程序。
    unsafe fn preload(&mut self, material: &Shader) -> Result<ProgramId> {
        let key = ProgramKey {
            source: material.source,
            bytecode: material.bytecode,
        };
        self.programs.resolve(key, || {
            let mut ps = None;
            if !key.bytecode.is_empty()
                && self
                    .device
                    .CreatePixelShader(key.bytecode, None, Some(&mut ps))
                    .is_ok()
                && ps.is_some()
            {
                self.baked += 1;
                return Ok(ps);
            }
            // 区分源码无效与设备创建失败，前者缓存失败结果，后者允许换设备重试。
            self.compiles += 1;
            let Ok(program) = pixel(key.source) else {
                return Ok(None);
            };
            self.device
                .CreatePixelShader(&program, None, Some(&mut ps))?;
            Ok(Some(required(ps)?))
        })
    }
    /// 使用已解析的程序绘制，不重复查表。只有程序和全部常量不变时才复用像素。
    unsafe fn draw(
        &mut self,
        rt: &ID2D1RenderTarget,
        shader: &Shader,
        id: ProgramId,
        frame: Frame,
        slot: usize,
    ) -> Result<ID2D1Bitmap> {
        let ps = self.programs.entries[id.0]
            .as_ref()
            .ok_or_else(|| Error::from(E_FAIL))?;
        let scale = frame.scale * shader.resolution;
        let w = (frame.size.x * scale).ceil().clamp(1., 8192.) as u32;
        let h = (frame.size.y * scale).ceil().clamp(1., 8192.) as u32;
        if w as u64 * h as u64 > 16_777_216 {
            return Err(Error::from(E_FAIL));
        }
        // Reserve each texture at most once in a single D2D pass. A new
        // region or a second window need not paint layers in the same order.
        let Some(available) = self.targets.get(slot..) else {
            return Err(Error::from(E_FAIL));
        };
        let same = |s: &Surface| {
            s.w == w && s.h == h && s.owner == frame.owner && s.read.is_none() == frame.shared
        };
        if !available.first().is_some_and(same) {
            let index = if let Some(found) = available.iter().position(same) {
                slot + found
            } else {
                let index = self.targets.len();
                self.targets
                    .push(Surface::new(&self.device, w, h, frame.shared, frame.owner)?);
                self.allocations += 1;
                index
            };
            // Maintain recency among unused entries as well as drawn ones.
            self.targets[slot..=index].rotate_right(1);
        }
        let surface = &mut self.targets[slot];
        let values = [
            [w as f32, h as f32, shader.time, scale],
            [
                shader.pointer.x,
                shader.pointer.y,
                frame.size.x,
                frame.size.y,
            ],
            shader.params[0],
            shader.params[1],
            shader.params[2],
            shader.params[3],
            [shader.radius, 0., 0., 0.],
        ];
        let signature = (id, values);
        if surface.contents.as_ref() == Some(&signature) {
            self.hits += 1;
            return surface.bitmap(&self.immediate, rt);
        }
        let dc = &self.deferred;
        dc.UpdateSubresource(
            &self.constants,
            0,
            None,
            values.as_ptr().cast::<c_void>(),
            0,
            0,
        );
        dc.RSSetViewports(Some(&[D3D11_VIEWPORT {
            Width: w as f32,
            Height: h as f32,
            MaxDepth: 1.,
            ..Default::default()
        }]));
        dc.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        dc.VSSetShader(&self.vs, None);
        dc.PSSetShader(ps, None);
        dc.PSSetConstantBuffers(0, Some(&[Some(self.constants.clone())]));
        dc.OMSetRenderTargets(Some(&[Some(surface.output.clone())]), None);
        dc.ClearRenderTargetView(&surface.output, &[0.; 4]);
        dc.Draw(3, 0);
        let mut list = None;
        dc.FinishCommandList(false, Some(&mut list))?;
        self.immediate.ExecuteCommandList(&required(list)?, true);
        surface.contents = Some(signature);
        surface.bitmap(&self.immediate, rt)
    }
}
#[derive(Default, Copy, Clone)]
struct Frame {
    size: Point,
    scale: f32,
    shared: bool,
    owner: usize,
}
#[derive(Default)]
pub(super) struct Shaders {
    pub device: Option<ID3D11Device>,
    pipeline: Option<Pipeline>,
    slot: usize,
    frame: Frame,
    pub failures: usize,
    pub draws: usize,
}
impl Shaders {
    pub fn finish(&mut self) {
        if let Some(p) = &mut self.pipeline {
            let mut left = TARGET_BUDGET;
            let mut slots = MAX_CACHED_TARGETS;
            let old = p.targets.len();
            p.targets.retain(|s| {
                let cost = s.bytes();
                if slots == 0 || cost > left {
                    return false;
                }
                left -= cost;
                slots -= 1;
                true
            });
            p.evictions += (old - p.targets.len()) as u64;
        }
    }
    pub fn begin(&mut self, scale: f32, shared: bool, owner: usize) {
        self.frame.owner = owner;
        self.frame.scale = scale;
        self.frame.shared = shared;
        self.slot = 0;
    }
    pub fn shared(&self) -> bool {
        self.frame.shared
    }
    pub fn stats(&self, c: &mut super::ResourceStats) {
        if let Some(p) = &self.pipeline {
            c.shader_bytes = p.targets.iter().map(Surface::bytes).sum();
            c.shader_targets = p.targets.len();
            c.shader_evictions = p.evictions;
            c.shader_hits = p.hits;
            c.program_address_hits = p.programs.address_hits;
            c.program_content_hits = p.programs.content_hits;
            c.shader_allocations = p.allocations;
            c.vertex_baked = p.vertex_baked;
            c.baked_shaders = p.baked;
            c.runtime_compilations = p.compiles;
            c.software_shaders = p.software;
        }
    }
    pub fn purge(&mut self) {
        if let Some(p) = &mut self.pipeline {
            p.targets.clear()
        }
    }
    unsafe fn ensure(&mut self) -> Result<&mut Pipeline> {
        if self.pipeline.is_none() {
            // The compositor can be accelerated on a device too old for
            // SM5. Keep it active, but rasterize materials with WARP.
            let hardware = self
                .device
                .as_ref()
                .filter(|d| d.GetFeatureLevel().0 >= D3D_FEATURE_LEVEL_11_0.0)
                .and_then(|d| Pipeline::new(d.clone(), false).ok());
            self.pipeline = Some(match hardware {
                Some(p) => p,
                None => Pipeline::new(warp()?, true)?,
            });
        }
        Ok(self.pipeline.as_mut().unwrap())
    }
    /// 返回实际执行绘制的设备上的程序索引。回退时不能沿用硬件管线的索引。
    pub unsafe fn preload(&mut self, material: &Shader) -> Result<ProgramId> {
        let p = self.ensure()?;
        match p.preload(material) {
            Err(_) if !p.software => {
                // A driver rejecting otherwise valid bytecode need not
                // disable drawing in the rest of the Direct2D window.
                let mut fallback = Pipeline::new(warp()?, true)?;
                let id = fallback.preload(material)?;
                self.pipeline = Some(fallback);
                self.slot = 0;
                Ok(id)
            }
            result => result,
        }
    }
    pub unsafe fn bitmap(
        &mut self,
        rt: &ID2D1RenderTarget,
        r: Rect,
        shader: &Shader,
        transform: crate::Transform,
    ) -> Result<ID2D1Bitmap> {
        let mut frame = self.frame;
        frame.size = crate::pt(r.w, r.h);
        frame.scale *= transform
            .xx
            .hypot(transform.xy)
            .max(transform.yx.hypot(transform.yy));
        let id = self.preload(shader)?;
        let slot = self.slot;
        // preload 已完成设备选择，必须从同一条管线读取刚刚返回的程序索引。
        let pipeline = self.pipeline.as_mut().unwrap();
        frame.shared &= !pipeline.software;
        let before = pipeline.hits;
        let result = pipeline.draw(rt, shader, id, frame, slot);
        let painted = pipeline.hits == before;
        if result.is_ok() {
            self.slot += 1;
            self.draws += painted as usize
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::{ProgramCache, ProgramKey};
    use crate::{win::Renderer, Input, Scene, Shader};

    /// 字节码也属于程序身份，内容相同的副本可复用，内容不同则必须重新加载。
    #[test]
    fn program_identity_includes_bytecode_contents() {
        let mut cache = ProgramCache::default();
        let key = ProgramKey {
            source: "sample",
            bytecode: b"abc",
        };
        let id = cache.resolve(key, || Ok(None)).unwrap();
        // 用失败记录模拟无效材质，验证失败结果也能跨地址去重。
        let copy = ProgramKey {
            bytecode: Box::leak(key.bytecode.to_vec().into_boxed_slice()),
            ..key
        };
        assert_eq!(cache.resolve(copy, || panic!("不应重复加载")).unwrap(), id);
        let other = ProgramKey {
            bytecode: b"abd",
            ..key
        };
        assert_ne!(cache.resolve(other, || Ok(None)).unwrap(), id);
        assert_eq!(cache.entries.len(), 2);
    }

    /// 即使编译器在不同编译单元复制了源码，首帧也应命中预加载的程序。
    #[test]
    fn preload_and_draw_share_a_program_across_source_addresses() {
        const SOURCE: &str = "float4 shade(float2 uv){return float4(1,0,0,1);}";
        // 单独分配一份静态文本，避免测试依赖编译器是否合并常量。
        let copy: &'static str = Box::leak(SOURCE.to_owned().into_boxed_str());
        assert_ne!(SOURCE.as_ptr(), copy.as_ptr());
        for hardware in [false, true] {
            let mut renderer = Renderer::new(hardware).unwrap();
            // 和窗口启动时使用相同的预加载入口，基线包含顶点程序的编译次数。
            unsafe {
                renderer
                    .paint
                    .shaders
                    .preload(&Shader::new(SOURCE))
                    .unwrap()
            };
            let before = renderer.resources().runtime_compilations;
            for source in [copy, SOURCE] {
                let mut scene = Scene::<()>::new(8., 8., Input::default());
                scene.shader(scene.bounds, Shader::new(source));
                let (_, _, pixels) = renderer.rgba(&scene, 1.).unwrap();
                assert_eq!(&pixels[..4], &[255, 0, 0, 255]);
                assert_eq!(renderer.resources().runtime_compilations, before);
            }
            assert_eq!(renderer.resources().shader_hits, 1);
            assert_eq!(renderer.resources().program_content_hits, 1);
            assert_eq!(renderer.resources().program_address_hits, 1);
            assert_eq!(renderer.shader_stats(), (1, 0));
        }
    }
}
