//! `Lines`: flat lines and dots drawn over a picture (the 3D view's camera, path and grid), in the picture's own coordinates
//! (-1..1 each way, y up). Each is a pair of triangles, so a line is as wide as asked on every GL (ANGLE draws GL_LINES one pixel wide).

use std::ffi::CString;

use laterna_base_gl::{self as gl, GLuint, Gl};

const VERT: &str = "#version 300 es
in vec2 at;
in vec4 color;
out vec4 shade;
void main() {
    shade = color;
    gl_Position = vec4(at, 0.0, 1.0);
}";

const FRAG: &str = "#version 300 es
precision mediump float;
in vec4 shade;
out vec4 outColor;
void main() {
    outColor = vec4(shade.rgb * shade.a, shade.a);
}";

const TRIANGLES: u32 = 0x0004;
const STREAM_DRAW: u32 = 0x88E0;
/// x, y, r, g, b, a
const FLOATS: usize = 6;

/// A colour, 0..1, straight alpha.
pub type Rgba = [f32; 4];

/// What is drawn: lines from `a` to `b` and square dots, sizes in pixels.
#[derive(Default, Debug, Clone, PartialEq)]
pub struct Drawing {
    pub lines: Vec<([f32; 2], [f32; 2], f32, Rgba)>,
    pub dots: Vec<([f32; 2], f32, Rgba)>,
}

pub struct Lines {
    program: GLuint,
    vao: GLuint,
    buffer: GLuint,
}

impl Lines {
    pub fn new(g: &Gl) -> Result<Lines, String> {
        unsafe {
            let program = g.program(VERT, FRAG).map_err(|e| format!("lines shader: {}", e))?;
            let (mut vao, mut buffer) = (0, 0);
            (g.GenVertexArrays)(1, &mut vao);
            (g.GenBuffers)(1, &mut buffer);
            (g.BindVertexArray)(vao);
            (g.BindBuffer)(gl::ARRAY_BUFFER, buffer);
            let stride = (FLOATS * 4) as i32;
            for (name, size, offset) in [("at", 2, 0), ("color", 4, 2)] {
                let location = (g.GetAttribLocation)(program, CString::new(name).unwrap().as_ptr());
                if location >= 0 {
                    (g.EnableVertexAttribArray)(location as GLuint);
                    (g.VertexAttribPointer)(location as GLuint, size, gl::FLOAT, 0, stride, (offset * 4) as *const _);
                }
            }
            (g.BindVertexArray)(0);
            (g.BindBuffer)(gl::ARRAY_BUFFER, 0);
            Ok(Lines { program, vao, buffer })
        }
    }

    pub fn delete(&self, g: &Gl) {
        unsafe {
            (g.DeleteProgram)(self.program);
            (g.DeleteVertexArrays)(1, &self.vao);
            (g.DeleteBuffers)(1, &self.buffer);
        }
    }

    /// `drawing` over what `fbo` (`size` pixels) holds, blended.
    pub fn draw(&self, g: &Gl, fbo: GLuint, size: (i32, i32), drawing: &Drawing) {
        let vertices = triangles(drawing, size);
        if vertices.is_empty() {
            return;
        }
        unsafe {
            (g.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
            (g.Viewport)(0, 0, size.0, size.1);
            (g.Disable)(gl::DEPTH_TEST);
            (g.Disable)(gl::CULL_FACE);
            (g.Disable)(gl::SCISSOR_TEST);
            (g.Enable)(gl::BLEND);
            (g.BlendEquationSeparate)(gl::FUNC_ADD, gl::FUNC_ADD);
            (g.BlendFuncSeparate)(gl::ONE, gl::ONE_MINUS_SRC_ALPHA, gl::ONE, gl::ONE_MINUS_SRC_ALPHA);
            (g.UseProgram)(self.program);
            (g.BindVertexArray)(self.vao);
            (g.BindBuffer)(gl::ARRAY_BUFFER, self.buffer);
            (g.BufferData)(gl::ARRAY_BUFFER, (vertices.len() * 4) as isize, vertices.as_ptr().cast(), STREAM_DRAW);
            (g.DrawArrays)(TRIANGLES, 0, (vertices.len() / FLOATS) as i32);
            (g.BindBuffer)(gl::ARRAY_BUFFER, 0);
            (g.BindVertexArray)(0);
            (g.Disable)(gl::BLEND);
        }
    }
}

/// Two triangles per line and per dot, as x, y, r, g, b, a each.
fn triangles(drawing: &Drawing, (w, h): (i32, i32)) -> Vec<f32> {
    let (px, py) = (2.0 / w.max(1) as f32, 2.0 / h.max(1) as f32);
    let mut out = Vec::with_capacity((drawing.lines.len() + drawing.dots.len()) * 6 * FLOATS);
    let mut quad = |corners: [[f32; 2]; 4], color: Rgba| {
        for k in [0, 1, 2, 0, 2, 3] {
            out.extend_from_slice(&[corners[k][0], corners[k][1], color[0], color[1], color[2], color[3]]);
        }
    };
    for &(a, b, width, color) in &drawing.lines {
        // across the line, half its width each way, in pixels
        let (dx, dy) = ((b[0] - a[0]) / px, (b[1] - a[1]) / py);
        let length = (dx * dx + dy * dy).sqrt();
        if length < 1e-6 {
            continue;
        }
        let (nx, ny) = (-dy / length * width * 0.5 * px, dx / length * width * 0.5 * py);
        quad([[a[0] + nx, a[1] + ny], [b[0] + nx, b[1] + ny], [b[0] - nx, b[1] - ny], [a[0] - nx, a[1] - ny]], color);
    }
    for &(at, size, color) in &drawing.dots {
        let (rx, ry) = (size * 0.5 * px, size * 0.5 * py);
        quad([[at[0] - rx, at[1] - ry], [at[0] + rx, at[1] - ry], [at[0] + rx, at[1] + ry], [at[0] - rx, at[1] + ry]], color);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_as_wide_as_asked_and_a_dot_is_square() {
        let drawing = Drawing { lines: vec![([-0.5, 0.0], [0.5, 0.0], 4.0, [1.0; 4])], dots: vec![([0.0, 0.0], 10.0, [1.0; 4])] };
        let v = triangles(&drawing, (200, 100));
        assert_eq!(v.len(), 12 * FLOATS);
        // the line's first corner: 2 px up (of 100: 0.04 in -1..1)
        assert!((v[1] - 0.04).abs() < 1e-6, "{}", v[1]);
        // the dot: 5 px each way
        let dot = &v[6 * FLOATS..];
        assert!((dot[0] + 0.05).abs() < 1e-6 && (dot[1] + 0.1).abs() < 1e-6);
    }
}
