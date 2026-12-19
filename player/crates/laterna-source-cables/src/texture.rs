//! CGL.Texture and CGL.TextureEffect (image composition), following cgl_texture.js and
//! cgl_textureeffect.js.

use laterna_base_gl::{self as gl, Gl, GLuint};
use std::ffi::c_void;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Filter {
    Nearest,
    Linear,
    Mipmap,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Wrap {
    Repeat,
    MirroredRepeat,
    ClampToEdge,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum PixelFormat {
    Rgba8,
    Rgba16F,
    Rgba32F,
    /// PFORMATSTR_DEPTH (depth textures of framebuffers): DEPTH_COMPONENT32F
    Depth32F,
}

impl PixelFormat {
    /// cables' pixel format strings (CGL.Texture.PIXELFORMATS)
    pub fn from_str(s: &str) -> PixelFormat {
        if s.contains("32bit") { PixelFormat::Rgba32F } else if s.contains("16bit") { PixelFormat::Rgba16F } else { PixelFormat::Rgba8 }
    }
}

/// A GL texture with cables' settings. Deleted when the last port/op drops it.
pub struct Texture {
    gl: Gl,
    pub tex: GLuint,
    pub width: i32,
    pub height: i32,
    pub filter: Filter,
    pub wrap: Wrap,
    pub format: PixelFormat,
    /// TEXTURE_2D, or TEXTURE_CUBE_MAP for a CGL.CubemapTexture
    pub target: gl::GLenum,
}

/// Textures alive (made and not yet dropped), all contexts: a leak shows as a number that keeps growing.
pub static LIVE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// Textures made so far, all contexts.
pub static MADE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

impl Drop for Texture {
    fn drop(&mut self) {
        LIVE.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
        unsafe { (self.gl.DeleteTextures)(1, &self.tex) };
    }
}

impl Texture {
    /// `new CGL.Texture`: a new texture.
    pub fn new(g: &Gl, width: i32, height: i32, filter: Filter, wrap: Wrap, format: PixelFormat, data: Option<&[u8]>) -> Rc<Texture> {
        Texture::resized(g, width, height, filter, wrap, format, data)
    }

    /// New GL storage for what cables does with `texture.setSize` on an existing texture.
    /// Allocates (data = None) or uploads RGBA8 data, rows bottom-first as GL expects.
    pub fn resized(g: &Gl, width: i32, height: i32, filter: Filter, wrap: Wrap, format: PixelFormat, data: Option<&[u8]>) -> Rc<Texture> {
        let mut tex = 0;
        unsafe {
            (g.GenTextures)(1, &mut tex);
            (g.BindTexture)(gl::TEXTURE_2D, tex);
            (g.PixelStorei)(gl::UNPACK_ALIGNMENT, 1);
            let (ifmt, fmt, ty) = match format {
                PixelFormat::Rgba8 => (gl::RGBA8, gl::RGBA, gl::UNSIGNED_BYTE),
                PixelFormat::Rgba16F => (gl::RGBA16F, gl::RGBA, gl::HALF_FLOAT),
                PixelFormat::Rgba32F => (gl::RGBA32F, gl::RGBA, gl::FLOAT),
                PixelFormat::Depth32F => (gl::DEPTH_COMPONENT32F, gl::DEPTH_COMPONENT, gl::FLOAT),
            };
            let ptr = match (data, format) {
                (Some(d), PixelFormat::Rgba8) => d.as_ptr() as *const c_void,
                _ => std::ptr::null(),
            };
            (g.TexImage2D)(gl::TEXTURE_2D, 0, ifmt as i32, width, height, 0, fmt, ty, ptr);
        }
        LIVE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let t = Texture { gl: *g, tex, width, height, filter, wrap, format, target: gl::TEXTURE_2D };
        t.apply_params();
        if filter == Filter::Mipmap && data.is_some() {
            t.update_mipmap();
        }
        unsafe { (g.BindTexture)(gl::TEXTURE_2D, 0) };
        Rc::new(t)
    }

    /// CGL.CubemapTexture (RGBA8): six empty faces of size x size; filter and wrap (S/T only) as cables sets them,
    /// mipmaps generated when the filter is Mipmap.
    pub fn new_cube(g: &Gl, size: i32, filter: Filter, wrap: Wrap) -> Rc<Texture> {
        let mut tex = 0;
        let size = size.max(1);
        unsafe {
            (g.GenTextures)(1, &mut tex);
            (g.BindTexture)(gl::TEXTURE_CUBE_MAP, tex);
            for i in 0..6 {
                (g.TexImage2D)(gl::TEXTURE_CUBE_MAP_POSITIVE_X + i, 0, gl::RGBA8 as i32, size, size, 0, gl::RGBA, gl::UNSIGNED_BYTE, std::ptr::null());
            }
        }
        LIVE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let t = Texture { gl: *g, tex, width: size, height: size, filter, wrap, format: PixelFormat::Rgba8, target: gl::TEXTURE_CUBE_MAP };
        t.apply_params();
        if filter == Filter::Mipmap {
            t.update_mipmap();
        }
        unsafe { (g.BindTexture)(gl::TEXTURE_CUBE_MAP, 0) };
        Rc::new(t)
    }

    /// A float texture (RGBA 16/32 bit float) from RGBA f32 data, rows bottom-first as GL expects
    /// (texture.initFromData with a Float32Array).
    pub fn from_f32(g: &Gl, width: i32, height: i32, filter: Filter, wrap: Wrap, format: PixelFormat, data: &[f32]) -> Rc<Texture> {
        let t = Texture::resized(g, width, height, filter, wrap, format, None);
        let ifmt = if format == PixelFormat::Rgba16F { gl::RGBA16F } else { gl::RGBA32F };
        unsafe {
            (g.BindTexture)(gl::TEXTURE_2D, t.tex);
            (g.PixelStorei)(gl::UNPACK_ALIGNMENT, 1);
            (g.TexImage2D)(gl::TEXTURE_2D, 0, ifmt as i32, width, height, 0, gl::RGBA, gl::FLOAT, data.as_ptr() as *const c_void);
            (g.BindTexture)(gl::TEXTURE_2D, 0);
        }
        t
    }

    /// Re-uploads RGBA8 pixels of the same size (texture.initTexture on an existing texture).
    pub fn upload(&self, rgba: &[u8]) {
        let g = &self.gl;
        unsafe {
            (g.BindTexture)(gl::TEXTURE_2D, self.tex);
            (g.PixelStorei)(gl::UNPACK_ALIGNMENT, 1);
            (g.TexSubImage2D)(gl::TEXTURE_2D, 0, 0, 0, self.width, self.height, gl::RGBA, gl::UNSIGNED_BYTE, rgba.as_ptr() as *const c_void);
        }
        if self.filter == Filter::Mipmap {
            self.update_mipmap();
        }
        unsafe { (g.BindTexture)(gl::TEXTURE_2D, 0) };
    }

    /// Re-uploads RGBA f32 pixels of the same size into a float texture (initFromData on an existing texture).
    pub fn upload_f32(&self, rgba: &[f32]) {
        let g = &self.gl;
        unsafe {
            (g.BindTexture)(gl::TEXTURE_2D, self.tex);
            (g.PixelStorei)(gl::UNPACK_ALIGNMENT, 1);
            (g.TexSubImage2D)(gl::TEXTURE_2D, 0, 0, 0, self.width, self.height, gl::RGBA, gl::FLOAT, rgba.as_ptr() as *const c_void);
            (g.BindTexture)(gl::TEXTURE_2D, 0);
        }
    }

    /// Texture._setFilter (texture must be bound)
    fn apply_params(&self) {
        let g = &self.gl;
        // float textures can't use mipmaps: cables falls back to linear
        let filter = if self.format != PixelFormat::Rgba8 && self.filter == Filter::Mipmap { Filter::Linear } else { self.filter };
        let wrap = match self.wrap {
            Wrap::ClampToEdge => gl::CLAMP_TO_EDGE,
            Wrap::Repeat => gl::REPEAT,
            Wrap::MirroredRepeat => gl::MIRRORED_REPEAT,
        };
        let (min, mag) = match filter {
            Filter::Nearest => (gl::NEAREST, gl::NEAREST),
            Filter::Linear => (gl::LINEAR, gl::LINEAR),
            Filter::Mipmap => (gl::LINEAR_MIPMAP_LINEAR, gl::LINEAR),
        };
        unsafe {
            let t = self.target;
            (g.TexParameteri)(t, gl::TEXTURE_WRAP_S, wrap as i32);
            (g.TexParameteri)(t, gl::TEXTURE_WRAP_T, wrap as i32);
            (g.TexParameteri)(t, gl::TEXTURE_MIN_FILTER, min as i32);
            (g.TexParameteri)(t, gl::TEXTURE_MAG_FILTER, mag as i32);
        }
    }

    pub fn update_mipmap(&self) {
        unsafe {
            (self.gl.BindTexture)(self.target, self.tex);
            (self.gl.GenerateMipmap)(self.target);
        }
    }

    /// texture.clone(): same settings, new storage
    pub fn clone_settings(&self) -> Rc<Texture> {
        Texture::new(&self.gl, self.width, self.height, self.filter, self.wrap, self.format, None)
    }

    pub fn same_settings(&self, o: &Texture) -> bool {
        self.width == o.width && self.height == o.height && self.filter == o.filter && self.wrap == o.wrap && self.format == o.format
    }
}

/// CGL.TextureEffect: ping-pongs between two textures, one framebuffer per texture.
pub struct TextureEffect {
    gl: Gl,
    fb: GLuint,
    fb2: GLuint,
    source: Option<Rc<Texture>>,
    target: Option<Rc<Texture>>,
    pub switched: bool,
    bg: Option<Rc<Texture>>,
    count: u32,
    pub aspect_ratio: f32,
    pub img_comp_ver: u32,
}

impl Drop for TextureEffect {
    fn drop(&mut self) {
        unsafe {
            (self.gl.DeleteFramebuffers)(1, &self.fb);
            (self.gl.DeleteFramebuffers)(1, &self.fb2);
        }
    }
}

impl TextureEffect {
    pub fn new(g: &Gl) -> TextureEffect {
        let (mut fb, mut fb2) = (0, 0);
        unsafe {
            (g.GenFramebuffers)(1, &mut fb);
            (g.GenFramebuffers)(1, &mut fb2);
        }
        TextureEffect { gl: *g, fb, fb2, source: None, target: None, switched: false, bg: None, count: 0, aspect_ratio: 1.0, img_comp_ver: 0 }
    }

    pub fn set_source_texture(&mut self, tex: Rc<Texture>) {
        let g = self.gl;
        let rebuild = match &self.target {
            Some(t) => !tex.same_settings(t),
            None => true,
        };
        if rebuild {
            let target = tex.clone_settings();
            unsafe {
                (g.BindFramebuffer)(gl::FRAMEBUFFER, self.fb);
                (g.FramebufferTexture2D)(gl::FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, target.tex, 0);
                (g.BindFramebuffer)(gl::FRAMEBUFFER, self.fb2);
                (g.FramebufferTexture2D)(gl::FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, tex.tex, 0);
                (g.BindFramebuffer)(gl::FRAMEBUFFER, 0);
            }
            self.target = Some(target);
        } else if !Rc::ptr_eq(self.source.as_ref().unwrap_or(&tex), &tex) {
            unsafe {
                (g.BindFramebuffer)(gl::FRAMEBUFFER, self.fb2);
                (g.FramebufferTexture2D)(gl::FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, tex.tex, 0);
                (g.BindFramebuffer)(gl::FRAMEBUFFER, 0);
            }
        }
        self.aspect_ratio = tex.width as f32 / tex.height as f32;
        self.source = Some(tex);
    }

    pub fn start(&mut self, bg: Option<Rc<Texture>>) {
        self.switched = false;
        if bg.is_some() {
            self.bg = bg;
        }
        self.count = 0;
    }

    /// Framebuffer to render into for the next effect pass.
    pub fn bind_target_fb(&self) -> GLuint {
        if self.switched { self.fb2 } else { self.fb }
    }

    pub fn after_pass(&mut self) {
        let t = if self.switched { self.source.as_ref() } else { self.target.as_ref() };
        if let Some(t) = t {
            if t.filter == Filter::Mipmap {
                t.update_mipmap();
                unsafe { (self.gl.BindTexture)(gl::TEXTURE_2D, 0) };
            }
        }
        self.switched = !self.switched;
        self.count += 1;
    }

    pub fn current_target(&self) -> Rc<Texture> {
        if self.switched { self.source.clone().unwrap() } else { self.target.clone().unwrap() }
    }

    pub fn current_source(&self) -> Rc<Texture> {
        if self.count == 0 {
            if let Some(bg) = &self.bg {
                return bg.clone();
            }
        }
        if self.switched { self.target.clone().unwrap() } else { self.source.clone().unwrap() }
    }
}
