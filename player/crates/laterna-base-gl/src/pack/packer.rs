//! `Packer`: a frame packed by the shader into the bytes an output card takes, then read back.

use std::ffi::CString;

use super::readback::Readback;
use super::shader::{FRAG, VERT};
use super::Format;
use crate::saved_state::Saved;
use crate::{self as gl, GLint, GLuint, Gl, RenderTarget};

/// What packs frames of one size into one format, with its targets, program and readback.
pub struct Packer {
    width: i32,
    height: i32,
    /// width of the packed target in texels (4 bytes each)
    texels: i32,
    copy: RenderTarget,
    packed: RenderTarget,
    program: GLuint,
    vao: GLuint,
    mode: i32,
    rec601: bool,
    loc: [GLint; 4],
    readback: Readback,
}

impl Packer {
    /// For frames of `width` x `height` going out as `format`; `key`: the alpha as grey.
    pub fn new(g: &Gl, width: i32, height: i32, format: Format, key: bool) -> Result<Packer, String> {
        let (mode, texels, rec601) = match format {
            Format::Bgra => (key as i32, width, false),
            Format::Yuv422 { rec601 } => (2 + key as i32, width / 2, rec601),
        };
        let program = link(g)?;
        let mut vao = 0;
        unsafe { (g.GenVertexArrays)(1, &mut vao) };
        let loc = ["src", "mode", "rec601", "height"].map(|n| unsafe { (g.GetUniformLocation)(program, CString::new(n).unwrap().as_ptr()) });
        Ok(Packer {
            width,
            height,
            texels,
            copy: RenderTarget::new(g, width, height)?,
            packed: RenderTarget::new(g, texels, height)?,
            program,
            vao,
            mode,
            rec601,
            loc,
            readback: Readback::new(g, texels, height),
        })
    }

    /// Bytes per packed row.
    pub fn row_bytes(&self) -> usize {
        self.texels as usize * 4
    }

    /// Packs framebuffer `src` (this packer's size, GL rows bottom-up) and reads it back; `sink(bytes, stride)`
    /// gets the packed frame, rows top first (not called if the GPU is late with it). The GL state the engine caches
    /// (program, vertex array, framebuffer, viewport, texture, capabilities) is as before afterwards.
    pub fn push(&mut self, g: &Gl, src: GLuint, sink: impl FnMut(&[u8], usize)) {
        let saved = Saved::take(g);
        unsafe {
            (g.BindFramebuffer)(gl::READ_FRAMEBUFFER, src);
            (g.BindFramebuffer)(gl::DRAW_FRAMEBUFFER, self.copy.fbo);
            let (w, h) = (self.width, self.height);
            (g.BlitFramebuffer)(0, 0, w, h, 0, 0, w, h, gl::COLOR_BUFFER_BIT, gl::NEAREST as u32);
            (g.BindFramebuffer)(gl::FRAMEBUFFER, self.packed.fbo);
            (g.Viewport)(0, 0, self.texels, self.height);
            for cap in [gl::BLEND, gl::DEPTH_TEST, gl::CULL_FACE, gl::SCISSOR_TEST] {
                (g.Disable)(cap);
            }
            (g.UseProgram)(self.program);
            (g.BindVertexArray)(self.vao);
            (g.ActiveTexture)(gl::TEXTURE0);
            (g.BindTexture)(gl::TEXTURE_2D, self.copy.texture);
            (g.Uniform1i)(self.loc[0], 0);
            (g.Uniform1i)(self.loc[1], self.mode);
            (g.Uniform1i)(self.loc[2], self.rec601 as i32);
            (g.Uniform1i)(self.loc[3], self.height);
            (g.DrawArrays)(gl::TRIANGLES, 0, 3);
        }
        self.readback.push(g, self.packed.fbo, sink);
        saved.restore(g);
    }

    pub fn delete(self, g: &Gl) {
        self.copy.delete(g);
        self.packed.delete(g);
        self.readback.delete(g);
        unsafe {
            (g.DeleteProgram)(self.program);
            (g.DeleteVertexArrays)(1, &self.vao);
        }
    }
}

fn link(g: &Gl) -> Result<GLuint, String> {
    g.program(VERT, FRAG).map_err(|e| format!("pack shader: {}", e))
}
