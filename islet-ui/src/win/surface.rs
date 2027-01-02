use super::paint::Painter;
use crate::{pt, rect, Point, Rect, Scene};
use std::{
    io::BufWriter,
    ptr::{null, null_mut},
};
use windows::{
    core::{Error, Interface, Result},
    Win32::{
        Foundation::{E_FAIL, E_INVALIDARG, HMODULE, HWND, POINT, RECT},
        Graphics::{
            Direct2D::{Common::*, *},
            Direct3D::D3D_DRIVER_TYPE_HARDWARE,
            Direct3D11::*,
            DirectComposition::*,
            Dxgi::{Common::*, IDXGIDevice},
            Imaging::*,
        },
        System::Com::*,
    },
};
use windows_sys::Win32::{Foundation as sys, Graphics::Gdi::*, UI::WindowsAndMessaging::*};

pub(super) fn pixel_format() -> D2D1_PIXEL_FORMAT {
    D2D1_PIXEL_FORMAT {
        format: DXGI_FORMAT_B8G8R8A8_UNORM,
        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
    }
}
struct Com(std::marker::PhantomData<std::rc::Rc<()>>);
impl Drop for Com {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}
pub(super) struct Target {
    _target: IDCompositionTarget,
    visual: IDCompositionVisual2,
    surface: Option<(i32, i32, IDCompositionSurface)>,
    geometry: Option<(i32, i32, i32)>,
}
/// One set of graphics resources per UI thread, shared across windows.
pub struct Renderer {
    pub(super) paint: Painter,
    pub(super) stages: super::SubmitTimings,
    device: Option<IDCompositionDesktopDevice>,
    wic: IWICImagingFactory,
    _apartment: Com,
}
impl Renderer {
    pub fn new(accelerated: bool) -> Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let apartment = Com(std::marker::PhantomData);
            let mut paint = Painter::new()?;
            let device = if accelerated {
                Self::graphics(&mut paint).ok()
            } else {
                None
            };
            let wic = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            Ok(Self {
                paint,
                stages: Default::default(),
                device,
                wic,
                _apartment: apartment,
            })
        }
    }
    pub fn accelerated(&self) -> bool {
        self.device.is_some()
    }
    pub fn resources(&self) -> super::ResourceStats {
        let mut stats = self.paint.stats;
        self.paint.shaders.stats(&mut stats);
        stats
    }
    pub fn shader_stats(&self) -> (usize, usize) {
        (self.paint.shaders.draws, self.paint.shaders.failures)
    }
    unsafe fn graphics(paint: &mut Painter) -> Result<IDCompositionDesktopDevice> {
        let mut d3d = None;
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut d3d),
            None,
            None,
        )?;
        let d3d = d3d.ok_or_else(|| Error::from(E_FAIL))?;
        let dxgi: IDXGIDevice = d3d.cast()?;
        let d2d = paint.factory.CreateDevice(&dxgi)?;
        let compositor = DCompositionCreateDevice2(&d2d)?;
        paint.shaders.device = Some(d3d);
        Ok(compositor)
    }
    pub(super) unsafe fn attach(&self, hwnd: sys::HWND) -> Result<Target> {
        let device = self.device.as_ref().ok_or_else(|| Error::from(E_FAIL))?;
        let target = device.CreateTargetForHwnd(HWND(hwnd), true)?;
        let visual = device.CreateVisual()?;
        target.SetRoot(&visual)?;
        Ok(Target {
            _target: target,
            visual,
            surface: None,
            geometry: None,
        })
    }
    pub(super) unsafe fn present<A>(
        &mut self,
        target: &mut Target,
        scene: &Scene<A>,
        scale: f32,
        changes: &crate::Damage,
        stage: Option<(i32, i32, i32)>,
    ) -> Result<(usize, u64)> {
        let dev = self.device.as_ref().ok_or_else(|| Error::from(E_FAIL))?;
        let (w, h) = pixels(scene.bounds, scale)?;
        // Commit the horizontal translation and the matching pixels in the
        // same DirectComposition transaction. A native move cannot be atomic
        // with Commit(). Keep capacity through a resize, then release excess.
        let (dx, buffer_w, buffer_h) = if let Some((dx, max_width, goal)) = stage {
            let cap = target.surface.as_ref().map_or(0, |s| s.1);
            let bh = if h == goal { h } else { cap.max(goal).max(h) };
            (dx, max_width.max(w), bh)
        } else {
            (0, w, h)
        };
        let changed = target
            .surface
            .as_ref()
            .is_none_or(|s| (s.0, s.1) != (buffer_w, buffer_h));
        if changed {
            let s = dev.CreateSurface(
                buffer_w as u32,
                buffer_h as u32,
                DXGI_FORMAT_B8G8R8A8_UNORM,
                DXGI_ALPHA_MODE_PREMULTIPLIED,
            )?;
            target.visual.SetContent(&s)?;
            target.surface = Some((buffer_w, buffer_h, s));
            self.paint.stats.surfaces += 1;
        }
        if target.geometry != Some((dx, w, h)) {
            if dx != target.geometry.map_or(0, |p| p.0) {
                target.visual.SetOffsetX2(dx as f32)?;
            }
            target.visual.SetClip2(&D2D_RECT_F {
                left: 0.,
                top: 0.,
                right: w as f32,
                bottom: h as f32,
            })?;
            target.geometry = Some((dx, w, h));
        }
        let s = &target.surface.as_ref().unwrap().2;
        let mut regions = 0;
        let mut submitted = 0;
        for &damage in changes.regions() {
            let update = if changed {
                RECT {
                    left: 0,
                    top: 0,
                    right: buffer_w,
                    bottom: buffer_h,
                }
            } else {
                RECT {
                    left: ((damage.x * scale).floor() as i32).max(0),
                    top: ((damage.y * scale).floor() as i32).max(0),
                    right: ((damage.right() * scale).ceil() as i32).min(w),
                    bottom: ((damage.bottom() * scale).ceil() as i32).min(h),
                }
            };
            if update.left >= update.right || update.top >= update.bottom {
                continue;
            }
            regions += 1;
            submitted += (update.right - update.left) as u64 * (update.bottom - update.top) as u64;
            let mut off = POINT::default();
            // The returned context is already inside BeginDraw. Its origin on
            // the compositor's atlas can differ from the requested dirty rect.
            let begin = std::time::Instant::now();
            let context: ID2D1DeviceContext = s.BeginDraw(Some(&update), &mut off)?;
            let drawing = std::time::Instant::now();
            self.stages.acquire += drawing - begin;
            let origin = pt((off.x - update.left) as f32, (off.y - update.top) as f32);
            let dirty = rect(
                update.left as f32 / scale,
                update.top as f32 / scale,
                (update.right - update.left) as f32 / scale,
                (update.bottom - update.top) as f32 / scale,
            );
            self.paint
                .shaders
                .begin(scale, true, target.visual.as_raw() as usize);
            let result = self.paint.draw(&context, scene, scale, origin, dirty);
            let finished = std::time::Instant::now();
            self.stages.draw += finished - drawing;
            drop(context);
            let end = s.EndDraw();
            self.paint.shaders.finish();
            end?;
            self.stages.release += finished.elapsed();
            result?;
            if changed {
                break;
            }
        }
        let commit = std::time::Instant::now();
        dev.Commit()?;
        self.stages.commit += commit.elapsed();
        Ok((regions, submitted))
    }
    unsafe fn raster<A>(&mut self, scene: &Scene<A>, scale: f32) -> Result<IWICBitmap> {
        let (w, h) = pixels(scene.bounds, scale)?;
        let bitmap = self.wic.CreateBitmap(
            w as u32,
            h as u32,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapCacheOnLoad,
        )?;
        let rt = self.paint.factory.CreateWicBitmapRenderTarget(
            &bitmap,
            &D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: pixel_format(),
                ..Default::default()
            },
        )?;
        rt.BeginDraw();
        self.paint.shaders.begin(scale, false, 0);
        let result = self.paint.draw(
            &rt,
            scene,
            scale,
            Point::default(),
            rect(0., 0., w as f32 / scale, h as f32 / scale),
        );
        let end = rt.EndDraw(None, None);
        self.paint.shaders.finish();
        end?;
        result?;
        Ok(bitmap)
    }
    pub(super) unsafe fn layered<A>(
        &mut self,
        hwnd: sys::HWND,
        scene: &Scene<A>,
        scale: f32,
        at: sys::POINT,
    ) -> Result<()> {
        let (w, h) = pixels(scene.bounds, scale)?;
        let drawing = std::time::Instant::now();
        let bitmap = self.raster(scene, scale)?;
        self.stages.draw += drawing.elapsed();
        let commit = std::time::Instant::now();
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biBitCount: 32,
                biPlanes: 1,
                biCompression: BI_RGB,
                ..std::mem::zeroed()
            },
            ..std::mem::zeroed()
        };
        let mut bits = null_mut();
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() {
            return Err(Error::from_thread());
        }
        let dib = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if dib.is_null() || bits.is_null() {
            DeleteDC(dc);
            return Err(Error::from_thread());
        }
        let old = SelectObject(dc, dib);
        let data = std::slice::from_raw_parts_mut(bits.cast::<u8>(), (w * h * 4) as usize);
        let result = bitmap.CopyPixels(null(), w as u32 * 4, data).and_then(|_| {
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            if UpdateLayeredWindow(
                hwnd,
                null_mut(),
                &at,
                &sys::SIZE { cx: w, cy: h },
                dc,
                &sys::POINT { x: 0, y: 0 },
                0,
                &blend,
                ULW_ALPHA,
            ) == 0
            {
                Err(Error::from_thread())
            } else {
                Ok(())
            }
        });
        SelectObject(dc, old);
        DeleteObject(dib);
        DeleteDC(dc);
        self.stages.commit += commit.elapsed();
        result
    }
    /// Offline snapshot of the actual scene without opening a window.
    pub fn rgba<A>(&mut self, scene: &Scene<A>, scale: f32) -> Result<(u32, u32, Vec<u8>)> {
        let (w, h) = pixels(scene.bounds, scale)?;
        let mut data = vec![0u8; (w * h * 4) as usize];
        unsafe {
            self.raster(scene, scale)?
                .CopyPixels(null(), w as u32 * 4, &mut data)?;
        }
        for p in data.chunks_exact_mut(4) {
            p.swap(0, 2);
            let a = p[3] as u32;
            if a > 0 && a < 255 {
                for c in &mut p[..3] {
                    *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
                }
            }
        }
        Ok((w as u32, h as u32, data))
    }
    pub fn save_png<A>(
        &mut self,
        scene: &Scene<A>,
        scale: f32,
        file: impl AsRef<std::path::Path>,
    ) -> std::result::Result<(), Box<dyn std::error::Error>> {
        let (w, h, bytes) = self.rgba(scene, scale)?;
        let mut enc = png::Encoder::new(BufWriter::new(std::fs::File::create(file)?), w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header()?;
        writer.write_image_data(&bytes)?;
        writer.finish()?;
        Ok(())
    }
}
fn pixels(bounds: Rect, scale: f32) -> Result<(i32, i32)> {
    let (w, h) = (
        (bounds.w * scale).round() as i32,
        (bounds.h * scale).round() as i32,
    );
    if !(1..=16384).contains(&w) || !(1..=16384).contains(&h) || w as i64 * h as i64 > 64_000_000 {
        return Err(Error::from(E_INVALIDARG));
    }
    Ok((w, h))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::*;
    /// 模拟两个窗口的绘制批次。共用程序和设备，但同尺寸的纹理不能跨窗口覆盖。
    #[test]
    fn window_owners_share_programs_but_keep_separate_textures() {
        let mut renderer = Renderer::new(false).unwrap();
        let shader = Shader::new("float4 shade(float2 uv){return float4(uv,0,1);}");
        unsafe {
            // 离屏目标避免依赖可见桌面，owner 与实际窗口合成时使用相同的隔离机制。
            let scene = Scene::<()>::new(8., 8., Input::default());
            let bitmap = renderer.raster(&scene, 1.).unwrap();
            let rt = renderer
                .paint
                .factory
                .CreateWicBitmapRenderTarget(
                    &bitmap,
                    &D2D1_RENDER_TARGET_PROPERTIES {
                        r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                        pixelFormat: pixel_format(),
                        ..Default::default()
                    },
                )
                .unwrap();
            let shaders = &mut renderer.paint.shaders;
            for owner in [1, 2, 1, 2] {
                shaders.begin(1., false, owner);
                shaders
                    .bitmap(&rt, scene.bounds, &shader, Transform::IDENTITY)
                    .unwrap();
                shaders.finish();
            }
        }
        let stats = renderer.resources();
        assert_eq!(
            stats.runtime_compilations,
            1 + u64::from(!stats.vertex_baked)
        );
        assert_eq!(stats.program_address_hits, 3);
        assert_eq!(stats.shader_allocations, 2);
        assert_eq!(stats.shader_hits, 2);
    }

    #[test]
    fn transparent_bg_and_opaque_text_surface_at_fractional_dpi() {
        let mut renderer = Renderer::new(false).unwrap();
        let mut s = Scene::<u8>::new(120., 40., Input::default());
        s.fill(s.bounds, 20., rgb(0x282432));
        s.text(s.bounds, "小屿 Islet", font(14.).center(), rgb(0xffffff));
        let (w, h, rgba) = renderer.rgba(&s, 1.25).unwrap();
        assert_eq!((w, h), (150, 50));
        assert_eq!(rgba[3], 0);
        assert!(rgba.chunks_exact(4).any(|px| px[0] > 200 && px[3] == 255));
    }
}
