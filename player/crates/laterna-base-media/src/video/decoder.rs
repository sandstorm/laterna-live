//! Opening a file for decoding: its best video stream, a decoder for it (libvpx for VP9 with alpha, the GPU's
//! decoder attached when asked), and the stream's times.

use std::path::Path;

use ffmpeg_next as ff;

use super::hw;
use super::reader::Decode;

/// The decoder, and the hardware it uses (dropped after it)
pub(super) struct Decoder {
    pub(super) decoder: ff::decoder::Video,
    pub(super) hw: Option<hw::Hardware>,
}

/// A file open for decoding.
pub(super) struct Opened {
    pub(super) input: ff::format::context::Input,
    /// the video stream's index
    pub(super) stream: usize,
    /// seconds per timestamp unit
    pub(super) time_base: f64,
    /// the stream's first timestamp
    pub(super) start: i64,
    pub(super) decoder: Decoder,
    /// seconds
    pub(super) duration: f64,
}

pub(super) fn open(path: &Path, decode: Decode) -> Result<Opened, String> {
    ff::init().map_err(|e| e.to_string())?;
    let input = ff::format::input(&path).map_err(|e| format!("{}: {}", path.display(), e))?;
    let stream = input.streams().best(ff::media::Type::Video).ok_or(format!("{}: no video stream", path.display()))?;
    let index = stream.index();
    let time_base = f64::from(stream.time_base());
    let start = if stream.start_time() == ff::ffi::AV_NOPTS_VALUE { 0 } else { stream.start_time() };
    let mut context = ff::codec::context::Context::from_parameters(stream.parameters()).map_err(|e| e.to_string())?;
    let alpha = has_alpha(&stream);
    let hw = match decode {
        Decode::Software => None,
        Decode::Hardware { keep_on_gpu } => unsafe { hw::Hardware::attach(context.as_mut_ptr(), alpha, keep_on_gpu) },
    };
    // VP9 alpha is a second stream beside the picture: only libvpx decodes it
    let vp9_alpha = alpha && context.id() == ff::codec::Id::VP9;
    let libvpx = if vp9_alpha { ff::decoder::find_by_name("libvpx-vp9") } else { None };
    let decoder = match libvpx {
        Some(codec) => context.decoder().open_as(codec).and_then(|opened| opened.video()),
        None => context.decoder().video(),
    };
    let decoder = Decoder { decoder: decoder.map_err(|e| e.to_string())?, hw };
    let duration = if input.duration() > 0 {
        input.duration() as f64 / f64::from(ff::ffi::AV_TIME_BASE)
    } else {
        stream.duration() as f64 * time_base
    };
    Ok(Opened { stream: index, time_base, start, decoder, duration, input })
}

/// The stream has alpha: a pixel format with it (ProRes 4444), or WebM's alpha_mode (VP9 alpha)
fn has_alpha(stream: &ff::format::stream::Stream) -> bool {
    let format = unsafe { (*stream.parameters().as_ptr()).format };
    let pixel_format = unsafe { std::mem::transmute::<i32, ff::ffi::AVPixelFormat>(format) };
    let descriptor = unsafe { ff::ffi::av_pix_fmt_desc_get(pixel_format).as_ref() };
    let alpha_format = descriptor.is_some_and(|d| d.flags & ff::ffi::AV_PIX_FMT_FLAG_ALPHA as u64 != 0);
    alpha_format || stream.metadata().get("alpha_mode") == Some("1")
}
