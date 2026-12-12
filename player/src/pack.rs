//! Packs a frame on the GPU into the bytes an output card takes, and reads it back asynchronously.
//!
//! An SDI card wants 8-bit YUV 4:2:2 ("2vuy": Cb Y0 Cr Y1, half the bytes of RGBA) or BGRA (its keyers), rows top
//! first; a key output wants the alpha as grey. Converting that on the CPU costs a pass over every pixel per
//! output and frame on the render thread; here a shader writes the exact bytes into an RGBA8 target (one texel =
//! four output bytes), so the CPU only copies memory. The YUV maths are the integer maths of
//! native/decklink_shim.cpp (limited range, Rec. 709; Rec. 601 for SD), bit for bit.

use std::ffi::CString;

use crate::gl::{self, GLenum, GLint, GLuint, Gl};
use crate::mixer::RenderTarget;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Format {
    Bgra,
    /// 8-bit YUV 4:2:2, "2vuy"
    Yuv422 { rec601: bool },
}

const VERT: &str = "#version 300 es
void main() {
    vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}";

const FRAG: &str = "#version 300 es
precision highp float;
precision highp int;
uniform highp sampler2D src;
uniform int mode; // 0 BGRA, 1 BGRA key, 2 YUV, 3 YUV key
uniform int rec601;
uniform int height;
out vec4 outColor;
ivec4 px(int x, int y) { return ivec4(floor(texelFetch(src, ivec2(x, y), 0) * 255.0 + 0.5)); }
void main() {
    int x = int(gl_FragCoord.x), y = height - 1 - int(gl_FragCoord.y);
    if (mode < 2) {
        ivec4 p = px(x, y);
        outColor = (mode == 0 ? vec4(p.b, p.g, p.r, p.a) : vec4(p.a, p.a, p.a, 255)) / 255.0;
        return;
    }
    ivec4 p0 = px(2 * x, y), p1 = px(2 * x + 1, y);
    if (mode == 3) {
        outColor = vec4(128, 16 + (p0.a * 219 + 127) / 255, 128, 16 + (p1.a * 219 + 127) / 255) / 255.0;
        return;
    }
    ivec3 ky = rec601 == 1 ? ivec3(16829, 33039, 6416) : ivec3(11966, 40254, 4064);
    ivec3 ku = rec601 == 1 ? ivec3(-9714, -19070, 28784) : ivec3(-6596, -22189, 28784);
    ivec3 kv = rec601 == 1 ? ivec3(28784, -24103, -4681) : ivec3(28784, -26145, -2639);
    int y0 = 16 + ((ky.x * p0.r + ky.y * p0.g + ky.z * p0.b + 32768) >> 16);
    int y1 = 16 + ((ky.x * p1.r + ky.y * p1.g + ky.z * p1.b + 32768) >> 16);
    ivec3 m = (p0.rgb + p1.rgb) / 2;
    int u = 128 + ((ku.x * m.r + ku.y * m.g + ku.z * m.b + 32768) >> 16);
    int v = 128 + ((kv.x * m.r + kv.y * m.g + kv.z * m.b + 32768) >> 16);
    outColor = vec4(u, y0, v, y1) / 255.0;
}";

const FRAMEBUFFER_BINDING: GLenum = 0x8CA6;
const CURRENT_PROGRAM: GLenum = 0x8B8D;
const VERTEX_ARRAY_BINDING: GLenum = 0x85B5;
const ACTIVE_TEXTURE: GLenum = 0x84E0;
const TEXTURE_BINDING_2D: GLenum = 0x8069;
const VIEWPORT: GLenum = 0x0BA2;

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

    /// Packs framebuffer `src` (this packer's size, GL rows bottom-up) and starts reading it back; `sink(bytes,
    /// stride)` gets the packed frame from RING-1 calls ago, rows top first. The GL state the engine caches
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
    unsafe {
        let compile = |kind, src: &str| -> Result<GLuint, String> {
            let s = (g.CreateShader)(kind);
            let c = CString::new(src).unwrap();
            (g.ShaderSource)(s, 1, &c.as_ptr(), std::ptr::null());
            (g.CompileShader)(s);
            let mut ok = 0;
            (g.GetShaderiv)(s, gl::COMPILE_STATUS, &mut ok);
            if ok == 0 {
                let mut log = vec![0u8; 2048];
                let mut len = 0;
                (g.GetShaderInfoLog)(s, 2048, &mut len, log.as_mut_ptr() as *mut _);
                return Err(format!("pack shader: {}", String::from_utf8_lossy(&log[..len.max(0) as usize])));
            }
            Ok(s)
        };
        let p = (g.CreateProgram)();
        let (v, f) = (compile(gl::VERTEX_SHADER, VERT)?, compile(gl::FRAGMENT_SHADER, FRAG)?);
        (g.AttachShader)(p, v);
        (g.AttachShader)(p, f);
        (g.LinkProgram)(p);
        (g.DeleteShader)(v);
        (g.DeleteShader)(f);
        Ok(p)
    }
}

/// The GL state the pack pass changes.
struct Saved {
    ints: [GLint; 5],
    viewport: [GLint; 4],
    caps: [u8; 4],
}

impl Saved {
    fn take(g: &Gl) -> Saved {
        let mut ints = [0; 5];
        let mut viewport = [0; 4];
        unsafe {
            for (i, p) in [FRAMEBUFFER_BINDING, CURRENT_PROGRAM, VERTEX_ARRAY_BINDING, ACTIVE_TEXTURE].into_iter().enumerate() {
                (g.GetIntegerv)(p, &mut ints[i]);
            }
            (g.ActiveTexture)(gl::TEXTURE0);
            (g.GetIntegerv)(TEXTURE_BINDING_2D, &mut ints[4]);
            (g.GetIntegerv)(VIEWPORT, viewport.as_mut_ptr());
            let caps = [gl::BLEND, gl::DEPTH_TEST, gl::CULL_FACE, gl::SCISSOR_TEST].map(|c| (g.IsEnabled)(c));
            Saved { ints, viewport, caps }
        }
    }

    fn restore(&self, g: &Gl) {
        unsafe {
            (g.BindTexture)(gl::TEXTURE_2D, self.ints[4] as GLuint);
            (g.ActiveTexture)(self.ints[3] as GLenum);
            (g.BindVertexArray)(self.ints[2] as GLuint);
            (g.UseProgram)(self.ints[1] as GLuint);
            (g.BindFramebuffer)(gl::FRAMEBUFFER, self.ints[0] as GLuint);
            let [x, y, w, h] = self.viewport;
            (g.Viewport)(x, y, w, h);
            for (cap, on) in [gl::BLEND, gl::DEPTH_TEST, gl::CULL_FACE, gl::SCISSOR_TEST].into_iter().zip(self.caps) {
                if on != 0 { (g.Enable)(cap) } else { (g.Disable)(cap) }
            }
        }
    }
}

// ---- asynchronous readback ------------------------------------------------------------------------------

const PIXEL_PACK_BUFFER: GLenum = 0x88EB;
const STREAM_READ: GLenum = 0x88E1;
const MAP_READ_BIT: GLenum = 0x0001;
pub const RING: usize = 3;

/// Reads RGBA8 frames into a ring of pixel-pack buffers and hands each one out RING-1 frames later, when the GPU
/// has long finished it (no stall). Rows in GL order (bottom-up).
pub struct Readback {
    pbos: [GLuint; RING],
    pushed: u64,
    width: i32,
    height: i32,
}

impl Readback {
    pub fn new(g: &Gl, width: i32, height: i32) -> Readback {
        let size = (width * height * 4) as isize;
        let mut pbos = [0; RING];
        unsafe {
            (g.GenBuffers)(RING as i32, pbos.as_mut_ptr());
            for &b in &pbos {
                (g.BindBuffer)(PIXEL_PACK_BUFFER, b);
                (g.BufferData)(PIXEL_PACK_BUFFER, size, std::ptr::null(), STREAM_READ);
            }
            (g.BindBuffer)(PIXEL_PACK_BUFFER, 0);
        }
        Readback { pbos, pushed: 0, width, height }
    }

    /// Starts reading framebuffer `src`; calls `sink(rgba, stride)` with the frame from RING-1 pushes ago.
    pub fn push(&mut self, g: &Gl, src: GLuint, mut sink: impl FnMut(&[u8], usize)) {
        let stride = self.width as usize * 4;
        let size = stride * self.height as usize;
        unsafe {
            (g.BindFramebuffer)(gl::FRAMEBUFFER, src);
            (g.PixelStorei)(gl::PACK_ALIGNMENT, 1);
            (g.BindBuffer)(PIXEL_PACK_BUFFER, self.pbos[(self.pushed % RING as u64) as usize]);
            (g.ReadPixels)(0, 0, self.width, self.height, gl::RGBA, gl::UNSIGNED_BYTE, std::ptr::null_mut());
            self.pushed += 1;
            if self.pushed >= RING as u64 {
                let ready = self.pbos[(self.pushed % RING as u64) as usize]; // the oldest one
                (g.BindBuffer)(PIXEL_PACK_BUFFER, ready);
                let p = (g.MapBufferRange)(PIXEL_PACK_BUFFER, 0, size as isize, MAP_READ_BIT) as *const u8;
                if !p.is_null() {
                    sink(std::slice::from_raw_parts(p, size), stride);
                    (g.UnmapBuffer)(PIXEL_PACK_BUFFER);
                }
            }
            (g.BindBuffer)(PIXEL_PACK_BUFFER, 0);
        }
    }

    pub fn delete(&self, g: &Gl) {
        unsafe { (g.DeleteBuffers)(RING as i32, self.pbos.as_ptr()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gl::Headless;

    /// native/decklink_shim.cpp's bgra_row_to_2vuy, for comparison
    fn row_2vuy(s: &[u8], key: bool, rec601: bool) -> Vec<u8> {
        let (yr, yg, yb) = if rec601 { (16829, 33039, 6416) } else { (11966, 40254, 4064) };
        let (ur, ug, ub) = if rec601 { (-9714, -19070, 28784) } else { (-6596, -22189, 28784) };
        let (vr, vg, vb) = if rec601 { (28784, -24103, -4681) } else { (28784, -26145, -2639) };
        let mut d = vec![];
        for p in s.chunks_exact(8) {
            let (p0, p1) = (&p[..4], &p[4..]);
            if key {
                d.extend([128, (16 + (p0[3] as i32 * 219 + 127) / 255) as u8, 128, (16 + (p1[3] as i32 * 219 + 127) / 255) as u8]);
                continue;
            }
            let [b0, g0, r0] = [p0[0] as i32, p0[1] as i32, p0[2] as i32];
            let [b1, g1, r1] = [p1[0] as i32, p1[1] as i32, p1[2] as i32];
            let y0 = 16 + ((yr * r0 + yg * g0 + yb * b0 + 32768) >> 16);
            let y1 = 16 + ((yr * r1 + yg * g1 + yb * b1 + 32768) >> 16);
            let (r, g, b) = ((r0 + r1) / 2, (g0 + g1) / 2, (b0 + b1) / 2);
            let u = 128 + ((ur * r + ug * g + ub * b + 32768) >> 16);
            let v = 128 + ((vr * r + vg * g + vb * b + 32768) >> 16);
            d.extend([u as u8, y0 as u8, v as u8, y1 as u8]);
        }
        d
    }

    #[test]
    fn packs_like_the_cpu_conversion() {
        let _gl = crate::gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (w, h) = (64, 8);
        let hl = Headless::new(w, h).expect("GL");
        let g = &hl.gl;
        // a frame with every kind of value: premultiplied colours, ramps, extremes; rows top first
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for (i, p) in rgba.chunks_exact_mut(4).enumerate() {
            let (x, y) = ((i % w as usize) as u32, (i / w as usize) as u32);
            let a = ((x * 37 + y * 101) % 256) as u8;
            let c = |k: u32| ((k * 255 / 255) as u32 * a as u32 / 255) as u8;
            p.copy_from_slice(&[c((x * 13 + y * 7) % 256), c((x * 29) % 256), c((y * 61 + x) % 256), a]);
        }
        rgba[0..8].copy_from_slice(&[255, 255, 255, 255, 0, 0, 0, 0]);
        let src = RenderTarget::new(g, w, h).unwrap();
        unsafe {
            (g.BindTexture)(gl::TEXTURE_2D, src.texture);
            // GL rows bottom-up
            let flipped: Vec<u8> = rgba.chunks_exact((w * 4) as usize).rev().flatten().copied().collect();
            (g.TexSubImage2D)(gl::TEXTURE_2D, 0, 0, 0, w, h, gl::RGBA, gl::UNSIGNED_BYTE, flipped.as_ptr() as *const _);
        }
        let bgra: Vec<u8> = rgba.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
        for (format, key) in [
            (Format::Yuv422 { rec601: false }, false),
            (Format::Yuv422 { rec601: false }, true),
            (Format::Yuv422 { rec601: true }, false),
            (Format::Bgra, false),
            (Format::Bgra, true),
        ] {
            let mut p = Packer::new(g, w, h, format, key).unwrap();
            let mut got = None;
            for _ in 0..RING {
                p.push(g, src.fbo, |b, stride| got = Some((b.to_vec(), stride)));
            }
            let (got, stride) = got.expect("a frame after RING pushes");
            assert_eq!(stride, p.row_bytes());
            let want: Vec<u8> = bgra
                .chunks_exact((w * 4) as usize)
                .flat_map(|row| match format {
                    Format::Yuv422 { rec601 } => row_2vuy(row, key, rec601),
                    Format::Bgra if key => row.chunks_exact(4).flat_map(|q| [q[3], q[3], q[3], 255]).collect(),
                    Format::Bgra => row.to_vec(),
                })
                .collect();
            assert_eq!(got.len(), want.len(), "{:?} key {}", format, key);
            let bad = got.iter().zip(&want).filter(|(a, b)| a != b).count();
            assert_eq!(bad, 0, "{:?} key {}: {} bytes differ; first row got {:?} want {:?}", format, key, bad, &got[..16], &want[..16]);
            p.delete(g);
        }
    }
}
