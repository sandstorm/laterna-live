use crate::engine::{Builder, Op, Value};
use crate::ops::gl::image_compose::compose::draw_image_v3;

// Ops.Gl.TextureEffects.DrawImage_v3: same op id, ports and shaders as Ops.Gl.ImageCompose.DrawImage_v3; the old
// version additionally does `Mask Src.set("alpha channel")` right after creating the port (before onChange is set).
pub fn draw_image_v3_texfx(b: &mut Builder) -> Box<dyn Op> {
    let op = draw_image_v3(b);
    if let Some(p) = b.e.find_port(b.op, "Mask Src") {
        b.e.ports[p].value = Value::Str("alpha channel".into());
    }
    op
}
