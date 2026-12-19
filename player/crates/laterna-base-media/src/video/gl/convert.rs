//! The conversion pass: the planes bound to texture units 0..4 drawn into the target through the shader, with the
//! picture's layout, packing and colour matrix as uniforms. One program per texture target (2D, rectangle).

use std::ffi::CString;

use laterna_base_gl::{self as gl, GLenum, GLint, GLuint, Gl};

use super::saved::CAPABILITIES;
use super::shader::{FRAGMENT, VERTEX};
use super::Drawer;
use crate::video::colour::YuvToRgb;
use crate::video::picture::{Kind, Layout};

/// how the shader reads a raw sample from a texel
#[derive(Clone, Copy)]
pub(super) enum Packing {
    /// R8 / RG8 / RGBA8: one byte a sample
    Bytes = 0,
    /// RG8 / RGBA8 holding 16-bit samples as low and high byte (uploaded from memory)
    SplitShorts = 1,
    /// R16 / RG16: 16-bit samples, normalized
    Shorts = 2,
}

impl Packing {
    pub(super) fn of_memory(l: &Layout) -> Packing {
        if l.bytes == 2 { Packing::SplitShorts } else { Packing::Bytes }
    }
}

/// The shader's uniforms, by name
struct Uniforms {
    planes: [GLint; 4],
    kind: GLint,
    packing: GLint,
    alpha: GLint,
    swap_rb: GLint,
    flip: GLint,
    scale: GLint,
    size: GLint,
    offset: GLint,
    matrix: GLint,
}

pub(super) struct Program {
    pub(super) id: GLuint,
    uniforms: Uniforms,
}

impl Program {
    pub(super) fn new(g: &Gl, rect: bool) -> Result<Program, String> {
        let head = if rect {
            concat!(
                "#version 300 es\n",
                "#extension GL_ANGLE_texture_rectangle : require\n",
                "#define SAMPLER sampler2DRect\n",
                "#define FETCH(s, p) texture(s, vec2(p) + 0.5)\n",
            )
        } else {
            "#version 300 es\n#define SAMPLER sampler2D\n#define FETCH(s, p) texelFetch(s, p, 0)\n"
        };
        let id = g.program(VERTEX, &format!("{head}{FRAGMENT}")).map_err(|e| format!("video shader: {e}"))?;
        let at = |name: &str| {
            let name = CString::new(name).unwrap();
            unsafe { (g.GetUniformLocation)(id, name.as_ptr()) }
        };
        let uniforms = Uniforms {
            planes: [at("p0"), at("p1"), at("p2"), at("p3")],
            kind: at("kind"),
            packing: at("packing"),
            alpha: at("alpha"),
            swap_rb: at("swap_rb"),
            flip: at("flip"),
            scale: at("scale"),
            size: at("size"),
            offset: at("offset"),
            matrix: at("matrix"),
        };
        Ok(Program { id, uniforms })
    }
}

/// The shader's `kind`: 0 planar, 1 semi-planar, 2 RGBA
fn kind_number(kind: Kind) -> GLint {
    match kind {
        Kind::Planar => 0,
        Kind::SemiPlanar => 1,
        Kind::Rgba | Kind::Bgra => 2,
    }
}

/// The 3×3 rows as a column-major mat4 (GL's order)
fn column_major(m: &YuvToRgb) -> [f32; 16] {
    let [r0, r1, r2] = m.rows;
    [r0[0], r1[0], r2[0], 0.0, r0[1], r1[1], r2[1], 0.0, r0[2], r1[2], r2[2], 0.0, 0.0, 0.0, 0.0, 1.0]
}

impl Drawer {
    /// Runs the conversion over `target` with the planes bound to units 0..
    pub(super) fn convert(
        &mut self, target: GLuint, w: usize, h: usize, flip: bool, l: Layout, packing: Packing, texture_target: GLenum,
    ) -> Result<(), String> {
        let g = self.gl;
        let rect = texture_target != gl::TEXTURE_2D;
        let program = self.programs[rect as usize].get_or_insert_with(|| Program::new(&g, rect));
        let program = program.as_ref().map_err(|e| e.clone())?;
        let u = &program.uniforms;
        let m = l.colour.to_rgb();
        let (chroma_w, chroma_h) = l.plane_size(1, w, h);
        unsafe {
            (g.BindFramebuffer)(gl::FRAMEBUFFER, self.fbo);
            (g.FramebufferTexture2D)(gl::FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, target, 0);
            (g.Viewport)(0, 0, w as i32, h as i32);
            for capability in CAPABILITIES {
                (g.Disable)(capability);
            }
            (g.UseProgram)(program.id);
            for (unit, location) in u.planes.iter().enumerate() {
                (g.Uniform1i)(*location, unit as GLint);
            }
            (g.Uniform1i)(u.kind, kind_number(l.kind));
            (g.Uniform1i)(u.packing, packing as GLint);
            (g.Uniform1i)(u.alpha, l.alpha as GLint);
            (g.Uniform1i)(u.swap_rb, (l.kind == Kind::Bgra) as GLint);
            (g.Uniform1i)(u.flip, flip as GLint);
            (g.Uniform1f)(u.scale, l.scale);
            (g.Uniform4f)(u.size, w as f32, h as f32, chroma_w as f32, chroma_h as f32);
            (g.Uniform3f)(u.offset, m.offset[0], m.offset[1], m.offset[2]);
            (g.UniformMatrix4fv)(u.matrix, 1, 0, column_major(&m).as_ptr());
            (g.BindVertexArray)(self.vao);
            (g.DrawArrays)(gl::TRIANGLES, 0, 3);
            (g.FramebufferTexture2D)(gl::FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, 0, 0);
        }
        Ok(())
    }
}
