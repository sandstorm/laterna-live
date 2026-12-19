//! Ops.Gl.Shader.WireframeMaterial and WireframeMaterial_v2.

use crate::cgl::{Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::Registry;

// =============================================================================================
// Ops.Gl.Shader.WireframeMaterial

struct WireframeMaterial {
    trigger: PortId,
    depth: PortId,
    fill: PortId,
    width: PortId,
    opacity: PortId,
    colors: [PortId; 6], // diffuse r g b, Fill R G B
    shader: ShaderId,
}

pub fn wireframe_material(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let trigger = b.out_trigger("trigger");
    let depth = b.in_bool("enable depth testing", true);
    let fill = b.in_bool("fill", true);
    let width = b.in_float("width", 0.25);
    let opacity = b.in_float("opacity", 1.0);
    let mut s = Shader::new("Wireframe Material", shader!("ops/Ops.Gl.Shader.WireframeMaterial/att_wireframe.vert"), shader!("ops/Ops.Gl.Shader.WireframeMaterial/att_wireframe.frag"));
    s.add_uniform(Stage::Undeclared, "width", UniformValue::F1(0.25));
    s.add_uniform(Stage::Undeclared, "opacity", UniformValue::F1(1.0));
    s.set_modules(&["MODULE_VERTEX_POSITION", "MODULE_COLOR", "MODULE_BEGIN_FRAG"]);
    s.wireframe = true;
    s.define("WIREFRAME_FILL", ""); // setDefines() with fill on
    let mut colors = [0; 6];
    for (i, name) in ["diffuse r", "diffuse g", "diffuse b", "Fill R", "Fill G", "Fill B"].iter().enumerate() {
        let v = b.random();
        colors[i] = b.in_float(name, v);
    }
    for (i, u) in ["r", "g", "b", "fr", "fg", "fb"].iter().enumerate() {
        s.add_uniform(Stage::Undeclared, u, UniformValue::F1(b.e.num(colors[i]) as f32));
    }
    let shader = b.e.cgl.add_shader(s);
    Box::new(WireframeMaterial { trigger, depth, fill, width, opacity, colors, shader })
}

impl Op for WireframeMaterial {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        let s = &mut e.cgl.shaders[self.shader];
        if p == self.fill {
            s.toggle_define("WIREFRAME_FILL", e.ports[p].value.truthy());
        } else if p == self.width {
            s.set_uniform("width", UniformValue::F1(e.ports[p].value.num() as f32));
        } else if p == self.opacity {
            s.set_uniform("opacity", UniformValue::F1(e.ports[p].value.num() as f32));
        } else if let Some(i) = self.colors.iter().position(|&c| c == p) {
            s.set_uniform(["r", "g", "b", "fr", "fg", "fb"][i], UniformValue::F1(e.ports[p].value.num() as f32));
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let depth = e.bool(self.depth);
        e.cgl.push_depth_test(depth);
        e.cgl.push_shader(self.shader);
        e.trigger(self.trigger);
        e.cgl.pop_shader();
        e.cgl.pop_depth_test();
    }
}

// =============================================================================================
// Ops.Gl.Shader.WireframeMaterial_v2: vec4 wire/fill colours, AntiAlias, depth write

struct WireframeMaterialV2 {
    trigger: PortId,
    depth: PortId,
    write_depth: PortId,
    fill: PortId,
    /// (uniform, ports)
    uniforms: Vec<(&'static str, Vec<PortId>)>,
    shader: ShaderId,
}

fn ports_uniform(e: &Engine, ports: &[PortId]) -> UniformValue {
    let v: Vec<f32> = ports.iter().map(|p| e.num(*p) as f32).collect();
    if v.len() == 1 { UniformValue::F1(v[0]) } else { UniformValue::F4([v[0], v[1], v[2], v[3]]) }
}

pub fn wireframe_material_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let trigger = b.out_trigger("trigger");
    let depth = b.in_bool("enable depth testing", true);
    let write_depth = b.in_bool("Write to depth buffer", true);
    let w = b.in_float("width", 1.0);
    let aa = b.in_float("AntiAlias", 0.95);
    let wire: Vec<PortId> = ["diffuse r", "diffuse g", "diffuse b", "diffuse A"].iter().map(|n| b.in_float(n, 1.0)).collect();
    let fill = b.in_bool("fill", true);
    let fill_col: Vec<PortId> = [("Fill R", 0.5), ("Fill G", 0.5), ("Fill B", 0.5), ("Fill A", 1.0)].iter().map(|(n, d)| b.in_float(n, *d)).collect();
    let mut s = Shader::new("Wireframe Material", shader!("ops/Ops.Gl.Shader.WireframeMaterial_v2/att_wireframe.vert"), shader!("ops/Ops.Gl.Shader.WireframeMaterial_v2/att_wireframe.frag"));
    let uniforms: Vec<(&'static str, Vec<PortId>)> = vec![("width", vec![w]), ("aa", vec![aa]), ("colorFill", fill_col), ("colorWire", wire)];
    for (n, ports) in &uniforms {
        s.add_uniform(Stage::Undeclared, n, ports_uniform(b.e, ports));
    }
    s.set_modules(&["MODULE_VERTEX_POSITION", "MODULE_VERTEX_MODELVIEW", "MODULE_COLOR", "MODULE_BEGIN_FRAG"]);
    s.wireframe = true;
    s.toggle_define("WIREFRAME_FILL", b.e.bool(fill)); // setDefines()
    let shader = b.e.cgl.add_shader(s);
    // the constructor ends with doRender(): nothing is linked yet, so it only pushes and pops state
    Box::new(WireframeMaterialV2 { trigger, depth, write_depth, fill, uniforms, shader })
}

impl Op for WireframeMaterialV2 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.fill {
            let on = e.bool(p);
            e.cgl.shaders[self.shader].toggle_define("WIREFRAME_FILL", on);
        }
        for (n, ports) in &self.uniforms {
            if ports.contains(&p) {
                let v = ports_uniform(e, ports);
                e.cgl.shaders[self.shader].set_uniform(n, v);
            }
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let (depth, write) = (e.bool(self.depth), e.bool(self.write_depth));
        e.cgl.push_depth_test(depth);
        e.cgl.push_depth_write(write);
        e.cgl.push_shader(self.shader);
        e.trigger(self.trigger);
        e.cgl.pop_shader();
        e.cgl.pop_depth_write();
        e.cgl.pop_depth_test();
    }
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.Shader.WireframeMaterial_v2", wireframe_material_v2);
    r.insert("Ops.Gl.Shader.WireframeMaterial", wireframe_material);
}
