//! swscale to RGBA, for the pixel formats the shader does not read, with the frame's matrix and range so the colours
//! match the shader's.

use ffmpeg_next as ff;
use ff::software::scaling::{Context, Flags};

use crate::video::colour::Colour;

/// What a scaling context is made for: format, width, height, colour
type Key = (ff::format::Pixel, u32, u32, Colour);

/// swscale to RGBA for the formats the shader does not read, made again when the format or size changes
#[derive(Default)]
pub(crate) struct Scaler(Option<(Key, Context)>);

impl Scaler {
    pub(super) fn rgba(&mut self, frame: &ff::frame::Video, colour: Colour) -> Result<ff::frame::Video, String> {
        let key = (frame.format(), frame.width(), frame.height(), colour);
        if self.0.as_ref().map(|s| s.0) != Some(key) {
            self.0 = Some((key, context(frame, colour)?));
        }
        let mut out = ff::frame::Video::empty();
        self.0.as_mut().unwrap().1.run(frame, &mut out).map_err(|e| e.to_string())?;
        Ok(out)
    }
}

/// A context from the frame's format to RGBA of the same size, chroma interpolated, with the frame's colour
fn context(frame: &ff::frame::Video, colour: Colour) -> Result<Context, String> {
    let (w, h) = (frame.width(), frame.height());
    let flags = Flags::BILINEAR | Flags::ACCURATE_RND | Flags::FULL_CHR_H_INT;
    let context = Context::get(frame.format(), w, h, ff::format::Pixel::RGBA, w, h, flags);
    let mut context = context.map_err(|e| e.to_string())?;
    unsafe {
        let source = ff::ffi::sws_getCoefficients(colour.sws_colorspace());
        let destination = ff::ffi::sws_getCoefficients(ff::ffi::SWS_CS_DEFAULT as i32);
        let (brightness, contrast, saturation) = (0, 1 << 16, 1 << 16);
        let full_range = colour.full_range as i32;
        let sws = context.as_mut_ptr();
        // the destination is full range RGB
        ff::ffi::sws_setColorspaceDetails(sws, source, full_range, destination, 1, brightness, contrast, saturation);
    }
    Ok(context)
}
