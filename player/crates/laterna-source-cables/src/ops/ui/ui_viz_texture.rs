use crate::engine::{Builder, Engine, Op, PortId};

/// Ops.Ui.VizTexture: passes the input texture through (outTex.setRef); the visualisation is editor-only
struct VizTexture {
    input: PortId,
    out: PortId,
}

pub fn ui_viz_texture(b: &mut Builder) -> Box<dyn Op> {
    let input = b.in_texture("Texture In");
    b.in_bool("Show Info", false);
    b.in_string("Visualize outside 0-1", "Anim");
    b.in_string("Alpha", "A");
    b.in_string("Background", "Dark");
    b.in_bool("Convert RGBE", false);
    b.in_string("Channels", "RGB");
    b.in_string("Type", "Automatic");
    b.in_bool("Show Color", false);
    b.in_float("X", 0.5);
    b.in_float("Y", 0.5);
    b.in_float("Mip Level", 0.0);
    let out = b.out_texture("Texture Out");
    b.out_string("Info");
    Box::new(VizTexture { input, out })
}

impl Op for VizTexture {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.input {
            let t = e.texture(self.input);
            e.set_texture(self.out, t);
        }
    }
}
