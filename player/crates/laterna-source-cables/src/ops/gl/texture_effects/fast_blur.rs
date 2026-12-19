//! Ops.Gl.TextureEffects.FastBlur (v1)

use crate::cgl::{Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::gl::image_compose::effect::MAX_PASSES;

struct FastBlurV1 {
    amount: PortId,
    direction: PortId,
    next: PortId,
    shader: ShaderId,
}

pub fn fast_blur_v1(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let next = b.out_trigger("trigger");
    let amount = b.in_float("amount", 5.0);
    let mut s = Shader::new("", shader!("legacy/Ops.Gl.TextureEffects.FastBlur/fastblur.vert"), shader!("legacy/Ops.Gl.TextureEffects.FastBlur/fastblur.frag"));
    for (name, v) in [("tex", UniformValue::Tex(0)), ("dirX", UniformValue::F1(0.0)), ("dirY", UniformValue::F1(0.0)), ("width", UniformValue::F1(0.0)), ("height", UniformValue::F1(0.0)), ("pass", UniformValue::F1(0.0)), ("amount", UniformValue::F1(5.0))] {
        s.add_uniform(Stage::Undeclared, name, v);
    }
    let shader = b.e.cgl.add_shader(s);
    let direction = b.in_string("direction", "both");
    Box::new(FastBlurV1 { amount, direction, next, shader })
}

impl Op for FastBlurV1 {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let Some(fx) = e.cgl.current_effect.clone() else { return };
        let src = fx.borrow().current_source();
        let t = e.limit("FastBlur amount", e.num(self.amount), MAX_PASSES);
        {
            let s = &mut e.cgl.shaders[self.shader];
            s.set_uniform("width", UniformValue::F1(src.width as f32));
            s.set_uniform("height", UniformValue::F1(src.height as f32));
            s.set_uniform("amount", UniformValue::F1(t as f32));
        }
        let dir = e.get(self.direction).as_str();
        let (vertical, horizontal) = match dir.as_str() {
            "horizontal" => (false, true),
            "vertical" => (true, false),
            "both" => (true, true),
            _ => (false, false), // p keeps its last value; only "both" before any change
        };
        let mut n = 0.0;
        while n < t {
            e.cgl.push_shader(self.shader);
            e.cgl.shaders[self.shader].set_uniform("pass", UniformValue::F1((n / t) as f32));
            let step = (1.0 + n * n) as f32;
            for (on, d) in [(vertical, [0.0, step]), (horizontal, [step, 0.0])] {
                if !on {
                    continue;
                }
                e.cgl.effect_bind();
                let src = fx.borrow().current_source();
                e.cgl.set_texture(0, src.tex);
                let s = &mut e.cgl.shaders[self.shader];
                s.set_uniform("dirX", UniformValue::F1(d[0]));
                s.set_uniform("dirY", UniformValue::F1(d[1]));
                e.cgl.effect_finish();
            }
            e.cgl.pop_shader();
            n += 1.0;
        }
        e.trigger(self.next);
    }
}
