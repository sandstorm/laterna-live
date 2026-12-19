//! Ops.Gl.ImageCompose.FastBlur_v2

use crate::cgl::{Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::gl::image_compose::effect::MAX_PASSES;
use super::blur::blur_passes;

struct FastBlurV2 {
    passes: PortId,
    clamp: PortId,
    direction: PortId,
    mask: PortId,
    mask_invert: PortId,
    next: PortId,
    shader: ShaderId,
}

pub fn fast_blur_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let next = b.out_trigger("trigger");
    let passes = b.in_float("Passes", 3.0);
    let clamp = b.in_bool("Clamp", false);
    let direction = b.in_string("direction", "both");
    let mask = b.in_texture("Mask");
    let mask_invert = b.in_bool("Mask Invert", false);
    let mut s = Shader::new("fastblur", shader!("ops/Ops.Gl.ImageCompose.FastBlur_v2/att_blur.vert"), shader!("ops/Ops.Gl.ImageCompose.FastBlur_v2/att_blur.frag"));
    for (name, v) in [("tex", UniformValue::Tex(0)), ("dirX", UniformValue::F1(0.0)), ("dirY", UniformValue::F1(0.0)), ("width", UniformValue::F1(0.0)), ("height", UniformValue::F1(0.0)), ("pass", UniformValue::F1(0.0)), ("amount", UniformValue::F1(3.0)), ("texMask", UniformValue::Tex(1))] {
        s.add_uniform(Stage::Undeclared, name, v);
    }
    let shader = b.e.cgl.add_shader(s);
    Box::new(FastBlurV2 { passes, clamp, direction, mask, mask_invert, next, shader })
}

impl Op for FastBlurV2 {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let Some(fx) = e.cgl.current_effect.clone() else { return };
        let src = fx.borrow().current_source();
        let num_passes = e.limit("FastBlur passes", e.num(self.passes), MAX_PASSES);
        let mask = e.texture(self.mask);
        {
            let (linked, clamp, inv) = (e.is_linked(self.mask), e.bool(self.clamp), e.bool(self.mask_invert));
            let s = &mut e.cgl.shaders[self.shader];
            s.toggle_define("CLAMP", clamp);
            s.toggle_define("USE_MASK", linked);
            s.toggle_define("MASK_INVERT", inv);
            s.set_uniform("width", UniformValue::F1(src.width as f32));
            s.set_uniform("height", UniformValue::F1(src.height as f32));
            s.set_uniform("amount", UniformValue::F1(num_passes as f32));
        }
        if let Some(m) = &mask {
            e.cgl.set_texture(1, m.tex);
        }
        let (vertical, horizontal) = blur_passes(&e.get(self.direction).as_str());
        let mut i = 0.0;
        while i < num_passes {
            e.cgl.push_shader(self.shader);
            e.cgl.shaders[self.shader].set_uniform("pass", UniformValue::F1((i / num_passes) as f32));
            let step = (1.0 + i * i) as f32;
            for (on, dir) in [(vertical, [0.0, step]), (horizontal, [step, 0.0])] {
                if !on {
                    continue;
                }
                e.cgl.effect_bind();
                let src = fx.borrow().current_source();
                e.cgl.set_texture(0, src.tex);
                let s = &mut e.cgl.shaders[self.shader];
                s.set_uniform("dirX", UniformValue::F1(dir[0]));
                s.set_uniform("dirY", UniformValue::F1(dir[1]));
                e.cgl.effect_finish();
            }
            e.cgl.pop_shader();
            i += 1.0;
        }
        e.trigger(self.next);
    }
}
