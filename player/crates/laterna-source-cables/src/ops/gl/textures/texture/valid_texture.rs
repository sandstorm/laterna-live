//! Ops.Gl.ValidTexture

use crate::engine::{Builder, Engine, Op, PortId};

struct ValidTexture {
    tex: PortId,
    which: PortId,
    out: PortId,
    valid: PortId,
    stripes: bool,
}

pub fn valid_texture(b: &mut Builder) -> Box<dyn Op> {
    let tex = b.in_texture("Texture");
    let which = b.in_string("Default", "Empty");
    let out = b.out_texture("Result");
    let valid = b.out_number("Is Valid");
    Box::new(ValidTexture { tex, which, out, valid, stripes: false })
}

impl ValidTexture {
    fn update(&mut self, e: &mut Engine) {
        let t = match e.texture(self.tex) {
            Some(t) => {
                e.set_num(self.valid, 1.0);
                t
            }
            None => {
                e.set_num(self.valid, 0.0);
                if self.stripes { e.temp_texture() } else { e.cgl.empty_texture() }
            }
        };
        e.set_texture(self.out, Some(t));
    }
}

impl Op for ValidTexture {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.which {
            self.stripes = e.get(self.which).as_str() != "Empty";
        }
        self.update(e);
    }
}
