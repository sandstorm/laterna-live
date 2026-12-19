//! A picture into an RGBA8 texture on the GPU: its planes become textures (uploaded from memory into textures that
//! are kept, or bound on the decoder's memory without a copy) and a shader converts them with the stream's matrix and
//! range (`colour::YuvToRgb`). Chroma is interpolated between sample centres, as swscale does by default.

use std::collections::VecDeque;
use std::ffi::c_void;

use laterna_base_gl::external::{External, ExternalTexture};
use laterna_base_gl::{self as gl, GLenum, GLint, GLuint, Gl};

use super::hw::{GpuPicture, Surface};
use super::picture::{Kind, Layout, MemoryPicture, Picture};

const UNPACK_ROW_LENGTH: GLenum = 0x0CF2;
const R8: GLenum = 0x8229;
const RG8: GLenum = 0x822B;
const RED: GLenum = 0x1903;
const RG: GLenum = 0x8227;
const FRAMEBUFFER_BINDING: GLenum = 0x8CA6;
const VIEWPORT: GLenum = 0x0BA2;
const CURRENT_PROGRAM: GLenum = 0x8B8D;
const VERTEX_ARRAY_BINDING: GLenum = 0x85B5;
const ACTIVE_TEXTURE: GLenum = 0x84E0;
const TEXTURE_BINDING_2D: GLenum = 0x8069;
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

/// how the shader reads a raw sample from a texel
#[derive(Clone, Copy)]
enum Packing {
    /// R8 / RG8 / RGBA8: one byte a sample
    Bytes = 0,
    /// RG8 / RGBA8 holding 16-bit samples as low and high byte (uploaded from memory)
    SplitShorts = 1,
    /// R16 / RG16: 16-bit samples, normalized
    Shorts = 2,
}

struct Program {
    id: GLuint,
    loc: [GLint; 13],
}

/// a plane texture kept between frames (reallocated when the size or format changes)
#[derive(Default)]
struct PlaneTexture {
    tex: GLuint,
    shape: (usize, usize, GLenum),
}

#[cfg(target_os = "macos")]
struct Bound {
    id: u32,
    _surface: super::hw::Retained,
    textures: Vec<ExternalTexture>,
    shape: Vec<(i32, i32, u32, u32)>,
}

/// A picture the GPU may still read, until its fence has passed
struct Held {
    _picture: GpuPicture,
    fence: *mut c_void,
    textures: Vec<ExternalTexture>,
}

/// IOSurface textures kept per surface: the decoder cycles through a few
#[cfg(target_os = "macos")]
const BOUND_SURFACES: usize = 16;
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
            Picture::Memory(m) => self.upload(m).and_then(|l| self.convert(target, m.width, m.height, flip, l, Packing::of_memory(&l), gl::TEXTURE_2D)).map(|_| Drawn::Uploaded),
            Picture::Gpu(p) => self.draw_gpu(p, target, flip),
        };
        saved.restore(&g, self.external.iosurface_target() == Some(laterna_base_gl::external::TEXTURE_RECTANGLE));
        r
    }

    fn draw_gpu(&mut self, p: &GpuPicture, target: GLuint, flip: bool) -> Result<Drawn, String> {
        let bound = if self.bind_failed { None } else { p.surface().and_then(|(s, layout)| self.bind(s).map(|(target_kind, held)| (layout, target_kind, held))) };
        let Some((layout, texture_target, textures)) = bound else {
            // not bindable here: through memory
            let Picture::Memory(m) = p.download()? else { return Err("video: download gave no picture".into()) };
            let l = self.upload(&m)?;
            self.convert(target, m.width, m.height, flip, l, Packing::of_memory(&l), gl::TEXTURE_2D)?;
            return Ok(Drawn::Uploaded);
        };
        let packing = if layout.bytes == 2 { Packing::Shorts } else { Packing::Bytes };
        let r = self.convert(target, p.width(), p.height(), flip, layout, packing, texture_target);
        let fence = unsafe { (self.gl.FenceSync)(gl::SYNC_GPU_COMMANDS_COMPLETE, 0) };
        self.held.push_back(Held { _picture: p.clone(), fence, textures });
        r.map(|_| Drawn::ZeroCopy)
    }

    /// Binds the surface's planes to texture units 0.. ; the texture target, and textures to delete once the GPU is
    /// done (dma-buf). None: they cannot be bound.
    #[cfg(target_os = "macos")]
    fn bind(&mut self, s: Surface) -> Option<(GLenum, Vec<ExternalTexture>)> {
        let Surface::IoSurface { surface, id, planes } = s;
        let target = self.external.iosurface_target()?;
        let g = self.gl;
        let at = self.bound.iter().position(|b| b.id == id && b.shape == planes);
        let entry = match at {
            Some(i) => self.bound.remove(i).unwrap(),
            None => {
                let mut textures = vec![];
                for (i, &(w, h, format, ty)) in planes.iter().enumerate() {
                    match unsafe { self.external.bind_iosurface(&g, surface, i as u32, w, h, format, ty) } {
                        Ok(t) => textures.push(t),
                        Err(e) => {
                            self.failed(&e);
                            textures.into_iter().for_each(|t: ExternalTexture| t.delete(&g));
                            return None;
                        }
                    }
                }
                Bound { id, _surface: super::hw::Retained::new(surface), textures, shape: planes }
            }
        };
        unsafe {
            for (i, t) in entry.textures.iter().enumerate() {
                (g.ActiveTexture)(gl::TEXTURE0 + i as GLenum);
                (g.BindTexture)(t.target, t.tex);
            }
        }
        // most recently used last; the oldest goes
        self.bound.push_back(entry);
        while self.bound.len() > BOUND_SURFACES {
            let old = self.bound.pop_front().unwrap();
            old.textures.into_iter().for_each(|t| t.delete(&g));
        }
        Some((target, vec![]))
    }

    #[cfg(target_os = "linux")]
    fn bind(&mut self, s: Surface) -> Option<(GLenum, Vec<ExternalTexture>)> {
        let Surface::DmaBuf(planes) = s;
        let g = self.gl;
        let mut textures = vec![];
        for p in &planes {
            match unsafe { self.external.import_dmabuf(&g, p) } {
                Ok(t) => textures.push(t),
                Err(e) => {
                    self.failed(&e);
                    textures.into_iter().for_each(|t: ExternalTexture| t.delete(&g));
                    return None;
                }
            }
        }
        unsafe {
            for (i, t) in textures.iter().enumerate() {
                (g.ActiveTexture)(gl::TEXTURE0 + i as GLenum);
                (g.BindTexture)(t.target, t.tex);
            }
        }
        Some((gl::TEXTURE_2D, textures))
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    fn bind(&mut self, s: Surface) -> Option<(GLenum, Vec<ExternalTexture>)> {
        match s {}
    }

    fn failed(&mut self, e: &str) {
        if !self.bind_failed {
            eprintln!("video: binding the decoder's memory failed, copying instead: {e}");
        }
        self.bind_failed = true;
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

    /// Uploads the picture's planes into the kept textures, bound to units 0..
    fn upload(&mut self, m: &MemoryPicture) -> Result<Layout, String> {
        let g = self.gl;
        let l = m.layout;
        unsafe {
            (g.PixelStorei)(gl::UNPACK_ALIGNMENT, 1);
            for i in 0..l.planes() {
                let (w, h) = l.plane_size(i, m.width, m.height);
                // bytes a texel: 16-bit samples go up as pairs of bytes
                let texel = l.components(i) * l.bytes as usize;
                let (ifmt, fmt) = match texel {
                    1 => (R8, RED),
                    2 => (RG8, RG),
                    4 => (gl::RGBA8, gl::RGBA),
                    n => return Err(format!("video: {n} bytes a texel")),
                };
                let plane = m.plane(i);
                if plane.stride % texel != 0 || plane.data.len() < plane.stride * (h - 1) + w * texel {
                    return Err("video: a plane smaller than the picture".into());
                }
                let t = &mut self.planes[i];
                (g.ActiveTexture)(gl::TEXTURE0 + i as GLenum);
                if t.tex == 0 {
                    (g.GenTextures)(1, &mut t.tex);
                }
                (g.BindTexture)(gl::TEXTURE_2D, t.tex);
                (g.PixelStorei)(UNPACK_ROW_LENGTH, (plane.stride / texel) as GLint);
                if t.shape != (w, h, ifmt) {
                    (g.TexImage2D)(gl::TEXTURE_2D, 0, ifmt as GLint, w as i32, h as i32, 0, fmt, gl::UNSIGNED_BYTE, plane.data.as_ptr() as *const c_void);
                    for (p, v) in [(gl::TEXTURE_MIN_FILTER, gl::NEAREST), (gl::TEXTURE_MAG_FILTER, gl::NEAREST), (gl::TEXTURE_WRAP_S, gl::CLAMP_TO_EDGE), (gl::TEXTURE_WRAP_T, gl::CLAMP_TO_EDGE)] {
                        (g.TexParameteri)(gl::TEXTURE_2D, p, v);
                    }
                    t.shape = (w, h, ifmt);
                } else {
                    (g.TexSubImage2D)(gl::TEXTURE_2D, 0, 0, 0, w as i32, h as i32, fmt, gl::UNSIGNED_BYTE, plane.data.as_ptr() as *const c_void);
                }
            }
            (g.PixelStorei)(UNPACK_ROW_LENGTH, 0);
        }
        Ok(l)
    }

    /// Runs the conversion over `target` with the planes bound to units 0..
    fn convert(&mut self, target: GLuint, w: usize, h: usize, flip: bool, l: Layout, packing: Packing, texture_target: GLenum) -> Result<(), String> {
        let g = self.gl;
        let rect = texture_target != gl::TEXTURE_2D;
        let p = self.programs[rect as usize].get_or_insert_with(|| Program::new(&g, rect));
        let p = p.as_ref().map_err(|e| e.clone())?;
        let m = l.colour.to_rgb();
        let (cw, ch) = l.plane_size(1, w, h);
        let kind = match l.kind {
            Kind::Planar => 0,
            Kind::SemiPlanar => 1,
            Kind::Rgba | Kind::Bgra => 2,
        };
        unsafe {
            (g.BindFramebuffer)(gl::FRAMEBUFFER, self.fbo);
            (g.FramebufferTexture2D)(gl::FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, target, 0);
            (g.Viewport)(0, 0, w as i32, h as i32);
            for cap in [gl::BLEND, gl::DEPTH_TEST, gl::SCISSOR_TEST, gl::CULL_FACE] {
                (g.Disable)(cap);
            }
            (g.UseProgram)(p.id);
            for i in 0..4 {
                (g.Uniform1i)(p.loc[i], i as GLint);
            }
            (g.Uniform1i)(p.loc[4], kind);
            (g.Uniform1i)(p.loc[5], packing as GLint);
            (g.Uniform1i)(p.loc[6], l.alpha as GLint);
            (g.Uniform1i)(p.loc[7], (l.kind == Kind::Bgra) as GLint);
            (g.Uniform1i)(p.loc[8], flip as GLint);
            (g.Uniform1f)(p.loc[9], l.scale);
            (g.Uniform4f)(p.loc[10], w as f32, h as f32, cw as f32, ch as f32);
            (g.Uniform3f)(p.loc[11], m.offset[0], m.offset[1], m.offset[2]);
            let rows: Vec<f32> = m.rows.iter().flatten().copied().collect();
            (g.UniformMatrix4fv)(p.loc[12], 1, 0, [rows[0], rows[3], rows[6], 0.0, rows[1], rows[4], rows[7], 0.0, rows[2], rows[5], rows[8], 0.0, 0.0, 0.0, 0.0, 1.0].as_ptr());
            (g.BindVertexArray)(self.vao);
            (g.DrawArrays)(gl::TRIANGLES, 0, 3);
            (g.FramebufferTexture2D)(gl::FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, 0, 0);
        }
        Ok(())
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

impl Packing {
    fn of_memory(l: &Layout) -> Packing {
        if l.bytes == 2 { Packing::SplitShorts } else { Packing::Bytes }
    }
}

const VERTEX: &str = "#version 300 es
void main() {
    vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
";

/// The conversion; FETCH and SAMPLER differ between 2D and rectangle textures.
const FRAGMENT: &str = "
precision highp float;
precision highp int;
uniform highp SAMPLER p0;
uniform highp SAMPLER p1;
uniform highp SAMPLER p2;
uniform highp SAMPLER p3;
uniform int kind;     // 0: Y, U, V planes; 1: Y, interleaved UV; 2: RGBA
uniform int packing;  // 0: bytes; 1: 16 bit as two bytes; 2: 16 bit
uniform bool alpha;   // an A plane after the others
uniform bool swap_rb;
uniform bool flip;
uniform float scale;  // a raw sample to 8-bit units
uniform vec4 size;    // picture w, h; chroma plane w, h
uniform vec3 offset;
uniform mat4 matrix;
out vec4 color;

// the raw samples of a texel (0..255, or 0..65535)
vec2 raw(vec4 t) {
    if (packing == 0) return t.rg * 255.0;
    if (packing == 2) return t.rg * 65535.0;
    vec4 b = floor(t * 255.0 + 0.5);
    return vec2(b.r + b.g * 256.0, b.b + b.a * 256.0);
}

vec2 chroma_at(ivec2 q) {
    return kind == 1 ? raw(FETCH(p1, q)) : vec2(raw(FETCH(p1, q)).x, raw(FETCH(p2, q)).x);
}

// chroma at a luma pixel: bilinear between the chroma samples' centres
vec2 chroma(ivec2 p) {
    vec2 c = (vec2(p) + 0.5) * size.zw / size.xy - 0.5;
    ivec2 i = ivec2(floor(c));
    vec2 f = c - floor(c);
    ivec2 hi = ivec2(size.zw) - 1;
    ivec2 a = clamp(i, ivec2(0), hi);
    ivec2 b = clamp(i + 1, ivec2(0), hi);
    vec2 top = mix(chroma_at(a), chroma_at(ivec2(b.x, a.y)), f.x);
    vec2 bottom = mix(chroma_at(ivec2(a.x, b.y)), chroma_at(b), f.x);
    return mix(top, bottom, f.y);
}

void main() {
    ivec2 p = ivec2(gl_FragCoord.xy);
    if (flip) p.y = int(size.y) - 1 - p.y;
    if (kind == 2) {
        vec4 t = FETCH(p0, p);
        color = swap_rb ? t.bgra : t;
        return;
    }
    vec3 yuv = vec3(raw(FETCH(p0, p)).x, chroma(p)) * scale;
    vec3 rgb = (matrix * vec4(yuv - offset, 0.0)).rgb / 255.0;
    float a = 1.0;
    if (alpha) a = raw(kind == 1 ? FETCH(p2, p) : FETCH(p3, p)).x * scale / 255.0;
    color = clamp(vec4(rgb, a), 0.0, 1.0);
}
";

impl Program {
    fn new(g: &Gl, rect: bool) -> Result<Program, String> {
        let head = if rect {
            "#version 300 es\n#extension GL_ANGLE_texture_rectangle : require\n#define SAMPLER sampler2DRect\n#define FETCH(s, p) texture(s, vec2(p) + 0.5)\n"
        } else {
            "#version 300 es\n#define SAMPLER sampler2D\n#define FETCH(s, p) texelFetch(s, p, 0)\n"
        };
        let id = g.program(VERTEX, &format!("{head}{FRAGMENT}")).map_err(|e| format!("video shader: {e}"))?;
        let names = ["p0", "p1", "p2", "p3", "kind", "packing", "alpha", "swap_rb", "flip", "scale", "size", "offset", "matrix"];
        let loc = names.map(|n| {
            let c = std::ffi::CString::new(n).unwrap();
            unsafe { (g.GetUniformLocation)(id, c.as_ptr()) }
        });
        Ok(Program { id, loc })
    }
}

/// GL state `draw` changes, put back afterwards
struct Saved {
    ints: [GLint; 8],
    enabled: [bool; 4],
    textures: [GLint; 4],
}

impl Saved {
    fn take(g: &Gl) -> Saved {
        let mut ints = [0; 8];
        let mut textures = [0; 4];
        unsafe {
            (g.GetIntegerv)(FRAMEBUFFER_BINDING, &mut ints[0]);
            (g.GetIntegerv)(VIEWPORT, ints[1..5].as_mut_ptr());
            (g.GetIntegerv)(CURRENT_PROGRAM, &mut ints[5]);
            (g.GetIntegerv)(VERTEX_ARRAY_BINDING, &mut ints[6]);
            (g.GetIntegerv)(ACTIVE_TEXTURE, &mut ints[7]);
            for (i, t) in textures.iter_mut().enumerate() {
                (g.ActiveTexture)(gl::TEXTURE0 + i as GLenum);
                (g.GetIntegerv)(TEXTURE_BINDING_2D, t);
            }
            let enabled = [gl::BLEND, gl::DEPTH_TEST, gl::SCISSOR_TEST, gl::CULL_FACE].map(|c| (g.IsEnabled)(c) != 0);
            Saved { ints, enabled, textures }
        }
    }

    /// `rect`: unbind rectangle textures too
    fn restore(&self, g: &Gl, rect: bool) {
        let i = &self.ints;
        unsafe {
            for (u, &t) in self.textures.iter().enumerate() {
                (g.ActiveTexture)(gl::TEXTURE0 + u as GLenum);
                (g.BindTexture)(gl::TEXTURE_2D, t as GLuint);
                if rect {
                    (g.BindTexture)(laterna_base_gl::external::TEXTURE_RECTANGLE, 0);
                }
            }
            (g.ActiveTexture)(i[7] as GLenum);
            (g.BindFramebuffer)(gl::FRAMEBUFFER, i[0] as GLuint);
            (g.Viewport)(i[1], i[2], i[3], i[4]);
            (g.UseProgram)(i[5] as GLuint);
            (g.BindVertexArray)(i[6] as GLuint);
            for (c, &on) in [gl::BLEND, gl::DEPTH_TEST, gl::SCISSOR_TEST, gl::CULL_FACE].iter().zip(&self.enabled) {
                if on {
                    (g.Enable)(*c);
                }
            }
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::video::picture::{from_frame, sws_rgba, Scaler};
    use ffmpeg_next as ff;
    use laterna_base_gl::{OffscreenGlContext, RenderTarget};

    const W: u32 = 33;
    const H: u32 = 17;

    /// a frame of `format` with every sample a different value in its range (8-bit data scaled up)
    fn frame(format: ff::format::Pixel, full_range: bool) -> ff::frame::Video {
        let mut f = ff::frame::Video::new(format, W, H);
        f.set_color_space(ff::color::Space::BT709);
        f.set_color_range(if full_range { ff::color::Range::JPEG } else { ff::color::Range::MPEG });
        let d = unsafe { ff::ffi::av_pix_fmt_desc_get(format.into()).as_ref().unwrap() };
        let (depth, shift) = (d.comp[0].depth as u32, d.comp[0].shift as u32);
        let mut seed = 12345u32;
        for p in 0..f.planes() {
            let rows = f.plane_height(p) as usize;
            let stride = f.stride(p);
            let data = f.data_mut(p);
            for y in 0..rows {
                for x in (0..stride).step_by(if depth + shift > 8 { 2 } else { 1 }) {
                    seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
                    let v8 = 16 + (seed >> 16) % 224;
                    if depth + shift > 8 {
                        let v = ((v8 << (depth - 8)) | (seed & 3)) << shift;
                        data[y * stride + x..y * stride + x + 2].copy_from_slice(&(v as u16).to_le_bytes());
                    } else {
                        data[y * stride + x] = v8 as u8;
                    }
                }
            }
        }
        f
    }

    /// the shader's RGBA against swscale's, for formats it reads and one it does not
    #[test]
    fn shader_matches_swscale() {
        let _gl = laterna_base_gl::TEST_LOCK.lock();
        ff::init().unwrap();
        let ctx = OffscreenGlContext::new(W as i32, H as i32).unwrap();
        let g = &ctx.gl;
        let target = RenderTarget::new(g, W as i32, H as i32).unwrap();
        let mut drawer = Drawer::new(g);
        use ff::format::Pixel as P;
        for (format, full) in [(P::YUV420P, false), (P::YUV420P, true), (P::YUVJ422P, true), (P::YUV444P, false), (P::NV12, false), (P::YUV420P10LE, false), (P::P010LE, false), (P::YUVA444P10LE, false), (P::YUVA420P, false), (P::BGRA, false), (P::UYVY422, false)] {
            let f = frame(format, full);
            let want = sws_rgba(&f).unwrap();
            let picture = from_frame(f, &mut Scaler::default(), false).unwrap();
            assert_eq!(drawer.draw(&picture, target.texture, true), Ok(Drawn::Uploaded));
            let got = ctx.read_rgba_from(target.fbo);
            let worst = want.iter().zip(&got).map(|(a, b)| (*a as i32 - *b as i32).abs()).max().unwrap();
            assert!(worst <= 1, "{format:?} full range {full}: off by up to {worst} (swscale {:?}…, shader {:?}…)", &want[..8], &got[..8]);
        }
        drop(drawer);
        target.delete(g);
    }
}
