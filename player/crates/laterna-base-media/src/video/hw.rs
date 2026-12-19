//! Hardware decoding through FFmpeg's hwaccels (VideoToolbox on macOS, VAAPI on Linux), and what a frame the GPU
//! decoded is underneath (a CVPixelBuffer's IOSurface, a VA surface exported as dma-buf). Every FFmpeg hwaccel call
//! and the CoreVideo calls are in this module.

use std::ffi::c_void;
use std::sync::Arc;

use ffmpeg_next as ff;
use ff::ffi::{AVBufferRef, AVCodecContext, AVPixelFormat};

use super::colour::Colour;
use super::picture::{self, Kind, Layout, Picture, Scaler};

/// the pixel formats `get_format` picks from (`AVCodecContext::opaque` points here)
struct Formats {
    hw: AVPixelFormat,
    /// a format to ask the decoder for instead of its own (ProRes 4444 with alpha on VideoToolbox: BGRA)
    sw: Option<AVPixelFormat>,
}

/// Hardware decoding set up for a decoder. Dropped after the decoder (its context points at `formats`).
pub(crate) struct Hardware {
    device: *mut AVBufferRef,
    formats: Box<Formats>,
    keep_on_gpu: bool,
    /// frames could not be exported (dma-buf): download them from now on
    export_failed: bool,
}
// an FFmpeg device reference, used by the decoder thread only
unsafe impl Send for Hardware {}

impl Drop for Hardware {
    fn drop(&mut self) {
        unsafe { ff::ffi::av_buffer_unref(&mut self.device) };
    }
}

#[cfg(target_os = "macos")]
const DEVICE: Option<(ff::ffi::AVHWDeviceType, AVPixelFormat)> = Some((ff::ffi::AVHWDeviceType::AV_HWDEVICE_TYPE_VIDEOTOOLBOX, AVPixelFormat::AV_PIX_FMT_VIDEOTOOLBOX));
#[cfg(target_os = "linux")]
const DEVICE: Option<(ff::ffi::AVHWDeviceType, AVPixelFormat)> = Some((ff::ffi::AVHWDeviceType::AV_HWDEVICE_TYPE_VAAPI, AVPixelFormat::AV_PIX_FMT_VAAPI));
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
const DEVICE: Option<(ff::ffi::AVHWDeviceType, AVPixelFormat)> = None;

/// frames the decoder keeps beyond its own: decoded ahead (3), the shown and the next one, and those the GPU still
/// reads (up to 3)
const EXTRA_HW_FRAMES: i32 = 8;

impl Hardware {
    /// Sets up hardware decoding on `ctx` (before it opens) when the platform's device opens and has this codec;
    /// None: decode in software. `alpha`: the stream has alpha (VP9 alpha needs libvpx: software).
    ///
    /// # Safety
    /// `ctx` is a codec context that has not been opened; the result outlives it.
    pub(crate) unsafe fn attach(ctx: *mut AVCodecContext, alpha: bool, keep_on_gpu: bool) -> Option<Hardware> {
        use ff::ffi::*;
        let (device_type, hw) = DEVICE?;
        let codec_id = (*ctx).codec_id;
        if alpha && codec_id != AVCodecID::AV_CODEC_ID_PRORES {
            return None;
        }
        let codec = avcodec_find_decoder(codec_id);
        if codec.is_null() || !(0..).map_while(|i| avcodec_get_hw_config(codec, i).as_ref()).any(|c| c.device_type == device_type && c.pix_fmt == hw && c.methods & AV_CODEC_HW_CONFIG_METHOD_HW_DEVICE_CTX as i32 != 0) {
            return None;
        }
        let mut device = std::ptr::null_mut();
        if av_hwdevice_ctx_create(&mut device, device_type, std::ptr::null(), std::ptr::null_mut(), 0) < 0 {
            return None;
        }
        // ProRes 4444 on VideoToolbox: its own y416 cannot be bound as a texture; BGRA can (and keeps alpha)
        let sw = (alpha && cfg!(target_os = "macos")).then_some(AVPixelFormat::AV_PIX_FMT_BGRA);
        let mut formats = Box::new(Formats { hw, sw });
        (*ctx).hw_device_ctx = av_buffer_ref(device);
        (*ctx).opaque = &mut *formats as *mut Formats as *mut c_void;
        (*ctx).get_format = Some(get_format);
        (*ctx).extra_hw_frames = EXTRA_HW_FRAMES;
        Some(Hardware { device, formats, keep_on_gpu, export_failed: false })
    }

    /// A decoded frame as a picture: kept on the GPU, or copied to memory (`keep_on_gpu` off, or a frame the decoder
    /// made in software after all)
    pub(crate) fn picture(&mut self, frame: ff::frame::Video, scaler: &mut Scaler) -> Result<Picture, String> {
        let on_gpu = unsafe { (*frame.as_ptr()).format } == self.formats.hw as i32;
        if !on_gpu {
            return picture::from_frame(frame, scaler, false);
        }
        if self.keep_on_gpu && !self.export_failed {
            match GpuFrame::new(frame) {
                Ok(g) => return Ok(Picture::Gpu(GpuPicture(Arc::new(g)))),
                Err(frame) => {
                    self.export_failed = true;
                    return download(&frame, scaler);
                }
            }
        }
        download(&frame, scaler)
    }
}

unsafe extern "C" fn get_format(ctx: *mut AVCodecContext, list: *const AVPixelFormat) -> AVPixelFormat {
    use ff::ffi::*;
    let formats = &*((*ctx).opaque as *const Formats);
    let mut p = list;
    while *p != AVPixelFormat::AV_PIX_FMT_NONE {
        if *p == formats.hw {
            if let Some(sw) = formats.sw {
                let mut frames = std::ptr::null_mut();
                if avcodec_get_hw_frames_parameters(ctx, (*ctx).hw_device_ctx, formats.hw, &mut frames) >= 0 {
                    (*((*frames).data as *mut AVHWFramesContext)).sw_format = sw;
                    if av_hwframe_ctx_init(frames) >= 0 {
                        av_buffer_unref(&mut (*ctx).hw_frames_ctx);
                        (*ctx).hw_frames_ctx = frames;
                    } else {
                        av_buffer_unref(&mut frames);
                    }
                }
            }
            return formats.hw;
        }
        p = p.add(1);
    }
    // no hardware for this stream after all (a profile the decoder lacks): FFmpeg's software choice
    avcodec_default_get_format(ctx, list)
}

/// a hardware frame copied to memory
fn download(frame: &ff::frame::Video, scaler: &mut Scaler) -> Result<Picture, String> {
    let mut sw = ff::frame::Video::empty();
    unsafe {
        let r = ff::ffi::av_hwframe_transfer_data(sw.as_mut_ptr(), frame.as_ptr(), 0);
        if r < 0 {
            return Err(format!("video: copying a hardware frame failed ({})", ff::Error::from(r)));
        }
        ff::ffi::av_frame_copy_props(sw.as_mut_ptr(), frame.as_ptr());
    }
    picture::from_frame(sw, scaler, true)
}

/// A frame in the GPU decoder's memory. Cloning shares it; the decoder reuses the memory once every clone is gone.
#[derive(Clone)]
pub struct GpuPicture(Arc<GpuFrame>);

struct GpuFrame {
    frame: ff::frame::Video,
    /// Linux: the frame mapped as DRM PRIME (dma-buf file descriptors), holding a reference to `frame`
    #[cfg(target_os = "linux")]
    drm: ff::frame::Video,
    colour: Colour,
}

impl GpuFrame {
    #[cfg(not(target_os = "linux"))]
    fn new(frame: ff::frame::Video) -> Result<GpuFrame, ff::frame::Video> {
        Ok(GpuFrame { colour: Colour::of(&frame), frame })
    }

    #[cfg(target_os = "linux")]
    fn new(frame: ff::frame::Video) -> Result<GpuFrame, ff::frame::Video> {
        let mut drm = ff::frame::Video::empty();
        unsafe {
            (*drm.as_mut_ptr()).format = AVPixelFormat::AV_PIX_FMT_DRM_PRIME as i32;
            if ff::ffi::av_hwframe_map(drm.as_mut_ptr(), frame.as_ptr(), ff::ffi::AV_HWFRAME_MAP_READ as i32) < 0 {
                return Err(frame);
            }
        }
        Ok(GpuFrame { colour: Colour::of(&frame), frame, drm })
    }
}

impl GpuPicture {
    pub fn width(&self) -> usize {
        self.0.frame.width() as usize
    }

    pub fn height(&self) -> usize {
        self.0.frame.height() as usize
    }

    /// The frame copied to memory (when its memory cannot be bound as textures)
    pub fn download(&self) -> Result<Picture, String> {
        download(&self.0.frame, &mut Scaler::default())
    }

    /// the frame's planes as the GPU can bind them, and how to read them; None: a format the shader does not read
    pub(crate) fn surface(&self) -> Option<(Surface, Layout)> {
        surface(&self.0)
    }
}

/// The memory of a hardware frame, plane by plane
pub(crate) enum Surface {
    /// an IOSurface (retained by the frame), its id, and per plane: texels wide and high, GL format and type
    #[cfg(target_os = "macos")]
    IoSurface { surface: *mut c_void, id: u32, planes: Vec<(i32, i32, u32, u32)> },
    /// dma-buf planes (file descriptors owned by the frame)
    #[cfg(target_os = "linux")]
    DmaBuf(Vec<laterna_base_gl::external::DmaBufPlane>),
}

fn semi_planar(bytes: u8, colour: Colour) -> Layout {
    Layout { kind: Kind::SemiPlanar, alpha: false, chroma_shift: (1, 1), bytes, scale: if bytes == 2 { 1.0 / 256.0 } else { 1.0 }, colour }
}

#[cfg(target_os = "macos")]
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
#[cfg(target_os = "macos")]
pub(crate) struct Retained(*mut c_void);
#[cfg(target_os = "macos")]
impl Retained {
    pub(crate) fn new(surface: *mut c_void) -> Retained {
        unsafe { core_video::CFRetain(surface) };
        Retained(surface)
    }
}
#[cfg(target_os = "macos")]
impl Drop for Retained {
    fn drop(&mut self) {
        unsafe { core_video::CFRelease(self.0) };
    }
}

#[cfg(target_os = "macos")]
fn surface(f: &GpuFrame) -> Option<(Surface, Layout)> {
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
        let plane = |i: usize, format, ty| (IOSurfaceGetWidthOfPlane(s, i) as i32, IOSurfaceGetHeightOfPlane(s, i) as i32, format, ty);
        let full = |c: Colour| Colour { full_range: c.full_range || matches!(&fourcc, b"420f" | b"xf20"), ..c };
        let (planes, layout) = match &fourcc {
            b"420v" | b"420f" if IOSurfaceGetPlaneCount(s) == 2 => (vec![plane(0, GL_RED, GL_UNSIGNED_BYTE), plane(1, GL_RG, GL_UNSIGNED_BYTE)], semi_planar(1, full(f.colour))),
            b"x420" | b"xf20" if IOSurfaceGetPlaneCount(s) == 2 => (vec![plane(0, GL_RED, GL_UNSIGNED_SHORT), plane(1, GL_RG, GL_UNSIGNED_SHORT)], semi_planar(2, full(f.colour))),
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

#[cfg(target_os = "linux")]
fn surface(f: &GpuFrame) -> Option<(Surface, Layout)> {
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

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn surface(_: &GpuFrame) -> Option<(Surface, Layout)> {
    None
}
