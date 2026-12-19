use crate::cgl::{Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::gl::image_compose::effect::DEFAULT_VERT;

/// direction switch ("both" / "horizontal" / "vertical") -> (vertical pass, horizontal pass)
pub(super) fn blur_passes(dir: &str) -> (bool, bool) {
    match dir {
        "horizontal" => (false, true),
        "vertical" => (true, false),
        _ => (true, true),
    }
}

// Ops.Gl.ImageCompose.Blur
struct Blur {
    amount: PortId,
    direction: PortId,
    fast: PortId,
    mask: PortId,
    next: PortId,
    shader: ShaderId,
}

pub fn blur(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let next = b.out_trigger("trigger");
    let amount = b.in_float("amount", 10.0); // inFloat("amount") followed by amount.set(10)
    let direction = b.in_string("direction", "both");
    let fast = b.in_bool("Fast", true);
    let mut s = Shader::new("blur", DEFAULT_VERT, shader!("ops/Ops.Gl.ImageCompose.Blur/att_blur.frag"));
    for (name, v) in [("tex", UniformValue::Tex(0)), ("dirX", UniformValue::F1(0.0)), ("dirY", UniformValue::F1(0.0)), ("width", UniformValue::F1(0.0)), ("height", UniformValue::F1(0.0)), ("amount", UniformValue::F1(10.0)), ("imageMask", UniformValue::Tex(1))] {
        s.add_uniform(Stage::Undeclared, name, v);
    }
    let shader = b.e.cgl.add_shader(s);
    let mask = b.in_texture("mask");
    Box::new(Blur { amount, direction, fast, mask, next, shader })
}

impl Op for Blur {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let Some(fx) = e.cgl.current_effect.clone() else { return };
        let mask = e.texture(self.mask);
        let src = fx.borrow().current_source();
        let (fast, amount) = (e.bool(self.fast), e.num(self.amount) as f32);
        {
            let s = &mut e.cgl.shaders[self.shader];
            s.toggle_define("FASTBLUR", fast);
            s.toggle_define("HAS_MASK", mask.is_some());
            s.set_uniform("amount", UniformValue::F1(amount));
            s.set_uniform("width", UniformValue::F1(src.width as f32));
            s.set_uniform("height", UniformValue::F1(src.height as f32));
        }
        let (vertical, horizontal) = blur_passes(&e.get(self.direction).as_str());
        e.cgl.push_shader(self.shader);
        for (on, dir) in [(vertical, [0.0, 1.0]), (horizontal, [1.0, 0.0])] {
            if !on {
                continue;
            }
            e.cgl.effect_bind();
            let src = fx.borrow().current_source();
            e.cgl.set_texture(0, src.tex);
            if let Some(m) = &mask {
                e.cgl.set_texture(1, m.tex);
            }
            let s = &mut e.cgl.shaders[self.shader];
            s.set_uniform("dirX", UniformValue::F1(dir[0]));
            s.set_uniform("dirY", UniformValue::F1(dir[1]));
            e.cgl.effect_finish();
        }
        e.cgl.pop_shader();
        e.trigger(self.next);
    }
}
