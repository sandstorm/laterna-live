//! Hardware decoding set up on a decoder (`Hardware::attach`), and its frames as pictures: kept on the GPU or
//! copied to memory.

use std::ffi::c_void;
use std::sync::Arc;

use ff::ffi::{AVBufferRef, AVCodec, AVCodecContext, AVHWDeviceType, AVPixelFormat};
use ffmpeg_next as ff;

use super::gpu_picture::{GpuFrame, GpuPicture};
use crate::video::picture::{self, Picture, Scaler};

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

/// The platform's hardware device, and the pixel format of the frames it decodes.
type Device = Option<(AVHWDeviceType, AVPixelFormat)>;
#[cfg(target_os = "macos")]
const DEVICE: Device = Some((AVHWDeviceType::AV_HWDEVICE_TYPE_VIDEOTOOLBOX, AVPixelFormat::AV_PIX_FMT_VIDEOTOOLBOX));
#[cfg(target_os = "linux")]
const DEVICE: Device = Some((AVHWDeviceType::AV_HWDEVICE_TYPE_VAAPI, AVPixelFormat::AV_PIX_FMT_VAAPI));
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
const DEVICE: Device = None;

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
        if codec.is_null() || !has_hw_config(codec, device_type, hw) {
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

/// The codec decodes on `device_type` into frames of `hw`, set up by a device context.
unsafe fn has_hw_config(codec: *const AVCodec, device_type: AVHWDeviceType, hw: AVPixelFormat) -> bool {
    use ff::ffi::*;
    let by_device_context = AV_CODEC_HW_CONFIG_METHOD_HW_DEVICE_CTX as i32;
    let mut configs = (0..).map_while(|i| avcodec_get_hw_config(codec, i).as_ref());
    configs.any(|c| c.device_type == device_type && c.pix_fmt == hw && c.methods & by_device_context != 0)
}

/// a hardware frame copied to memory
pub(super) fn download(frame: &ff::frame::Video, scaler: &mut Scaler) -> Result<Picture, String> {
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
