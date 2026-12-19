//! =============================================================================================
//! Ops.Gl.ShaderEffects.VertexDisplacementMap_v5

use crate::cgl::{Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::gl::shader::basic_material::f1;
use crate::shadermod::{ModuleDef, ShaderModifier};

struct VertexDisplacementMapV5 {
    next: PortId,
    texture: PortId,
    /// (port, MOD_ uniform)
    floats: [(PortId, &'static str); 6],
    defines: [PortId; 10], // Mode, Axis, Coordinates, Channel, Flip, Range, Calc Normals, Normal Axis, Discard Zero, colorize
    modifier: ShaderModifier,
}

const VDM_HEAD_FRAG: &str = "\nIN vec3 MOD_displHeightMapColor;\nvec3 MOD_map(vec3 value, float inMin, float inMax, float outMin, float outMax) { return outMin + (outMax - outMin) * (value - inMin) / (inMax - inMin);}\n";

const VDM_BODY_FRAG: &str = "\n#ifdef MOD_HEIGHTMAP_COLORIZE\n   col.rgb*=MOD_map( MOD_displHeightMapColor, 0.0,1.0 , MOD_colorizeMin,MOD_colorizeMax);\n#endif\n#ifdef MOD_DISPLACE_REMOVE_ZERO\n   if(MOD_displHeightMapColor.r==0.0)discard;\n#endif\n";

pub fn vertex_displacement_map_v5(b: &mut Builder) -> Box<dyn Op> {
    vertex_displacement_map(b, "Ops.Gl.ShaderEffects.VertexDisplacementMap_v5", shader!("ops/Ops.Gl.ShaderEffects.VertexDisplacementMap_v5/att_vertdisplace_head.vert"), shader!("ops/Ops.Gl.ShaderEffects.VertexDisplacementMap_v5/att_vertdisplace_body.vert"))
}

/// v4: same ports and logic as v5, only the attachments differ (normalized Sobel normal, added to norm).
pub fn vertex_displacement_map_v4(b: &mut Builder) -> Box<dyn Op> {
    vertex_displacement_map(b, "Ops.Gl.ShaderEffects.VertexDisplacementMap_v4", shader!("ops/Ops.Gl.ShaderEffects.VertexDisplacementMap_v4/att_vertdisplace_head.vert"), shader!("ops/Ops.Gl.ShaderEffects.VertexDisplacementMap_v4/att_vertdisplace_body.vert"))
}

fn vertex_displacement_map(b: &mut Builder, title: &str, head_vert: &str, body_vert: &str) -> Box<dyn Op> {
    b.in_trigger("Render");
    let extrude = b.in_float("Extrude", 0.5);
    let mode = b.in_string("Mode", "Norm");
    let axis = b.in_string("Axis", "XYZ");
    let coords = b.in_string("Coordinates", "Tex Coords");
    let texture = b.in_texture("Texture");
    let channel = b.in_string("Channel", "Luminance");
    let flip = b.in_string("Flip", "None");
    let range = b.in_string("Range", "0-1");
    let offset_x = b.in_float("Offset X", 0.0);
    let offset_y = b.in_float("Offset Y", 0.0);
    let scale = b.in_float("Scale", 1.0);
    let calc_normals = b.in_bool("Calc Normals", false);
    let normal_axis = b.in_string("Normal Axis", "Z");
    let remove_zero = b.in_bool("Discard Zero Values", false);
    let colorize = b.in_bool("colorize", false);
    let colorize_min = b.in_float("Colorize Min", 0.0);
    let colorize_max = b.in_float("Colorize Max", 1.0);
    let next = b.out_trigger("trigger");

    let title = title.to_string();
    let mut m = ShaderModifier::new();
    m.add_module(ModuleDef {
        title: title.clone(),
        name: "MODULE_VERTEX_POSITION",
        src_head_vert: head_vert.into(),
        src_body_vert: body_vert.into(),
        ..Default::default()
    });
    m.add_module(ModuleDef { title, name: "MODULE_COLOR", src_head_frag: VDM_HEAD_FRAG.into(), src_body_frag: VDM_BODY_FRAG.into(), ..Default::default() });
    m.add_uniform(Stage::Vert, "MOD_texture", UniformValue::Tex(0));
    let floats = [(extrude, "MOD_extrude"), (offset_x, "MOD_offsetX"), (offset_y, "MOD_offsetY"), (scale, "MOD_scale"), (colorize_min, "MOD_colorizeMin"), (colorize_max, "MOD_colorizeMax")];
    for (i, (p, name)) in floats.iter().enumerate() {
        m.add_uniform(if i < 4 { Stage::Vert } else { Stage::Frag }, name, UniformValue::F1(b.e.num(*p) as f32));
    }
    let mut op = VertexDisplacementMapV5 { next, texture, floats, defines: [mode, axis, coords, channel, flip, range, calc_normals, normal_axis, remove_zero, colorize], modifier: m };
    op.update_defines(b.e);
    Box::new(op)
}

impl VertexDisplacementMapV5 {
    fn update_defines(&mut self, e: &Engine) {
        let [mode, axis, coords, channel, flip, range, calc_normals, normal_axis, remove_zero, colorize] = self.defines;
        let s = |p: PortId| e.get(p).as_str();
        let (mode, axis, coords, channel, flip, range, normal_axis) = (s(mode), s(axis), s(coords), s(channel), s(flip), s(range), s(normal_axis));
        let m = &mut self.modifier;
        m.toggle_define("MOD_HEIGHTMAP_COLORIZE", e.bool(colorize));
        m.toggle_define("MOD_HEIGHTMAP_INVERT", range == "1-0");
        m.toggle_define("MOD_HEIGHTMAP_NORMALIZE", range == "Normalized");
        m.toggle_define("MOD_DISPLACE_REMOVE_ZERO", e.bool(remove_zero));
        for (d, v) in [("MOD_INPUT_R", "R"), ("MOD_INPUT_G", "G"), ("MOD_INPUT_B", "B"), ("MOD_INPUT_A", "A"), ("MOD_INPUT_RGB", "RGB"), ("MOD_INPUT_LUMI", "Luminance")] {
            m.toggle_define(d, channel == v);
        }
        for (d, v) in [("MOD_FLIP_X", "X"), ("MOD_FLIP_Y", "Y"), ("MOD_FLIP_XY", "XY")] {
            m.toggle_define(d, flip == v);
        }
        for (d, v) in [("MOD_AXIS_X", "X"), ("MOD_AXIS_Y", "Y"), ("MOD_AXIS_Z", "Z"), ("MOD_AXIS_XYZ", "XYZ"), ("MOD_AXIS_XY", "XY")] {
            m.toggle_define(d, axis == v);
        }
        for (d, v) in [("MOD_MODE_BITANGENT", "BiTang"), ("MOD_MODE_TANGENT", "Tang"), ("MOD_MODE_NORMAL", "Norm"), ("MOD_MODE_VERTCOL", "VertCol"), ("MOD_MODE_MUL", "*"), ("MOD_MODE_ADD", "+"), ("MOD_MODE_DIV", "/")] {
            m.toggle_define(d, mode == v);
        }
        m.toggle_define("MOD_SMOOTHSTEP", false);
        for (d, v) in [("MOD_COORD_TC", "Tex Coords"), ("MOD_COORD_MESHXY", "Mesh XY"), ("MOD_COORD_MESHXZ", "Mesh XZ")] {
            m.toggle_define(d, coords == v);
        }
        m.toggle_define("MOD_CALC_NORMALS", e.bool(calc_normals));
        for (d, v) in [("MOD_NORMALS_X", "X"), ("MOD_NORMALS_Y", "Y"), ("MOD_NORMALS_Z", "Z")] {
            m.toggle_define(d, normal_axis == v);
        }
    }
}

impl Op for VertexDisplacementMapV5 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if let Some(&(_, name)) = self.floats.iter().find(|(f, _)| *f == p) {
            let v = f1(e, p);
            self.modifier.set_uniform(&mut e.cgl, name, v);
        } else if self.defines.contains(&p) {
            self.update_defines(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        self.modifier.bind(&mut e.cgl);
        let tex = e.texture(self.texture).unwrap_or_else(|| e.cgl.empty_texture());
        self.modifier.push_texture("MOD_texture", tex);
        e.trigger(self.next);
        self.modifier.unbind(&mut e.cgl);
    }
}
