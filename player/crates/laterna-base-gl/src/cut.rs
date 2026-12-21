//! `Cutter`: a rectangle of a texture, turned by any angle, put upright onto a target. What a display shows of a
//! picture that is larger than the display.

use std::ffi::CString;

use crate::saved_state::Saved;
use crate::{Gl, GLint, GLuint, BLEND, CULL_FACE, DEPTH_TEST, FRAMEBUFFER, SCISSOR_TEST, TEXTURE0, TEXTURE_2D, TRIANGLES};

/// A rectangle on a texture, in texels from its top left (the texture's rows are GL's, bottom first).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Cut {
    pub centre: (f64, f64),
    /// before it is turned
    pub size: (f64, f64),
    /// degrees clockwise
    pub angle: f64,
}

/// What is shown where there is no picture.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Beyond {
    Black,
    Transparent,
}

/// From a target's pixel (GL's: from the bottom left) to a texel of the source: `origin + x * across + y * up`.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Affine {
    origin: (f64, f64),
    across: (f64, f64),
    up: (f64, f64),
}

impl Cut {
    /// How this lies on a target of `target`: upright, centred, as large as it fits. `source_height` turns the rows
    /// over.
    fn onto(&self, target: (i32, i32), source_height: i32) -> Affine {
        let (width, height) = (target.0 as f64, target.1 as f64);
        // texels per pixel
        let scale = (self.size.0 / width).max(self.size.1 / height);
        let (sin, cos) = sin_cos(self.angle);
        // clockwise on the picture is clockwise in GL's rows too: both have x to the right, seen upright
        let across = (cos * scale, -sin * scale);
        let up = (sin * scale, cos * scale);
        let centre = (self.centre.0, source_height as f64 - self.centre.1);
        let origin = (centre.0 - across.0 * width / 2.0 - up.0 * height / 2.0, centre.1 - across.1 * width / 2.0 - up.1 * height / 2.0);
        Affine { origin, across, up }
    }
}

/// Exact for quarter turns: no pixel is mixed with its neighbour there.
fn sin_cos(degrees: f64) -> (f64, f64) {
    match degrees.rem_euclid(360.0) {
        0.0 => (0.0, 1.0),
        90.0 => (1.0, 0.0),
        180.0 => (0.0, -1.0),
        270.0 => (-1.0, 0.0),
        other => other.to_radians().sin_cos(),
    }
}

const VERT: &str = "#version 300 es
void main() {
    vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}";

/// Mixes four texels itself: the sources are not filtered (NEAREST), and what is beyond the edge is mixed in, so a turned
/// edge is smooth. Where the picture gets smaller by more than half it takes several samples a pixel.
const FRAG: &str = "#version 300 es
precision highp float;
uniform highp sampler2D src;
uniform vec2 origin;
uniform vec2 across;
uniform vec2 up;
uniform vec2 target; // its size
uniform vec2 part;   // the part of the target the rectangle covers
uniform vec4 beyond;
out vec4 outColor;
vec4 texel(ivec2 at) {
    ivec2 size = textureSize(src, 0);
    if (at.x < 0 || at.y < 0 || at.x >= size.x || at.y >= size.y) return beyond;
    return texelFetch(src, at, 0);
}
vec4 mixed(vec2 at) {
    vec2 corner = at - 0.5;
    ivec2 first = ivec2(floor(corner));
    vec2 f = corner - vec2(first);
    return mix(mix(texel(first), texel(first + ivec2(1, 0)), f.x), mix(texel(first + ivec2(0, 1)), texel(first + ivec2(1, 1)), f.x), f.y);
}
void main() {
    if (any(greaterThan(abs(gl_FragCoord.xy - target * 0.5), part * 0.5))) {
        outColor = beyond;
        return;
    }
    int n = clamp(int(ceil(length(across) * 0.5 - 0.001)), 1, 4);
    vec4 sum = vec4(0.0);
    for (int y = 0; y < n; y++) {
        for (int x = 0; x < n; x++) {
            vec2 at = gl_FragCoord.xy - 0.5 + (vec2(x, y) + 0.5) / float(n);
            sum += mixed(origin + at.x * across + at.y * up);
        }
    }
    outColor = sum / float(n * n);
}";

/// The shader that cuts; one per context.
pub struct Cutter {
    program: GLuint,
    vao: GLuint,
    /// src, beyond, origin, across, up, target, part
    uniforms: [GLint; 7],
}

impl Cutter {
    pub fn new(g: &Gl) -> Result<Cutter, String> {
        let program = g.program(VERT, FRAG).map_err(|e| format!("cut shader: {}", e))?;
        let mut vao = 0;
        unsafe { (g.GenVertexArrays)(1, &mut vao) };
        let uniforms = ["src", "beyond", "origin", "across", "up", "target", "part"].map(|name| unsafe { (g.GetUniformLocation)(program, CString::new(name).unwrap_or_default().as_ptr()) });
        Ok(Cutter { program, vao, uniforms })
    }

    /// Fills framebuffer `target` of `size` with `cut` of `texture` (its size: `source`): upright, its aspect kept,
    /// `beyond` around it. The GL state engines cache is as before afterwards.
    pub fn draw(&self, g: &Gl, (texture, source): (GLuint, (i32, i32)), cut: &Cut, beyond: Beyond, (target, size): (GLuint, (i32, i32))) {
        let saved = Saved::take(g);
        let affine = cut.onto(size, source.1);
        let scale = affine.across.0.hypot(affine.across.1);
        let part = (cut.size.0 / scale, cut.size.1 / scale);
        unsafe {
            (g.BindFramebuffer)(FRAMEBUFFER, target);
            (g.Viewport)(0, 0, size.0, size.1);
            for cap in [BLEND, DEPTH_TEST, CULL_FACE, SCISSOR_TEST] {
                (g.Disable)(cap);
            }
            (g.UseProgram)(self.program);
            (g.BindVertexArray)(self.vao);
            (g.ActiveTexture)(TEXTURE0);
            (g.BindTexture)(TEXTURE_2D, texture);
            (g.Uniform1i)(self.uniforms[0], 0);
            (g.Uniform4f)(self.uniforms[1], 0.0, 0.0, 0.0, if beyond == Beyond::Black { 1.0 } else { 0.0 });
            let pairs = [affine.origin, affine.across, affine.up, (size.0 as f64, size.1 as f64), part];
            for (at, (x, y)) in self.uniforms[2..].iter().zip(pairs) {
                (g.Uniform2f)(*at, x as f32, y as f32);
            }
            (g.DrawArrays)(TRIANGLES, 0, 3);
        }
        saved.restore(g);
    }

    pub fn delete(self, g: &Gl) {
        unsafe {
            (g.DeleteProgram)(self.program);
            (g.DeleteVertexArrays)(1, &self.vao);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{OffscreenGlContext, RenderTarget, COLOR_BUFFER_BIT, TEST_LOCK};

    const RED: [u8; 4] = [255, 0, 0, 255];
    const GREEN: [u8; 4] = [0, 255, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];
    const WHITE: [u8; 4] = [255; 4];
    const BLACK: [u8; 4] = [0, 0, 0, 255];

    /// A picture of 8 x 8 (top left red, top right green, bottom left blue, bottom right white), cut into 4 x 4: the
    /// target's rows, top first.
    fn cut(centre: (f64, f64), size: (f64, f64), angle: f64) -> Vec<Vec<[u8; 4]>> {
        let _gl = TEST_LOCK.lock();
        let ctx = OffscreenGlContext::new(16, 16).unwrap();
        let g = &ctx.gl;
        let (from, to) = (RenderTarget::new(g, 8, 8).unwrap(), RenderTarget::new(g, 4, 4).unwrap());
        unsafe {
            (g.BindFramebuffer)(FRAMEBUFFER, from.fbo);
            (g.Enable)(SCISSOR_TEST);
            for (x, y, colour) in [(0, 4, RED), (4, 4, GREEN), (0, 0, BLUE), (4, 0, WHITE)] {
                (g.Scissor)(x, y, 4, 4);
                let [red, green, blue, _] = colour.map(|c| c as f32 / 255.0);
                (g.ClearColor)(red, green, blue, 1.0);
                (g.Clear)(COLOR_BUFFER_BIT);
            }
            (g.Disable)(SCISSOR_TEST);
        }
        let cutter = Cutter::new(g).unwrap();
        cutter.draw(g, (from.texture, (8, 8)), &Cut { centre, size, angle }, Beyond::Black, (to.fbo, (4, 4)));
        unsafe { (g.BindFramebuffer)(FRAMEBUFFER, to.fbo) };
        let pixels: Vec<[u8; 4]> = g.read_pixels([0, 0, 4, 4]).chunks(4).map(|pixel| pixel.try_into().unwrap()).collect();
        cutter.delete(g);
        from.delete(g);
        to.delete(g);
        pixels.chunks(4).rev().map(|row| row.to_vec()).collect()
    }

    #[test]
    fn straight_pixel_for_pixel() {
        assert_eq!(cut((4.0, 4.0), (4.0, 4.0), 0.0), [[RED, RED, GREEN, GREEN], [RED, RED, GREEN, GREEN], [BLUE, BLUE, WHITE, WHITE], [BLUE, BLUE, WHITE, WHITE]]);
        assert_eq!(cut((3.0, 2.0), (4.0, 4.0), 0.0)[0], [RED, RED, RED, GREEN]);
    }

    /// Turned clockwise by 90 degrees its top edge is at the picture's right: that is what the display has at its top.
    #[test]
    fn quarter_turns_stay_sharp() {
        assert_eq!(cut((4.0, 4.0), (4.0, 4.0), 90.0), [[GREEN, GREEN, WHITE, WHITE], [GREEN, GREEN, WHITE, WHITE], [RED, RED, BLUE, BLUE], [RED, RED, BLUE, BLUE]]);
        assert_eq!(cut((4.0, 4.0), (4.0, 4.0), 180.0)[0], [WHITE, WHITE, BLUE, BLUE]);
    }

    /// By 45 degrees each side of the display lies in one colour of the picture.
    #[test]
    fn any_angle() {
        let turned = cut((4.0, 4.0), (4.0, 4.0), 45.0);
        assert_eq!([turned[0][1], turned[2][3], turned[3][2], turned[1][0]], [GREEN, WHITE, BLUE, RED], "top, right, bottom, left");
    }

    #[test]
    fn black_over_the_edge_and_beside_another_aspect() {
        assert_eq!(cut((0.0, 4.0), (4.0, 4.0), 0.0)[0], [BLACK, BLACK, RED, RED]);
        assert_eq!(cut((4.0, 4.0), (8.0, 4.0), 0.0), [[BLACK; 4], [RED, RED, GREEN, GREEN], [BLUE, BLUE, WHITE, WHITE], [BLACK; 4]]);
    }
}
