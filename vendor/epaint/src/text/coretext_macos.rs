//! Native macOS CoreText + CoreGraphics glyph rasterizer for `epaint`.
//!
//! Produces crisp, hinted, stem-darkened glyphs matching native macOS apps (Chrome, Safari,
//! Telegram) on both 1x non-Retina and 2x Retina displays.

#![allow(unsafe_code)]

use core::ffi::c_void;
use std::ptr;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct CGPoint {
    x: f64,
    y: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct CGSize {
    width: f64,
    height: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct CGRect {
    origin: CGPoint,
    size: CGSize,
}

const K_CT_FONT_ORIENTATION_DEFAULT: u32 = 0;
const K_CG_IMAGE_ALPHA_NONE: u32 = 0;

/// Inverse of `epaint::FontImage::srgba_pixels` default gamma (`0.55`), so CoreText's
/// already-gamma-encoded sRGB coverage passes through `srgba_pixels(None)` unmodified.
const EPAINT_INV_GAMMA: f32 = 1.0 / 0.55;

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFDataCreate(allocator: *const c_void, bytes: *const u8, length: isize) -> *const c_void;
    fn CFArrayGetCount(the_array: *const c_void) -> isize;
    fn CFArrayGetValueAtIndex(the_array: *const c_void, idx: isize) -> *const c_void;
    fn CFRetain(cf: *const c_void) -> *const c_void;
    fn CFRelease(cf: *const c_void);
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGDataProviderCreateWithCFData(data: *const c_void) -> *const c_void;
    fn CGFontCreateWithDataProvider(provider: *const c_void) -> *const c_void;
    fn CGColorSpaceCreateDeviceGray() -> *const c_void;
    fn CGBitmapContextCreate(
        data: *mut c_void,
        width: usize,
        height: usize,
        bits_per_component: usize,
        bytes_per_row: usize,
        space: *const c_void,
        bitmap_info: u32,
    ) -> *const c_void;
    fn CGContextSetGrayFillColor(c: *const c_void, gray: f64, alpha: f64);
    fn CGContextFillRect(c: *const c_void, rect: CGRect);
    fn CGContextSetAllowsAntialiasing(c: *const c_void, allows: bool);
    fn CGContextSetShouldAntialias(c: *const c_void, should: bool);
    fn CGContextSetAllowsFontSmoothing(c: *const c_void, allows: bool);
    fn CGContextSetShouldSmoothFonts(c: *const c_void, should: bool);
    fn CGContextSetAllowsFontSubpixelPositioning(c: *const c_void, allows: bool);
    fn CGContextSetShouldSubpixelPositionFonts(c: *const c_void, should: bool);
    fn CGContextSetAllowsFontSubpixelQuantization(c: *const c_void, allows: bool);
    fn CGContextSetShouldSubpixelQuantizeFonts(c: *const c_void, should: bool);
}

#[link(name = "CoreText", kind = "framework")]
extern "C" {
    fn CTFontManagerCreateFontDescriptorsFromData(data: *const c_void) -> *const c_void;
    fn CTFontCreateWithFontDescriptor(
        descriptor: *const c_void,
        size: f64,
        matrix: *const c_void,
    ) -> *const c_void;
    fn CTFontCreateWithGraphicsFont(
        graphics_font: *const c_void,
        size: f64,
        matrix: *const c_void,
        attributes: *const c_void,
    ) -> *const c_void;
    fn CTFontGetBoundingRectsForGlyphs(
        font: *const c_void,
        orientation: u32,
        glyphs: *const u16,
        bounding_rects: *mut CGRect,
        count: isize,
    ) -> CGRect;
    fn CTFontDrawGlyphs(
        font: *const c_void,
        glyphs: *const u16,
        positions: *const CGPoint,
        count: usize,
        context: *const c_void,
    );
}

/// Owned handle to a parsed CoreText font face (`CTFontDescriptorRef` or `CGFontRef`).
pub(super) struct CoreTextFace {
    descriptor: *const c_void,
    cg_font: *const c_void,
}

unsafe impl Send for CoreTextFace {}
unsafe impl Sync for CoreTextFace {}

impl Clone for CoreTextFace {
    fn clone(&self) -> Self {
        unsafe {
            if !self.descriptor.is_null() {
                CFRetain(self.descriptor);
            }
            if !self.cg_font.is_null() {
                CFRetain(self.cg_font);
            }
        }
        Self {
            descriptor: self.descriptor,
            cg_font: self.cg_font,
        }
    }
}

impl Drop for CoreTextFace {
    fn drop(&mut self) {
        unsafe {
            if !self.descriptor.is_null() {
                CFRelease(self.descriptor);
            }
            if !self.cg_font.is_null() {
                CFRelease(self.cg_font);
            }
        }
    }
}

impl CoreTextFace {
    pub(super) fn from_bytes(bytes: &[u8], face_index: u32) -> Option<Self> {
        if bytes.is_empty() {
            return None;
        }
        unsafe {
            let cf_data = CFDataCreate(ptr::null(), bytes.as_ptr(), bytes.len() as isize);
            if cf_data.is_null() {
                return None;
            }
            let descriptors = CTFontManagerCreateFontDescriptorsFromData(cf_data);
            if !descriptors.is_null() {
                let count = CFArrayGetCount(descriptors);
                let idx = face_index as isize;
                if count > 0 && idx >= 0 && idx < count {
                    let desc = CFArrayGetValueAtIndex(descriptors, idx);
                    if !desc.is_null() {
                        CFRetain(desc);
                        CFRelease(descriptors);
                        CFRelease(cf_data);
                        return Some(Self {
                            descriptor: desc,
                            cg_font: ptr::null(),
                        });
                    }
                }
                CFRelease(descriptors);
            }
            if face_index == 0 {
                let provider = CGDataProviderCreateWithCFData(cf_data);
                CFRelease(cf_data);
                if provider.is_null() {
                    return None;
                }
                let cg_font = CGFontCreateWithDataProvider(provider);
                CFRelease(provider);
                if !cg_font.is_null() {
                    return Some(Self {
                        descriptor: ptr::null(),
                        cg_font,
                    });
                }
                return None;
            }
            CFRelease(cf_data);
            None
        }
    }

    pub(super) fn instantiate(&self, em_size_px: f32) -> Option<CoreTextFont> {
        if !(em_size_px.is_finite() && em_size_px > 0.0) {
            return None;
        }
        let size = em_size_px as f64;
        unsafe {
            let ct_font = if !self.descriptor.is_null() {
                CTFontCreateWithFontDescriptor(self.descriptor, size, ptr::null())
            } else if !self.cg_font.is_null() {
                CTFontCreateWithGraphicsFont(self.cg_font, size, ptr::null(), ptr::null())
            } else {
                ptr::null()
            };
            if ct_font.is_null() {
                None
            } else {
                Some(CoreTextFont { ct_font })
            }
        }
    }
}

/// Owned handle to a sized immutable `CTFontRef`.
pub(super) struct CoreTextFont {
    ct_font: *const c_void,
}

unsafe impl Send for CoreTextFont {}
unsafe impl Sync for CoreTextFont {}

impl Drop for CoreTextFont {
    fn drop(&mut self) {
        unsafe {
            if !self.ct_font.is_null() {
                CFRelease(self.ct_font);
            }
        }
    }
}

pub(super) struct RasterizedGlyph {
    pub(super) width: usize,
    pub(super) height: usize,
    /// Offset from glyph origin (baseline) in physical pixels, Y-down (`epaint` convention).
    pub(super) offset_x: i32,
    pub(super) offset_y: i32,
    /// Pre-compensated coverage values (`0.0..=1.0`) ready for `epaint::FontImage`.
    pub(super) pixels: Vec<f32>,
}

impl CoreTextFont {
    pub(super) fn rasterize_glyph(&self, glyph_id: u16) -> Option<RasterizedGlyph> {
        if self.ct_font.is_null() || glyph_id == 0 {
            return None;
        }
        unsafe {
            let mut rect = CGRect::default();
            let bbox = CTFontGetBoundingRectsForGlyphs(
                self.ct_font,
                K_CT_FONT_ORIENTATION_DEFAULT,
                &glyph_id,
                &mut rect,
                1,
            );
            if bbox.size.width <= 0.0
                || bbox.size.height <= 0.0
                || !bbox.size.width.is_finite()
                || !bbox.size.height.is_finite()
            {
                return None;
            }

            let min_x = bbox.origin.x.floor() as i32 - 1;
            let max_x = (bbox.origin.x + bbox.size.width).ceil() as i32 + 1;
            let min_y = bbox.origin.y.floor() as i32 - 1;
            let max_y = (bbox.origin.y + bbox.size.height).ceil() as i32 + 1;

            let raw_w = (max_x - min_x).max(0) as usize;
            let raw_h = (max_y - min_y).max(0) as usize;
            if raw_w == 0 || raw_h == 0 || raw_w > 1024 || raw_h > 1024 {
                return None;
            }

            let mut buf = vec![255u8; raw_w * raw_h];
            let color_space = CGColorSpaceCreateDeviceGray();
            if color_space.is_null() {
                return None;
            }
            let ctx = CGBitmapContextCreate(
                buf.as_mut_ptr().cast(),
                raw_w,
                raw_h,
                8,
                raw_w,
                color_space,
                K_CG_IMAGE_ALPHA_NONE,
            );
            CFRelease(color_space);
            if ctx.is_null() {
                return None;
            }

            CGContextSetGrayFillColor(ctx, 1.0, 1.0);
            CGContextFillRect(
                ctx,
                CGRect {
                    origin: CGPoint { x: 0.0, y: 0.0 },
                    size: CGSize {
                        width: raw_w as f64,
                        height: raw_h as f64,
                    },
                },
            );

            CGContextSetAllowsAntialiasing(ctx, true);
            CGContextSetShouldAntialias(ctx, true);
            CGContextSetAllowsFontSmoothing(ctx, true);
            CGContextSetShouldSmoothFonts(ctx, true);
            CGContextSetAllowsFontSubpixelPositioning(ctx, false);
            CGContextSetShouldSubpixelPositionFonts(ctx, false);
            CGContextSetAllowsFontSubpixelQuantization(ctx, false);
            CGContextSetShouldSubpixelQuantizeFonts(ctx, false);

            CGContextSetGrayFillColor(ctx, 0.0, 1.0);
            let pos = CGPoint {
                x: (-min_x) as f64,
                y: (-min_y) as f64,
            };
            CTFontDrawGlyphs(self.ct_font, &glyph_id, &pos, 1, ctx);
            CFRelease(ctx);

            // Trim completely white (zero-coverage) outer margins for compact atlas packing.
            let mut trim_top = 0usize;
            while trim_top < raw_h
                && buf[trim_top * raw_w..(trim_top + 1) * raw_w]
                    .iter()
                    .all(|&b| b == 255)
            {
                trim_top += 1;
            }
            if trim_top == raw_h {
                return None;
            }
            let mut trim_bottom = raw_h;
            while trim_bottom > trim_top
                && buf[(trim_bottom - 1) * raw_w..trim_bottom * raw_w]
                    .iter()
                    .all(|&b| b == 255)
            {
                trim_bottom -= 1;
            }
            let mut trim_left = raw_w;
            let mut trim_right = 0usize;
            for y in trim_top..trim_bottom {
                let row = &buf[y * raw_w..(y + 1) * raw_w];
                if let Some(lx) = row.iter().position(|&b| b < 255) {
                    trim_left = trim_left.min(lx);
                }
                if let Some(rx) = row.iter().rposition(|&b| b < 255) {
                    trim_right = trim_right.max(rx + 1);
                }
            }
            if trim_left >= trim_right || trim_top >= trim_bottom {
                return None;
            }

            let width = trim_right - trim_left;
            let height = trim_bottom - trim_top;
            let mut pixels = Vec::with_capacity(width * height);
            for y in trim_top..trim_bottom {
                let row = &buf[y * raw_w..(y + 1) * raw_w];
                for &gray in &row[trim_left..trim_right] {
                    let cov = (255u8.saturating_sub(gray)) as f32 / 255.0;
                    let compensated = if cov <= 0.0 {
                        0.0
                    } else if cov >= 1.0 {
                        1.0
                    } else {
                        cov.powf(EPAINT_INV_GAMMA)
                    };
                    pixels.push(compensated);
                }
            }

            let offset_x = min_x + trim_left as i32;
            let offset_y = -(max_y - trim_top as i32);

            Some(RasterizedGlyph {
                width,
                height,
                offset_x,
                offset_y,
                pixels,
            })
        }
    }
}
