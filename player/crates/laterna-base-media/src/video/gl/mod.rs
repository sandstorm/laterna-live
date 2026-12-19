//! A picture into an RGBA8 texture on the GPU: its planes become textures (uploaded from memory into textures that
//! are kept, or bound on the decoder's memory without a copy) and a shader converts them with the stream's matrix and
//! range (`colour::YuvToRgb`). Chroma is interpolated between sample centres, as swscale does by default.
//!
//! upload.rs and bind.rs bring the planes to texture units 0..4, convert.rs (with shader.rs) draws, saved.rs keeps
//! the caller's GL state.

mod bind;
mod convert;
mod saved;
mod shader;
mod upload;

use std::collections::VecDeque;
use std::ffi::c_void;

use laterna_base_gl::external::{External, ExternalTexture};
use laterna_base_gl::{self as gl, GLenum, GLuint, Gl};

#[cfg(target_os = "macos")]
use bind::Bound;
use convert::{Packing, Program};
use saved::Saved;
use upload::PlaneTexture;

use super::hw::GpuPicture;
use super::picture::{MemoryPicture, Picture};

const ALREADY_SIGNALED: GLenum = 0x911A;
const CONDITION_SATISFIED: GLenum = 0x911C;
const SYNC_FLUSH_COMMANDS_BIT: GLuint = 0x1;

/// How the picture reached the shader
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drawn {
    /// its planes were uploaded from memory
    Uploaded,
    /// sampled where the GPU decoder put it, no copy
    ZeroCopy,
}

/// A picture the GPU may still read, until its fence has passed
struct Held {
    _picture: GpuPicture,
    fence: *mut c_void,
    textures: Vec<ExternalTexture>,
}


/// pictures the GPU may still be reading (beyond that, wait for the oldest)
const HELD: usize = 3;

/// Draws pictures into RGBA8 textures. Lives on one GL thread; its GL objects are deleted on drop, which must happen
/// there with a context of the share group current.
pub struct Drawer {
    gl: Gl,
    external: External,
    /// [TEXTURE_2D, rectangle], made when first needed
    programs: [Option<Result<Program, String>>; 2],
    vao: GLuint,
    fbo: GLuint,
    planes: [PlaneTexture; 4],
    #[cfg(target_os = "macos")]
    bound: VecDeque<Bound>,
    held: VecDeque<Held>,
    /// binding failed once: GPU pictures are copied from then on
    bind_failed: bool,
}

impl Drawer {
    /// A drawer for the context current on this thread
    pub fn new(g: &Gl) -> Drawer {
        let (mut vao, mut fbo) = (0, 0);
        unsafe {
            (g.GenVertexArrays)(1, &mut vao);
            (g.GenFramebuffers)(1, &mut fbo);
        }
        Drawer {
            gl: *g,
            external: External::current(),
            programs: [None, None],
            vao,
            fbo,
            planes: Default::default(),
            #[cfg(target_os = "macos")]
            bound: VecDeque::new(),
            held: VecDeque::new(),
            bind_failed: false,
        }
    }

    /// Pictures the GPU decoded are drawn from its memory, without a copy (IOSurface or dma-buf import available)
    pub fn zero_copy(&self) -> bool {
        if self.bind_failed {
            false
        } else if cfg!(target_os = "macos") {
            self.external.iosurface_target().is_some()
        } else {
            self.external.dmabuf()
        }
    }

    /// Draws `picture` into `target` (an RGBA8 texture of the picture's size); `flip`: its top row at the texture's
    /// last row (the GL way up). Leaves the GL state as it found it.
    pub fn draw(&mut self, picture: &Picture, target: GLuint, flip: bool) -> Result<Drawn, String> {
        self.release_done();
        let g = self.gl;
        let saved = Saved::take(&g);
        let r = match picture {
            Picture::Memory(m) => self.draw_memory(m, target, flip),
            Picture::Gpu(p) => self.draw_gpu(p, target, flip),
        };
        let rectangles_bound = self.external.iosurface_target() == Some(laterna_base_gl::external::TEXTURE_RECTANGLE);
        saved.restore(&g, rectangles_bound);
        r
    }

    /// Uploads the planes, then converts them.
    fn draw_memory(&mut self, m: &MemoryPicture, target: GLuint, flip: bool) -> Result<Drawn, String> {
        let layout = self.upload(m)?;
        self.convert(target, m.width, m.height, flip, layout, Packing::of_memory(&layout), gl::TEXTURE_2D)?;
        Ok(Drawn::Uploaded)
    }

    /// Binds the decoder's memory and converts from it, holding the picture until the GPU is done; where it cannot be
    /// bound, downloads it and draws it from memory.
    fn draw_gpu(&mut self, p: &GpuPicture, target: GLuint, flip: bool) -> Result<Drawn, String> {
        let surface = if self.bind_failed { None } else { p.surface() };
        let bound = surface.and_then(|(s, layout)| Some((layout, self.bind(s)?)));
        let Some((layout, (texture_target, textures))) = bound else {
            // not bindable here: through memory
            let Picture::Memory(m) = p.download()? else { return Err("video: download gave no picture".into()) };
            return self.draw_memory(&m, target, flip);
        };
        let packing = if layout.bytes == 2 { Packing::Shorts } else { Packing::Bytes };
        let r = self.convert(target, p.width(), p.height(), flip, layout, packing, texture_target);
        let fence = unsafe { (self.gl.FenceSync)(gl::SYNC_GPU_COMMANDS_COMPLETE, 0) };
        self.held.push_back(Held { _picture: p.clone(), fence, textures });
        r.map(|_| Drawn::ZeroCopy)
    }

    /// Lets go of pictures the GPU is done with (waits for the oldest when too many are held)
    fn release_done(&mut self) {
        let g = self.gl;
        while let Some(h) = self.held.front() {
            // too many: wait for the oldest (flushing first), up to 100 ms
            let (flags, wait) = if self.held.len() > HELD { (SYNC_FLUSH_COMMANDS_BIT, 100_000_000) } else { (0, 0) };
            let r = unsafe { (g.ClientWaitSync)(h.fence, flags, wait) };
            if r != ALREADY_SIGNALED && r != CONDITION_SATISFIED && self.held.len() <= HELD {
                break;
            }
            let h = self.held.pop_front().unwrap();
            unsafe { (g.DeleteSync)(h.fence) };
            h.textures.into_iter().for_each(|t| t.delete(&g));
        }
    }
}

impl Drop for Drawer {
    fn drop(&mut self) {
        let g = self.gl;
        unsafe {
            for h in self.held.drain(..) {
                (g.DeleteSync)(h.fence);
                h.textures.into_iter().for_each(|t| t.delete(&g));
            }
            #[cfg(target_os = "macos")]
            for b in self.bound.drain(..) {
                b.textures.into_iter().for_each(|t| t.delete(&g));
            }
            for t in &self.planes {
                if t.tex != 0 {
                    (g.DeleteTextures)(1, &t.tex);
                }
            }
            for p in self.programs.iter().flatten().flatten() {
                (g.DeleteProgram)(p.id);
            }
            (g.DeleteVertexArrays)(1, &self.vao);
            (g.DeleteFramebuffers)(1, &self.fbo);
        }
    }
}

#[cfg(test)]
mod tests;
