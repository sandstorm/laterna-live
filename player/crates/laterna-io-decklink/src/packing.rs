//! A rendered frame packed on the GPU into the card's pixel format and read back.

use laterna_base_gl::pack::{Format, Packer};
use laterna_base_gl::{Gl, GLuint};

/// The packer of one output, made on the first frame (in the context that renders).
pub(crate) struct CardPacker {
    width: i32,
    height: i32,
    /// 8-bit YUV 4:2:2 without a keyer, BGRA for the keyers
    format: Format,
    /// the alpha as grey
    key_only: bool,
    packer: Option<Packer>,
    /// the packed frame; reused, it is some 4 MB
    bytes: Vec<u8>,
}

impl CardPacker {
    pub(crate) fn new(width: i32, height: i32, format: Format, key_only: bool) -> CardPacker {
        CardPacker { width, height, format, key_only, packer: None, bytes: vec![] }
    }

    /// `src`, packed, with its stride; None if the GPU is late with it.
    pub(crate) fn pack(&mut self, gl: &Gl, src: GLuint) -> Result<Option<(&[u8], usize)>, String> {
        if self.packer.is_none() {
            self.packer = Some(Packer::new(gl, self.width, self.height, self.format, self.key_only)?);
        }
        let (packer, buffer) = (self.packer.as_mut().unwrap(), &mut self.bytes);
        let mut packed_stride = None;
        packer.push(gl, src, |bytes, stride| {
            buffer.clear();
            buffer.extend_from_slice(bytes);
            packed_stride = Some(stride);
        });
        Ok(packed_stride.map(|stride| (&self.bytes[..], stride)))
    }

    /// Deletes the GL objects, in the context that made them.
    pub(crate) fn delete(&mut self, gl: &Gl) {
        if let Some(packer) = self.packer.take() {
            packer.delete(gl);
        }
    }
}
