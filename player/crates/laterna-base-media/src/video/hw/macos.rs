//! macOS: a VideoToolbox frame is a CVPixelBuffer on an IOSurface; its planes bind as textures through ANGLE.

use std::ffi::c_void;

use super::gpu_picture::{semi_planar, GpuFrame, Surface};
use crate::video::colour::Colour;
use crate::video::picture::{Kind, Layout};

/// The CoreVideo, IOSurface and CoreFoundation calls used here.
mod core_video {
    use std::ffi::c_void;
    #[link(name = "CoreVideo", kind = "framework")]
    extern "C" {
        pub fn CVPixelBufferGetIOSurface(pb: *mut c_void) -> *mut c_void;
        pub fn CVPixelBufferGetPixelFormatType(pb: *mut c_void) -> u32;
    }
    #[link(name = "IOSurface", kind = "framework")]
    extern "C" {
        pub fn IOSurfaceGetID(s: *mut c_void) -> u32;
        pub fn IOSurfaceGetPlaneCount(s: *mut c_void) -> usize;
        pub fn IOSurfaceGetWidthOfPlane(s: *mut c_void, plane: usize) -> usize;
        pub fn IOSurfaceGetHeightOfPlane(s: *mut c_void, plane: usize) -> usize;
        pub fn IOSurfaceGetWidth(s: *mut c_void) -> usize;
        pub fn IOSurfaceGetHeight(s: *mut c_void) -> usize;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        pub fn CFRetain(p: *const c_void) -> *const c_void;
        pub fn CFRelease(p: *const c_void);
    }
}

/// An IOSurface kept alive (and its id unique) while held
pub(crate) struct Retained(*mut c_void);
impl Retained {
    pub(crate) fn new(surface: *mut c_void) -> Retained {
        unsafe { core_video::CFRetain(surface) };
        Retained(surface)
    }
}
impl Drop for Retained {
    fn drop(&mut self) {
        unsafe { core_video::CFRelease(self.0) };
    }
}

/// The IOSurface under a VideoToolbox frame, and how its planes are read; None: a pixel format the shader does not read.
pub(super) fn surface(f: &GpuFrame) -> Option<(Surface, Layout)> {
    use core_video::*;
    const GL_RED: u32 = 0x1903;
    const GL_RG: u32 = 0x8227;
    const GL_BGRA_EXT: u32 = 0x80E1;
    const GL_UNSIGNED_BYTE: u32 = 0x1401;
    const GL_UNSIGNED_SHORT: u32 = 0x1403;
    unsafe {
        let pb = (*f.frame.as_ptr()).data[3] as *mut c_void;
        if pb.is_null() {
            return None;
        }
        let s = CVPixelBufferGetIOSurface(pb);
        if s.is_null() {
            return None;
        }
        let fourcc = CVPixelBufferGetPixelFormatType(pb).to_be_bytes();
        // texels wide and high, GL format and type
        let plane = |i: usize, format, ty| {
            (IOSurfaceGetWidthOfPlane(s, i) as i32, IOSurfaceGetHeightOfPlane(s, i) as i32, format, ty)
        };
        let full = |c: Colour| Colour { full_range: c.full_range || matches!(&fourcc, b"420f" | b"xf20"), ..c };
        let (planes, layout) = match &fourcc {
            b"420v" | b"420f" if IOSurfaceGetPlaneCount(s) == 2 => (
                vec![plane(0, GL_RED, GL_UNSIGNED_BYTE), plane(1, GL_RG, GL_UNSIGNED_BYTE)],
                semi_planar(1, full(f.colour)),
            ),
            b"x420" | b"xf20" if IOSurfaceGetPlaneCount(s) == 2 => (
                vec![plane(0, GL_RED, GL_UNSIGNED_SHORT), plane(1, GL_RG, GL_UNSIGNED_SHORT)],
                semi_planar(2, full(f.colour)),
            ),
            // bound as GL_BGRA_EXT, read as RGBA
            b"BGRA" => (
                vec![(IOSurfaceGetWidth(s) as i32, IOSurfaceGetHeight(s) as i32, GL_BGRA_EXT, GL_UNSIGNED_BYTE)],
                Layout { kind: Kind::Rgba, alpha: true, chroma_shift: (0, 0), bytes: 1, scale: 1.0, colour: f.colour },
            ),
            _ => return None,
        };
        Some((Surface::IoSurface { surface: s, id: IOSurfaceGetID(s), planes }, layout))
    }
}
