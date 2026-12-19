//! Ops.Gl.ImageCompose.ImageComposeSnapshot: copies the current image of the surrounding
//! ImageCompose (CGL.CopyTexture "textureThief") and outputs it.

use crate::cgl::{Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::gl::framebuffer::Framebuffer2;
use crate::texture::{Filter, PixelFormat, Wrap};

struct ImageComposeSnapshot {
    next: PortId,
    out_tex: PortId,
    shader: ShaderId,
    mesh: Option<crate::cgl::Mesh>,
    fb: Option<Framebuffer2>,
    settings: Option<(PixelFormat, Wrap, Filter)>,
}

pub fn image_compose_snapshot(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Update");
    let next = b.out_trigger("trigger");
    let out_tex = b.out_texture("Texture");
    // CopyTexture's default shaders (one render buffer)
    let vert = "\nIN vec3 vPosition;\nIN vec2 attrTexCoord;\nOUT vec2 texCoord;\nvoid main()\n{\n   texCoord=attrTexCoord;\n   gl_Position = vec4(vPosition,  1.0);\n}";
    let frag = "\nIN vec2 texCoord;\nUNI sampler2D tex0;\n\nvoid main()\n{\n    outColor= texture(tex0,texCoord);\n\n}";
    let mut s = Shader::new("corelib copytexture textureThief", vert, frag);
    for (i, name) in ["tex", "tex1", "tex2", "tex3"].into_iter().enumerate() {
        s.add_uniform(Stage::Undeclared, name, UniformValue::Tex(i as i32));
    }
    let shader = b.e.cgl.add_shader(s);
    Box::new(ImageComposeSnapshot { next, out_tex, shader, mesh: None, fb: None, settings: None })
}

impl Op for ImageComposeSnapshot {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let Some(fx) = e.cgl.current_effect.clone() else { return };
        e.cgl.effect_end();
        let src = fx.borrow().current_source();
        let want = (src.format, src.wrap, src.filter);
        if self.settings != Some(want) {
            self.fb = None; // new CGL.CopyTexture
            self.settings = Some(want);
        }
        let empty = e.cgl.empty_texture();
        e.set_texture(self.out_tex, Some(empty));

        // CopyTexture.copy(tx)
        let (w, h) = (src.width, src.height);
        match &mut self.fb {
            Some(fb) => {
                let (w, h) = (if w <= 0 { 8 } else { w }, if h <= 0 { 8 } else { h });
                if fb.width != w || fb.height != h {
                    fb.set_size(w, h);
                }
            }
            None => self.fb = Some(Framebuffer2::new(&e.cgl.gl, w, h, src.format, 0, src.filter, src.wrap, true, true)),
        }
        if self.mesh.is_none() {
            // MESHES.getSimpleRect
            let g = crate::cgl::Geometry {
                vertices: vec![1.0, 1.0, 0.0, -1.0, 1.0, 0.0, 1.0, -1.0, 0.0, -1.0, -1.0, 0.0],
                tex_coords: vec![1.0, 1.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0],
                normals: vec![0.0; 12],
                indices: vec![0, 1, 2, 2, 1, 3],
                ..Default::default()
            };
            self.mesh = Some(crate::cgl::Mesh::new(&e.cgl.gl, &g));
            e.cgl.state.vao = 0;
        }
        let fb = self.fb.as_ref().unwrap();
        fb.render_start(e);
        e.cgl.set_texture(0, src.tex);
        e.cgl.push_shader(self.shader);
        e.cgl.draw(self.mesh.as_ref().unwrap());
        e.cgl.pop_shader();
        fb.render_end(e);
        let color = fb.color.clone();
        e.set_texture(self.out_tex, Some(color));

        let target = fx.borrow().current_target();
        e.cgl.effect_begin(target.width, target.height);
        e.trigger(self.next);
    }
}
