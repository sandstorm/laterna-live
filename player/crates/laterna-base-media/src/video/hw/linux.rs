//! Linux: a VAAPI frame mapped as DRM PRIME: dma-buf planes, each imported as a texture through EGL.

use ff::ffi::AVPixelFormat;
use ffmpeg_next as ff;

use super::gpu_picture::{semi_planar, GpuFrame, Surface};
use crate::video::picture::Layout;

/// The dma-buf planes of a mapped NV12 or P010 frame; None: another format, or not two planes.
pub(super) fn surface(f: &GpuFrame) -> Option<(Surface, Layout)> {
    use laterna_base_gl::external::DmaBufPlane;
    /// libavutil/hwcontext_drm.h (not installed by every FFmpeg build)
    #[repr(C)]
    struct Object {
        fd: i32,
        size: usize,
        format_modifier: u64,
    }
    #[repr(C)]
    struct Plane {
        object_index: i32,
        offset: isize,
        pitch: isize,
    }
    #[repr(C)]
    struct Layer {
        format: u32,
        nb_planes: i32,
        planes: [Plane; 4],
    }
    #[repr(C)]
    struct Descriptor {
        nb_objects: i32,
        objects: [Object; 4],
        nb_layers: i32,
        layers: [Layer; 4],
    }
    const fn fourcc(s: &[u8; 4]) -> u32 {
        u32::from_le_bytes(*s)
    }
    const MOD_INVALID: u64 = 0x00ff_ffff_ffff_ffff;
    unsafe {
        let d = ((*f.drm.as_ptr()).data[0] as *const Descriptor).as_ref()?;
        let frames = (*f.frame.as_ptr()).hw_frames_ctx;
        if frames.is_null() {
            return None;
        }
        let layout = match (*((*frames).data as *const ff::ffi::AVHWFramesContext)).sw_format {
            AVPixelFormat::AV_PIX_FMT_NV12 => semi_planar(1, f.colour),
            AVPixelFormat::AV_PIX_FMT_P010LE => semi_planar(2, f.colour),
            _ => return None,
        };
        let (w, h) = (f.frame.width() as usize, f.frame.height() as usize);
        // each plane of each layer, with the fourcc of that plane alone
        let mut planes = vec![];
        for layer in &d.layers[..d.nb_layers.clamp(0, 4) as usize] {
            for (j, p) in layer.planes[..layer.nb_planes.clamp(0, 4) as usize].iter().enumerate() {
                let i = planes.len();
                let single = match (&layer.format.to_le_bytes(), j) {
                    (b"NV12", 0) | (b"R8  ", _) => fourcc(b"R8  "),
                    (b"NV12", 1) | (b"GR88", _) => fourcc(b"GR88"),
                    (b"P010", 0) | (b"R16 ", _) => fourcc(b"R16 "),
                    (b"P010", 1) | (b"GR32", _) => fourcc(b"GR32"),
                    _ => return None,
                };
                let o = d.objects.get(p.object_index as usize)?;
                let (pw, ph) = layout.plane_size(i, w, h);
                planes.push(DmaBufPlane {
                    fd: o.fd,
                    fourcc: single,
                    width: pw as i32,
                    height: ph as i32,
                    offset: p.offset as u32,
                    pitch: p.pitch as u32,
                    modifier: (o.format_modifier != MOD_INVALID).then_some(o.format_modifier),
                });
            }
        }
        (planes.len() == 2).then_some((Surface::DmaBuf(planes), layout))
    }
}
