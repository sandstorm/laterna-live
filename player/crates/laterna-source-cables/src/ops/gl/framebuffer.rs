//! CGL.Framebuffer2: a render target with colour texture(s) and depth, used by render-to-texture ops.

use crate::engine::Engine;
use laterna_base_gl::{Gl, GLuint};
use crate::texture::{Filter, PixelFormat, Texture, Wrap};
use laterna_base_gl as gl;
use std::rc::Rc;

// ---------------------------------------------------------------------------------------------
// CGL.Framebuffer2 (one colour buffer): renders into (multisampled) renderbuffers, blits them
// into the colour / depth textures at renderEnd.

pub struct Framebuffer2 {
    pub(crate) gl: Gl,
    /// _frameBuffer: the renderbuffer framebuffer that is drawn into
    pub fb: GLuint,
    pub(crate) tex_fb: GLuint,
    pub(crate) color_rb: GLuint,
    pub(crate) depth_rb: GLuint,
    pub color: Rc<Texture>,
    pub depth_tex: Option<Rc<Texture>>,
    pub width: i32,
    pub height: i32,
    pub(crate) samples: i32,
    pub(crate) format: PixelFormat,
    pub(crate) filter: Filter,
    pub(crate) wrap: Wrap,
    pub(crate) depth: bool,
    pub(crate) clear: bool,
}

impl Drop for Framebuffer2 {
    fn drop(&mut self) {
        self.delete_buffers();
    }
}

impl Framebuffer2 {
    pub fn new(g: &Gl, w: i32, h: i32, format: PixelFormat, samples: i32, filter: Filter, wrap: Wrap, depth: bool, clear: bool) -> Framebuffer2 {
        let mut max = 0;
        unsafe { (g.GetIntegerv)(gl::MAX_SAMPLES, &mut max) };
        let mut fb = Framebuffer2 {
            gl: *g,
            fb: 0,
            tex_fb: 0,
            color_rb: 0,
            depth_rb: 0,
            color: Texture::new(g, 8, 8, filter, wrap, format, None),
            depth_tex: None,
            width: 0,
            height: 0,
            samples: samples.min(max),
            format,
            filter,
            wrap,
            depth,
            clear,
        };
        if depth {
        }
        fb.set_size(w, h);
        fb
    }

    pub(crate) fn delete_buffers(&mut self) {
        let g = &self.gl;
        unsafe {
            if self.fb != 0 {
                (g.DeleteRenderbuffers)(1, &self.color_rb);
                if self.depth_rb != 0 {
                    (g.DeleteRenderbuffers)(1, &self.depth_rb);
                }
                (g.DeleteFramebuffers)(1, &self.fb);
                (g.DeleteFramebuffers)(1, &self.tex_fb);
            }
        }
        self.fb = 0;
        self.depth_rb = 0;
    }

    /// Framebuffer2.setSize: new renderbuffers and textures of the new size
    pub fn set_size(&mut self, w: i32, h: i32) {
        self.delete_buffers();
        self.width = w.max(1);
        self.height = h.max(1);
        let (w, h) = (self.width, self.height);
        let g = self.gl;
        self.color = Texture::resized(&g, w, h, self.filter, self.wrap, self.format, None);
        self.depth_tex = self.depth.then(|| Texture::resized(&g, w, h, Filter::Nearest, Wrap::ClampToEdge, PixelFormat::Depth32F, None));
        let internal = match self.format {
            PixelFormat::Rgba16F => gl::RGBA16F,
            PixelFormat::Rgba32F => gl::RGBA32F,
            _ => gl::RGBA8,
        };
        unsafe {
            (g.GenFramebuffers)(1, &mut self.fb);
            (g.GenFramebuffers)(1, &mut self.tex_fb);
            (g.BindFramebuffer)(gl::FRAMEBUFFER, self.fb);
            (g.GenRenderbuffers)(1, &mut self.color_rb);
            (g.BindRenderbuffer)(gl::RENDERBUFFER, self.color_rb);
            if self.samples > 0 {
                (g.RenderbufferStorageMultisample)(gl::RENDERBUFFER, self.samples, internal, w, h);
            } else {
                (g.RenderbufferStorage)(gl::RENDERBUFFER, internal, w, h);
            }
            (g.FramebufferRenderbuffer)(gl::FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::RENDERBUFFER, self.color_rb);

            (g.BindFramebuffer)(gl::FRAMEBUFFER, self.tex_fb);
            (g.FramebufferTexture2D)(gl::FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, self.color.tex, 0);
            if let Some(d) = &self.depth_tex {
                (g.FramebufferTexture2D)(gl::FRAMEBUFFER, gl::DEPTH_ATTACHMENT, gl::TEXTURE_2D, d.tex, 0);
            }

            (g.BindFramebuffer)(gl::FRAMEBUFFER, self.fb);
            if self.depth {
                (g.GenRenderbuffers)(1, &mut self.depth_rb);
                (g.BindRenderbuffer)(gl::RENDERBUFFER, self.depth_rb);
                if self.samples > 0 {
                    (g.RenderbufferStorageMultisample)(gl::RENDERBUFFER, self.samples, gl::DEPTH_COMPONENT32F, w, h);
                } else {
                    (g.RenderbufferStorage)(gl::RENDERBUFFER, gl::DEPTH_COMPONENT32F, w, h);
                }
                (g.FramebufferRenderbuffer)(gl::FRAMEBUFFER, gl::DEPTH_ATTACHMENT, gl::RENDERBUFFER, self.depth_rb);
            }
            (g.BindFramebuffer)(gl::FRAMEBUFFER, 0);
            (g.BindRenderbuffer)(gl::RENDERBUFFER, 0);
        }
    }

    /// Framebuffer2.renderStart
    pub fn render_start(&self, e: &mut Engine) {
        e.cgl.push_model_matrix();
        e.cgl.push_framebuffer(self.fb);
        e.cgl.push_p_matrix();
        e.cgl.push_viewport(0, 0, self.width, self.height);
        if self.clear {
            e.cgl.clear(0.0, 0.0, 0.0, 0.0, true);
        }
    }

    /// Framebuffer2.renderEnd
    pub fn render_end(&self, e: &mut Engine) {
        e.cgl.pop_p_matrix();
        let g = &self.gl;
        unsafe {
            (g.BindFramebuffer)(gl::READ_FRAMEBUFFER, self.fb);
            (g.BindFramebuffer)(gl::DRAW_FRAMEBUFFER, self.tex_fb);
            let (w, h) = (self.width, self.height);
            (g.BlitFramebuffer)(0, 0, w, h, 0, 0, w, h, gl::COLOR_BUFFER_BIT | gl::DEPTH_BUFFER_BIT, gl::NEAREST as u32);
        }
        e.cgl.pop_framebuffer();
        e.cgl.pop_model_matrix();
        e.cgl.pop_viewport();
        if self.color.filter == Filter::Mipmap && self.format == PixelFormat::Rgba8 {
            self.color.update_mipmap();
            unsafe { (g.BindTexture)(gl::TEXTURE_2D, 0) };
        }
    }
}
