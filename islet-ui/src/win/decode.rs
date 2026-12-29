//! Bounded first-frame decoding through Windows Imaging Component.
//! Keep the stream, its backing buffer and decoder on the calling thread.
use crate::{Image, Resource, Scope};
use std::{
    io::{self, Read},
    path::{Path, PathBuf},
    ptr::null,
};
use windows::{
    core::{Error, Interface, Result},
    Win32::{
        Foundation::{E_INVALIDARG, RPC_E_CHANGED_MODE},
        Graphics::Imaging::*,
        System::Com::*,
    },
};
const INPUT_LIMIT: usize = 64 * 1024 * 1024;
const SOURCE_PIXELS: u64 = 128 * 1024 * 1024;
const OUTPUT_PIXELS: u64 = 32 * 1024 * 1024;
struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}
impl Image {
    /// Decode the first frame using a codec installed on Windows. Input is
    /// limited to 64 MiB and the resulting bitmap to 32 megapixels (binary).
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        Self::decode_thumbnail(bytes, u32::MAX)
    }
    /// Fit inside max_edge x max_edge, preserving aspect ratio. Pixels are
    /// premultiplied exactly once by WIC. Safe to call inside Scope::resource.
    pub fn decode_thumbnail(bytes: &[u8], max_edge: u32) -> Result<Self> {
        if bytes.is_empty() || bytes.len() > INPUT_LIMIT || max_edge == 0 {
            return Err(Error::from(E_INVALIDARG));
        }
        unsafe {
            let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let _com = if hr == RPC_E_CHANGED_MODE {
                None
            } else {
                hr.ok()?;
                Some(Apartment)
            };
            let factory: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let stream = factory.CreateStream()?;
            stream.InitializeFromMemory(bytes)?;
            let decoder =
                factory.CreateDecoderFromStream(&stream, null(), WICDecodeMetadataCacheOnDemand)?;
            let frame = decoder.GetFrame(0)?;
            let (mut w, mut h) = (0, 0);
            frame.GetSize(&mut w, &mut h)?;
            let size = u64::from(w) * u64::from(h);
            if size == 0 || size > SOURCE_PIXELS || w.max(h) > 65535 {
                return Err(Error::from(E_INVALIDARG));
            }
            let ratio = (max_edge as f64 / w.max(h) as f64).min(1.);
            let tw = ((w as f64 * ratio).round() as u32).max(1);
            let th = ((h as f64 * ratio).round() as u32).max(1);
            let pixels = tw as u64 * th as u64;
            if pixels > OUTPUT_PIXELS {
                return Err(Error::from(E_INVALIDARG));
            }
            let source: IWICBitmapSource = if (w, h) == (tw, th) {
                frame.cast()?
            } else {
                let scaler = factory.CreateBitmapScaler()?;
                scaler.Initialize(&frame, tw, th, WICBitmapInterpolationModeHighQualityCubic)?;
                scaler.cast()?
            };
            let converter = factory.CreateFormatConverter()?;
            converter.Initialize(
                &source,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.,
                WICBitmapPaletteTypeCustom,
            )?;
            let mut data = vec![0u8; pixels as usize * 4];
            converter.CopyPixels(null(), tw * 4, &mut data)?;
            Ok(Self {
                pixels: data.into(),
                width: tw,
                height: th,
                nearest: false,
                crop: None,
                radius: 0.,
            })
        }
    }
    pub fn load(path: impl AsRef<Path>) -> io::Result<Self> {
        Self::load_thumbnail(path, u32::MAX)
    }
    pub fn load_thumbnail(path: impl AsRef<Path>, max_edge: u32) -> io::Result<Self> {
        let mut input = std::fs::File::open(path)?.take(INPUT_LIMIT as u64 + 1);
        let mut bytes = Vec::new();
        input.read_to_end(&mut bytes)?;
        Self::decode_thumbnail(&bytes, max_edge)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))
    }
}
impl Scope<'_> {
    /// Load once on a background worker. Change the key to reload a file
    /// edited in place. Removing this component discards a late result.
    pub fn image_resource(
        &mut self,
        key: impl std::hash::Hash,
        path: impl Into<PathBuf>,
        max_edge: u32,
    ) -> Resource<Image> {
        self.resource(
            ("image", key),
            (path.into(), max_edge),
            |(path, edge), _| Image::load_thumbnail(path, edge).map_err(|e| e.to_string()),
        )
    }
}
