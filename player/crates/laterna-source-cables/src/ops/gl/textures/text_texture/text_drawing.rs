//! Drawing a text texture (TextTexture v3..v5 "Draw Mesh"): its shader, the rect, filter and wrap from the ports.

use std::rc::Rc;
use crate::cgl::{Geometry, Mesh, Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine};
use crate::texture::{Filter, Texture, Wrap};

pub(super) fn filter_from_linear(s: &str) -> Filter {
    match s {
        "nearest" => Filter::Nearest,
        "mipmap" => Filter::Mipmap,
        _ => Filter::Linear,
    }
}

pub(super) fn wrap_from(s: &str) -> Wrap {
    match s {
        "mirrored repeat" => Wrap::MirroredRepeat,
        "clamp to edge" => Wrap::ClampToEdge,
        _ => Wrap::Repeat,
    }
}

/// CGL.MESHES.getSimpleRect
pub(crate) fn simple_rect(e: &mut Engine) -> Mesh {
    let mut g = Geometry::default();
    g.vertices = vec![1.0, 1.0, 0.0, -1.0, 1.0, 0.0, 1.0, -1.0, 0.0, -1.0, -1.0, 0.0];
    g.tex_coords = vec![1.0, 1.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0];
    g.indices = vec![0, 1, 2, 2, 1, 3];
    g.normals = vec![0.0; 12];
    let m = Mesh::new(&e.cgl.gl, &g);
    e.cgl.state.vao = 0;
    m
}

/// doRender's "Draw Mesh" part of TextTexture v3..v5: the texture on a rect, x scaled by aspect
pub(super) fn draw_text_rect(e: &mut Engine, mesh: &mut Option<Mesh>, shader: ShaderId, tex: Option<Rc<Texture>>, scale: f32, aspect: f32) {
    if mesh.is_none() {
        *mesh = Some(simple_rect(e));
    }
    e.cgl.push_blend_mode_normal(false);
    e.cgl.push_model_matrix();
    e.cgl.scale_model([scale, scale, scale]);
    e.cgl.shaders[shader].set_uniform("aspect", UniformValue::F1(aspect));
    if let Some(t) = &tex {
        e.cgl.set_texture(0, t.tex);
    }
    e.cgl.push_shader(shader);
    e.cgl.draw(mesh.as_ref().unwrap());
    e.cgl.pop_shader();
    e.cgl.pop_blend_mode();
    e.cgl.pop_model_matrix();
}

pub(super) fn text_texture_shader(b: &mut Builder, vert: &str, frag: &str) -> ShaderId {
    let mut s = Shader::new("texttexture", vert, frag);
    s.add_uniform(Stage::Frag, "tex", UniformValue::Tex(0));
    s.add_uniform(Stage::Vert, "aspect", UniformValue::F1(0.0));
    s.add_uniform(Stage::Frag, "a", UniformValue::F1(1.0));
    s.add_uniform(Stage::Frag, "color", UniformValue::F3([1.0; 3]));
    b.e.cgl.add_shader(s)
}
