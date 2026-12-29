//! Resolve scaling and cropping in logical pixels. A picture and a custom
//! canvas share the same geometry, sampling and GPU upload.
use crate::{pt, rect, Image, Paint, Point, Rect, Scene};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImageFit {
    /// Fill the box, changing aspect ratio if needed.
    #[default]
    Stretch,
    /// Show the complete picture inside the box.
    Contain,
    /// Fill the box with a cropped, undistorted portion of the picture.
    Cover,
    /// Like Contain but never enlarge small images.
    ScaleDown,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImagePlacement {
    pub source: Rect,
    pub destination: Rect,
}
impl ImageFit {
    pub fn placement(self, image: &Image, area: Rect, position: Point) -> Option<ImagePlacement> {
        let (w, h) = (image.width as f32, image.height as f32);
        if area.empty() || w == 0. || h == 0. || !area.w.is_finite() || !area.h.is_finite() {
            return None;
        }
        let axis = |v: f32| if v.is_finite() { v.clamp(0., 1.) } else { 0.5 };
        let (px, py) = (axis(position.x), axis(position.y));
        let mut source = rect(0., 0., w, h);
        let mut destination = area;
        match self {
            Self::Stretch => {}
            Self::Contain | Self::ScaleDown => {
                let mut k = (area.w / w).min(area.h / h);
                if self == Self::ScaleDown {
                    k = k.min(1.)
                }
                destination = rect(
                    area.x + (area.w - w * k) * px,
                    area.y + (area.h - h * k) * py,
                    w * k,
                    h * k,
                );
            }
            Self::Cover => {
                let k = (area.w / w).max(area.h / h);
                let (sw, sh) = ((area.w / k).min(w), (area.h / k).min(h));
                source = rect((w - sw) * px, (h - sh) * py, sw, sh);
            }
        }
        Some(ImagePlacement {
            source,
            destination,
        })
    }
}
impl<A: Clone + PartialEq> Scene<A> {
    pub fn image_fit(&mut self, area: Rect, image: &Image, fit: ImageFit) {
        self.image_at(area, image, fit, pt(0.5, 0.5), 0.)
    }
    pub fn image_at(
        &mut self,
        area: Rect,
        image: &Image,
        fit: ImageFit,
        position: Point,
        radius: f32,
    ) {
        if !self.visible(area) {
            return;
        }
        let Some(p) = fit.placement(image, area, position) else {
            return;
        };
        let mut v = image.clone();
        v.crop = if fit == ImageFit::Cover {
            Some(p.source)
        } else {
            None
        };
        v.radius = radius.max(0.);
        self.push(p.destination, Paint::Image(v));
    }
}
