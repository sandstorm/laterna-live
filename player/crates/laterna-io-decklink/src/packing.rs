//! A rendered frame packed on the GPU into the card's pixel format and read back without waiting.

use laterna_base_gl::pack::{Format, Packer};
use laterna_base_gl::{Gl, GLuint};
use parking_lot::Mutex;

use crate::sender::Back;

/// The packer of one output, made on the first frame (in the context that renders).
pub(crate) struct CardPacker {
    width: i32,
    height: i32,
    /// 8-bit YUV 4:2:2 without a keyer, BGRA for the keyers
    format: Format,
    /// the alpha as grey
    key_only: bool,
    packer: Option<Packer>,
}

impl CardPacker {
    pub(crate) fn new(width: i32, height: i32, format: Format, key_only: bool) -> CardPacker {
        CardPacker { width, height, format, key_only, packer: None }
    }

    /// Packs `src` and returns the frame packed two calls ago (the readback ring's latency), with its stride, in a
    /// buffer from `back`'s pool.
    pub(crate) fn pack(&mut self, gl: &Gl, src: GLuint, back: &Mutex<Back>) -> Result<Option<(Vec<u8>, usize)>, String> {
        if self.packer.is_none() {
            self.packer = Some(Packer::new(gl, self.width, self.height, self.format, self.key_only)?);
        }
        let packer = self.packer.as_mut().unwrap();
        let mut frame = None;
        packer.push(gl, src, |bytes, stride| {
            let mut buf = back.lock().pool.pop().unwrap_or_default();
            buf.clear();
            buf.extend_from_slice(bytes);
            frame = Some((buf, stride));
        });
        Ok(frame)
    }

    /// Deletes the GL objects, in the context that made them.
    pub(crate) fn delete(&mut self, gl: &Gl) {
        if let Some(packer) = self.packer.take() {
            packer.delete(gl);
        }
    }
}
