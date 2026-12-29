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
    contents: Option<(usize, usize, [[f32; 4]; 7])>,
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

struct Pipeline {
    device: ID3D11Device,
    immediate: ID3D11DeviceContext,
    deferred: ID3D11DeviceContext,
    vs: ID3D11VertexShader,
    constants: ID3D11Buffer,
    programs: HashMap<(usize, usize), Option<ID3D11PixelShader>>,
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
            programs: HashMap::new(),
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
    unsafe fn preload(&mut self, source: &'static str, blob: &[u8]) -> Result<()> {
        if let std::collections::hash_map::Entry::Vacant(entry) = self
            .programs
            .entry((source.as_ptr() as usize, source.len()))
        {
            let mut ps = None;
            if !blob.is_empty()
                && self
                    .device
                    .CreatePixelShader(blob, None, Some(&mut ps))
                    .is_err()
            {
                ps = None;
            }
            if ps.is_some() {
                self.baked += 1
            } else {
                self.compiles += 1;
                if let Ok(program) = pixel(source) {
                    self.device
                        .CreatePixelShader(&program, None, Some(&mut ps))?;
                }
            }
            entry.insert(ps);
        }
        Ok(())
    }
    unsafe fn draw(
        &mut self,
        rt: &ID2D1RenderTarget,
        shader: &Shader,
        frame: Frame,
        slot: usize,
    ) -> Result<ID2D1Bitmap> {
        let source = (shader.source.as_ptr() as usize, shader.source.len());
        let ps = self.programs[&source]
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
        let signature = (source.0, source.1, values);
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
    pub unsafe fn preload(&mut self, material: &Shader) -> Result<()> {
        let p = self.ensure()?;
        match p.preload(material.source, material.bytecode) {
            Err(_) if !p.software => {
                // A driver rejecting otherwise valid bytecode need not
                // disable drawing in the rest of the Direct2D window.
                let mut fallback = Pipeline::new(warp()?, true)?;
                fallback.preload(material.source, material.bytecode)?;
                self.pipeline = Some(fallback);
                self.slot = 0;
                Ok(())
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
        self.preload(shader)?;
        let slot = self.slot;
        let pipeline = self.ensure()?;
        frame.shared &= !pipeline.software;
        let before = pipeline.hits;
        let result = pipeline.draw(rt, shader, frame, slot);
        let painted = pipeline.hits == before;
        if result.is_ok() {
            self.slot += 1;
            self.draws += painted as usize
        }
        result
    }
}
