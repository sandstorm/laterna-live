//! Ops.Gl.ShaderEffects.ColorArea_v5

use crate::cgl::{Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::shadermod::{ModuleDef, ShaderModifier};

const COLOR_AREA_VERT_HEAD: &str = "\nOUT vec4 MOD_vertPos;\n";

const COLOR_AREA_VERT_BODY: &str = "\n#ifdef MOD_SPACE_MODEL\n   MOD_vertPos=vec4(vPosition,1.0);\n#endif\n#ifdef MOD_SPACE_WORLD\n   MOD_vertPos=mMatrix*pos;\n#endif\n#ifdef MOD_SPACE_UV\n   MOD_vertPos=vec4(attrTexCoord.x,attrTexCoord.y,0.0,1.0);\n#endif\n";

const COLOR_AREA_TITLE: &str = "Ops.Gl.ShaderEffects.ColorArea_v5";

struct ColorAreaV5 {
    next: PortId,
    area: PortId,
    falloff_curve: PortId,
    invert: PortId,
    blend: PortId,
    do_scale: PortId,
    tex: PortId,
    space: PortId,
    prio: PortId,
    /// (uniform, its component ports)
    vectors: Vec<(&'static str, Vec<PortId>)>,
    modifier: ShaderModifier,
}

fn color_area_vert_module(prio: bool) -> ModuleDef {
    ModuleDef {
        title: format!("vert_{COLOR_AREA_TITLE}"),
        name: "MODULE_VERTEX_POSITION",
        priority: if prio { 2 } else { 0 },
        src_head_vert: COLOR_AREA_VERT_HEAD.into(),
        src_body_vert: COLOR_AREA_VERT_BODY.into(),
        ..Default::default()
    }
}

pub fn color_area_v5(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Render");
    let area = b.in_string("Area", "Sphere");
    let size = b.in_float("Size", 1.0);
    let roundness = b.in_float("Roundness", 0.0);
    let amount = b.in_float("Amount", 0.5);
    let falloff = b.in_float("Falloff", 0.0);
    let falloff_curve = b.in_string("Falloff Curve", "Linear");
    let invert = b.in_bool("Invert", false);
    let blend = b.in_string("Blend ", "Normal");
    let r = b.in_float("r", 0.0);
    let g = b.in_float("g", 0.0);
    let bl = b.in_float("b", 0.0);
    for p in [r, g, bl] {
        let v = b.random();
        b.e.set_num(p, v);
    }
    let (x, y, z) = (b.in_float("x", 0.0), b.in_float("y", 0.0), b.in_float("z", 0.0));
    let do_scale = b.in_bool("Change Size", false);
    let (sx, sy, sz) = (b.in_float("Size X", 1.0), b.in_float("Size Y", 1.0), b.in_float("Size Z", 1.0));
    let tex = b.in_texture("Texture");
    let space = b.in_string("Space", "World");
    let prio = b.in_bool("Priority", true);
    let next = b.out_trigger("Next");

    let mut m = ShaderModifier::new();
    m.add_module(color_area_vert_module(true));
    m.add_module(ModuleDef {
        title: COLOR_AREA_TITLE.into(),
        name: "MODULE_COLOR",
        src_head_frag: shader!("ops/Ops.Gl.ShaderEffects.ColorArea_v5/att_colorarea_head.frag").into(),
        src_body_frag: shader!("ops/Ops.Gl.ShaderEffects.ColorArea_v5/att_colorarea.frag").into(),
        ..Default::default()
    });
    let vectors: Vec<(&'static str, Vec<PortId>)> = vec![
        ("MOD_inSizeAmountFalloffSizeX", vec![size, amount, falloff, falloff]),
        ("MOD_color", vec![r, g, bl]),
        ("MOD_pos", vec![x, y, z]),
        ("MOD_scale", vec![sx, sy, sz, roundness]),
    ];
    for (name, ports) in &vectors {
        let v = vec_value(b.e, ports);
        m.add_uniform(Stage::Both, name, v);
    }
    m.add_uniform(Stage::Both, "MOD_tex", UniformValue::Tex(0));
    let mut op = ColorAreaV5 { next, area, falloff_curve, invert, blend, do_scale, tex, space, prio, vectors, modifier: m };
    op.update_defines(b.e);
    // updatePrio(): the vertex module is removed and added again (after the colour module)
    op.update_prio(b.e);
    Box::new(op)
}

fn vec_value(e: &Engine, ports: &[PortId]) -> UniformValue {
    let v: Vec<f32> = ports.iter().map(|p| e.num(*p) as f32).collect();
    match v.len() {
        3 => UniformValue::F3([v[0], v[1], v[2]]),
        _ => UniformValue::F4([v[0], v[1], v[2], v[3]]),
    }
}

impl ColorAreaV5 {
    fn update_prio(&mut self, e: &Engine) {
        self.modifier.remove_module(&format!("vert_{COLOR_AREA_TITLE}"));
        self.modifier.add_module(color_area_vert_module(e.bool(self.prio)));
    }
    fn update_defines(&mut self, e: &Engine) {
        let s = |p: PortId| e.get(p).as_str().to_string();
        let (curve, blend, area, space) = (s(self.falloff_curve), s(self.blend), s(self.area), s(self.space));
        let m = &mut self.modifier;
        m.toggle_define("MOD_FALLOFF_SMOOTH", curve == "Smoothstep");
        m.toggle_define("MOD_FALLOFF_POW2", curve == "pow2");
        m.toggle_define("MOD_FALLOFF_POW3", curve == "pow3");
        m.toggle_define("MOD_BLEND_NORMAL", blend == "Normal");
        m.toggle_define("MOD_BLEND_OPACITY", blend == "Opacity");
        m.toggle_define("MOD_BLEND_MULTIPLY", blend == "Multiply");
        m.toggle_define("MOD_BLEND_DISCARD", blend == "Discard");
        m.toggle_define("MOD_BLEND_ADD", blend == "Add");
        m.toggle_define("MOD_AREA_SIZE", e.bool(self.do_scale));
        m.toggle_define("MOD_AREA_INVERT", e.bool(self.invert));
        m.toggle_define("MOD_SPACE_WORLD", space == "World");
        m.toggle_define("MOD_SPACE_MODEL", space == "Model");
        m.toggle_define("MOD_SPACE_UV", space == "UV");
        m.toggle_define("MOD_SPACE_SCREEN", space == "Screen");
        for (d, n) in [("MOD_AREA_AXIS_X", "Axis X"), ("MOD_AREA_AXIS_Y", "Axis Y"), ("MOD_AREA_AXIS_Z", "Axis Z"), ("MOD_AREA_AXIS_X_INFINITE", "Axis X Infinite"), ("MOD_AREA_AXIS_Y_INFINITE", "Axis Y Infinite"), ("MOD_AREA_AXIS_Z_INFINITE", "Axis Z Infinite"), ("MOD_AREA_SPHERE", "Sphere"), ("MOD_AREA_BOX", "Box"), ("MOD_AREA_TRIPRISM", "Tri Prism"), ("MOD_AREA_HEXPRISM", "Hex Prism")] {
            m.toggle_define(d, area == n);
        }
        m.toggle_define("MOD_DOSCALE", e.bool(self.do_scale));
        m.toggle_define("MOD_USE_TEX", e.is_linked(self.tex));
    }
}

impl Op for ColorAreaV5 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if [self.space, self.area, self.invert, self.do_scale, self.falloff_curve, self.blend].contains(&p) {
            self.update_defines(e);
        } else if p == self.prio {
            self.update_prio(e);
        }
        for (name, ports) in &self.vectors {
            if ports.contains(&p) {
                let v = vec_value(e, ports);
                self.modifier.set_uniform(&mut e.cgl, name, v);
            }
        }
    }
    fn link_changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.tex {
            self.update_defines(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        self.modifier.bind(&mut e.cgl);
        if e.is_linked(self.tex) {
            let t = e.texture(self.tex).unwrap_or_else(|| e.cgl.empty_texture());
            self.modifier.push_texture("MOD_tex", t);
        }
        e.trigger(self.next);
        self.modifier.unbind(&mut e.cgl);
    }
}
