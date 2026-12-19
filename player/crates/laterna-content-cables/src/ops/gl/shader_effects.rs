//! Ops.Gl.ShaderEffects.*: shader modules that change the material of the meshes drawn below them.
//!
//! ExplodeDividedMesh (v1) adds its module straight to the current shader (shader.addModule) and keeps it there
//! until another shader comes along; _v2 uses CGL.ShaderModifier (a modified copy while children render).

use crate::cgl::{ShaderId, ShaderModule, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::Registry;
use crate::ops::gl::shader::basic_material::f1;
use crate::shadermod::{module_prefix, ModuleDef, ShaderModifier};

const BODY_VERT: &str = "\npos=MOD_deform(pos,attrVertNormal,attrVertIndex);\n";

// Ops.Gl.ShaderEffects.ExplodeDividedMesh ---------------------------------------------------------

struct ExplodeDividedMesh {
    next: PortId,
    absolute: PortId,
    /// (port, uniform name without the module prefix), in `new CGL.Uniform` order
    uniforms: [(PortId, &'static str); 11],
    absolute_changed: bool,
    /// the shader the module was added to, and the module's prefix
    shader: Option<(ShaderId, String)>,
}

pub fn explode_divided_mesh(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let next = b.out_trigger("trigger");
    let dist = b.in_float("Distance", 1.0);
    let absolute = b.in_bool("Absolute", false);
    let (x, y, z) = (b.in_float("add x", 0.0), b.in_float("add y", 0.0), b.in_float("add z", 0.0));
    let (mulx, muly, mulz) = (b.in_float("mul x", 1.0), b.in_float("mul y", 1.0), b.in_float("mul z", 1.0));
    let (posx, posy, posz) = (b.in_float("x", 0.0), b.in_float("y", 0.0), b.in_float("z", 0.0));
    let size = b.in_float("Size", 1.0);
    Box::new(ExplodeDividedMesh {
        next,
        absolute,
        uniforms: [
            (dist, "dist"), (x, "x"), (y, "y"), (z, "z"), (mulx, "mulx"), (muly, "muly"), (mulz, "mulz"),
            (posx, "posx"), (posy, "posy"), (posz, "posz"), (size, "size"),
        ],
        absolute_changed: false,
        shader: None,
    })
}

impl Op for ExplodeDividedMesh {
    fn changed(&mut self, _e: &mut Engine, p: PortId) {
        if p == self.absolute {
            self.absolute_changed = true;
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let current = e.cgl.current_shader();
        if self.shader.as_ref().map(|(s, _)| *s) != Some(current) {
            // removeModule() on the previous shader, then addModule on the current one
            if let Some((old, prefix)) = self.shader.take() {
                e.cgl.shaders[old].remove_modules(&prefix);
            }
            let prefix = module_prefix();
            let s = &mut e.cgl.shaders[current];
            s.add_module(ShaderModule {
                title: "Ops.Gl.ShaderEffects.ExplodeDividedMesh".into(),
                name: "MODULE_VERTEX_POSITION".into(),
                prefix: prefix.clone(),
                src_head_vert: shader!("ops/Ops.Gl.ShaderEffects.ExplodeDividedMesh/att_explode_divided_mesh.vert").into(),
                src_body_vert: BODY_VERT.into(),
                ..Default::default()
            });
            // new CGL.Uniform(shader, "f", prefix + name, port): declared by the module head
            for (_, name) in &self.uniforms {
                s.add_uniform(Stage::Undeclared, &format!("{prefix}{name}"), UniformValue::F1(0.0));
            }
            self.shader = Some((current, prefix));
        }
        let (sid, prefix) = self.shader.clone().unwrap();
        for (port, name) in &self.uniforms {
            let v = e.num(*port) as f32;
            e.cgl.shaders[sid].set_uniform(&format!("{prefix}{name}"), UniformValue::F1(v));
        }
        if self.absolute_changed {
            self.absolute_changed = false;
            let on = e.bool(self.absolute);
            e.cgl.shaders[sid].toggle_define("ABSOLUTE", on);
        }
        e.trigger(self.next);
    }
}

// Ops.Gl.ShaderEffects.ExplodeDividedMesh_v2 ------------------------------------------------------

struct ExplodeDividedMeshV2 {
    next: PortId,
    absolute: PortId,
    /// (port, MOD_ uniform)
    uniforms: [(PortId, &'static str); 11],
    modifier: ShaderModifier,
}

pub fn explode_divided_mesh_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Render");
    let dist = b.in_float("Distance", 1.0);
    let size = b.in_float("Size", 1.0);
    let absolute = b.in_bool("Absolute", false);
    let (x, y, z) = (b.in_float("add x", 0.0), b.in_float("add y", 0.0), b.in_float("add z", 0.0));
    let (mulx, muly, mulz) = (b.in_float("mul x", 1.0), b.in_float("mul y", 1.0), b.in_float("mul z", 1.0));
    let (posx, posy, posz) = (b.in_float("x", 0.0), b.in_float("y", 0.0), b.in_float("z", 0.0));
    let next = b.out_trigger("Next");

    let mut m = ShaderModifier::new();
    m.add_module(ModuleDef {
        title: "Ops.Gl.ShaderEffects.ExplodeDividedMesh_v2".into(),
        name: "MODULE_VERTEX_POSITION",
        src_head_vert: shader!("ops/Ops.Gl.ShaderEffects.ExplodeDividedMesh_v2/att_explode_divided_mesh.vert").into(),
        src_body_vert: BODY_VERT.into(),
        ..Default::default()
    });
    let uniforms = [
        (dist, "MOD_dist"), (x, "MOD_x"), (y, "MOD_y"), (z, "MOD_z"), (mulx, "MOD_mulx"), (muly, "MOD_muly"), (mulz, "MOD_mulz"),
        (posx, "MOD_posx"), (posy, "MOD_posy"), (posz, "MOD_posz"), (size, "MOD_size"),
    ];
    // mod.addUniform("f", name, port): declared in both stages
    for (p, name) in &uniforms {
        m.add_uniform(Stage::Both, name, UniformValue::F1(b.e.num(*p) as f32));
    }
    Box::new(ExplodeDividedMeshV2 { next, absolute, uniforms, modifier: m })
}

impl Op for ExplodeDividedMeshV2 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.absolute {
            let on = e.bool(p);
            self.modifier.toggle_define("MOD_ABSOLUTE", on);
        } else if let Some(&(_, name)) = self.uniforms.iter().find(|(u, _)| *u == p) {
            let v = UniformValue::F1(e.num(p) as f32);
            self.modifier.set_uniform(&mut e.cgl, name, v);
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        self.modifier.bind(&mut e.cgl);
        e.trigger(self.next);
        self.modifier.unbind(&mut e.cgl);
    }
}

// Ops.Gl.ShaderEffects.ColorArea_v5 ---------------------------------------------------------------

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

// Simple CGL.ShaderModifier ops: fixed modules, uniforms bound to ports, defines toggled by bool ports ---------

/// A modifier op that only binds its modifier around its children (mod.bind(); next.trigger(); mod.unbind()).
struct SimpleModifier {
    next: PortId,
    /// (unprefixed uniform name, ports): F1..F4 from the port values
    uniforms: Vec<(&'static str, Vec<PortId>)>,
    /// (define, bool port)
    defines: Vec<(&'static str, PortId)>,
    modifier: ShaderModifier,
}

fn ports_value(e: &Engine, ports: &[PortId]) -> UniformValue {
    let v: Vec<f32> = ports.iter().map(|p| e.num(*p) as f32).collect();
    match v.len() {
        1 => UniformValue::F1(v[0]),
        2 => UniformValue::F2([v[0], v[1]]),
        3 => UniformValue::F3([v[0], v[1], v[2]]),
        _ => UniformValue::F4([v[0], v[1], v[2], v[3]]),
    }
}

impl SimpleModifier {
    fn new(e: &Engine, next: PortId, mods: Vec<ModuleDef>, uniforms: Vec<(&'static str, Stage, Vec<PortId>)>, defines: Vec<(&'static str, PortId)>) -> SimpleModifier {
        let mut m = ShaderModifier::new();
        for d in mods {
            m.add_module(d);
        }
        for (name, stage, ports) in &uniforms {
            m.add_uniform(*stage, name, ports_value(e, ports));
        }
        for (d, p) in &defines {
            m.toggle_define(d, e.bool(*p));
        }
        SimpleModifier { next, uniforms: uniforms.into_iter().map(|(n, _, p)| (n, p)).collect(), defines, modifier: m }
    }
}

impl Op for SimpleModifier {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        for (d, port) in &self.defines {
            if *port == p {
                self.modifier.toggle_define(d, e.bool(p));
            }
        }
        for (name, ports) in &self.uniforms {
            if ports.contains(&p) {
                let v = ports_value(e, ports);
                self.modifier.set_uniform(&mut e.cgl, name, v);
            }
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        self.modifier.bind(&mut e.cgl);
        e.trigger(self.next);
        self.modifier.unbind(&mut e.cgl);
    }
}

/// Ops.Gl.ShaderEffects.FresnelGlow: adds a fresnel rim colour (R, G, B default to Math.random())
pub fn fresnel_glow(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Trigger In");
    let active = b.in_bool("Active", true);
    let rgb: Vec<PortId> = ["R", "G", "B"]
        .into_iter()
        .map(|n| {
            let p = b.in_float(n, 0.0);
            let v = b.random();
            b.e.set_num(p, v);
            p
        })
        .collect();
    let intensity = b.in_float("Fresnel Intensity", 1.0);
    let exponent = b.in_float("Fresnel Exponent", 2.5);
    let next = b.out_trigger("Trigger Out");
    let mods = vec![
        ModuleDef {
            title: "fresnelGlow".into(),
            name: "MODULE_VERTEX_POSITION",
            priority: 2,
            src_head_vert: shader!("ops/Ops.Gl.ShaderEffects.FresnelGlow/att_fresnel_head.vert").into(),
            src_body_vert: shader!("ops/Ops.Gl.ShaderEffects.FresnelGlow/att_fresnel_body.vert").into(),
            ..Default::default()
        },
        ModuleDef {
            title: "fresnelGlow".into(),
            name: "MODULE_COLOR",
            src_head_frag: shader!("ops/Ops.Gl.ShaderEffects.FresnelGlow/att_fresnel_head.frag").into(),
            src_body_frag: shader!("ops/Ops.Gl.ShaderEffects.FresnelGlow/att_fresnel_body.frag").into(),
            ..Default::default()
        },
    ];
    let uniforms = vec![("MOD_inFresnel", Stage::Both, vec![rgb[0], rgb[1], rgb[2], intensity]), ("MOD_inFresnelExponent", Stage::Both, vec![exponent])];
    Box::new(SimpleModifier::new(b.e, next, mods, uniforms, vec![("ENABLE_FRESNEL_MOD", active)]))
}

/// Ops.Gl.ShaderEffects.TransformTextureCoordinates
pub fn transform_texture_coordinates(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let next = b.out_trigger("Trigger");
    let (tx, ty) = (b.in_float("Translate X", 0.0), b.in_float("Translate Y", 0.0));
    let (sx, sy) = (b.in_float("Repeat X", 1.0), b.in_float("Repeat Y", 1.0));
    let (fx, fy) = (b.in_bool("Flip X", false), b.in_bool("Flip Y", false));
    let rot = b.in_float("Rotation", 0.0);
    let mods = vec![ModuleDef {
        title: "Ops.Gl.ShaderEffects.TransformTextureCoordinates".into(), // op.name: names only, never pixels
        name: "MODULE_VERTEX_POSITION",
        priority: -2,
        src_body_vert: shader!("ops/Ops.Gl.ShaderEffects.TransformTextureCoordinates/att_trans.vert").into(),
        ..Default::default()
    }];
    let uniforms = vec![("MOD_trans", Stage::Vert, vec![tx, ty]), ("MOD_scale", Stage::Vert, vec![sx, sy]), ("MOD_rot", Stage::Vert, vec![rot])];
    Box::new(SimpleModifier::new(b.e, next, mods, uniforms, vec![("MOD_FLIPX", fx), ("MOD_FLIPY", fy)]))
}

// =============================================================================================
// Ops.Gl.ShaderEffects.VertexDisplacementMap_v5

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

// Ops.Gl.ShaderEffects.PerlinAreaDeform_v4

struct PerlinAreaDeformV4 {
    next: PortId,
    /// (port, MOD_ uniform)
    floats: [(PortId, &'static str); 10],
    defines: [PortId; 5], // Calc Normals, Flip Normals, Output, Source, WorldSpace
    modifier: ShaderModifier,
}

pub fn perlin_area_deform_v4(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let next = b.out_trigger("trigger");
    let scale = b.in_float("Scale", 1.0);
    let size = b.in_float("Size", 1.0);
    let strength = b.in_float("Strength", 1.0);
    let calc_normals = b.in_bool("Calc Normals", false);
    let flip_normals = b.in_bool("Flip Normals", false);
    let falloff = b.in_float("Falloff", 0.5);
    let output = b.in_string("Output", "Add XYZ");
    let source = b.in_string("Source", "Pos");
    let x = b.in_float("x", 0.0);
    let y = b.in_float("y", 0.0);
    let z = b.in_float("z", 0.0);
    let scroll_x = b.in_float("Scroll X", 0.0);
    let scroll_y = b.in_float("Scroll Y", 0.0);
    let scroll_z = b.in_float("Scroll Z", 0.0);
    let world_space = b.in_bool("WorldSpace", false);

    let mut m = ShaderModifier::new();
    m.add_module(ModuleDef {
        title: "Ops.Gl.ShaderEffects.PerlinAreaDeform_v4".into(),
        name: "MODULE_VERTEX_POSITION",
        priority: 6,
        src_head_vert: shader!("ops/Ops.Gl.ShaderEffects.PerlinAreaDeform_v4/att_perlindeform.vert").into(),
        src_body_vert: shader!("ops/Ops.Gl.ShaderEffects.PerlinAreaDeform_v4/att_perlindeform_body.vert").into(),
        ..Default::default()
    });
    let floats = [
        (size, "MOD_size"), (strength, "MOD_strength"), (scale, "MOD_scale"),
        (scroll_x, "MOD_scrollx"), (scroll_y, "MOD_scrolly"), (scroll_z, "MOD_scrollz"),
        (x, "MOD_x"), (y, "MOD_y"), (z, "MOD_z"), (falloff, "MOD_fallOff"),
    ];
    for (p, name) in floats {
        m.add_uniform(Stage::Vert, name, UniformValue::F1(b.e.num(p) as f32));
    }
    m.add_uniform(Stage::Vert, "MOD_mScale", UniformValue::F1(1.0));
    let mut op = PerlinAreaDeformV4 { next, floats, defines: [calc_normals, flip_normals, output, source, world_space], modifier: m };
    op.update_defines(b.e);
    Box::new(op)
}

impl PerlinAreaDeformV4 {
    fn update_defines(&mut self, e: &Engine) {
        let [calc_normals, flip_normals, output, source, world_space] = self.defines;
        let (output, source) = (e.get(output).as_str(), e.get(source).as_str());
        let m = &mut self.modifier;
        m.toggle_define("POS_ATTR", source == "Orig Pos");
        m.toggle_define("POS_MMATRIX", source == "Model");
        for (d, v) in [("MOD_METH_MUL_XYZ", "Mul XYZ"), ("MOD_METH_ADD_XYZ", "Add XYZ"), ("MOD_METH_ADD_Z", "Add Z"), ("MOD_METH_MUL_Z", "Mul Z"), ("MOD_METH_ADD_Y", "Add Y"), ("MOD_METH_ADD_X", "Add X"), ("MOD_METH_MULNORM", "Mul Normal"), ("MOD_METH_MULNORM_Y", "Mul Norm Y")] {
            m.toggle_define(d, output == v);
        }
        m.toggle_define("MOD_WORLDSPACE", e.bool(world_space));
        m.toggle_define("MOD_FLIP_NORMALS", e.bool(flip_normals));
        m.toggle_define("MOD_CALC_NORMALS", e.bool(calc_normals));
    }
}

impl Op for PerlinAreaDeformV4 {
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
        e.trigger(self.next);
        self.modifier.unbind(&mut e.cgl);
    }
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.ShaderEffects.ColorArea_v5", color_area_v5);
    r.insert("Ops.Gl.ShaderEffects.ExplodeDividedMesh_v2", explode_divided_mesh_v2);
    r.insert("Ops.Gl.ShaderEffects.ExplodeDividedMesh", explode_divided_mesh);
    r.insert("Ops.Gl.ShaderEffects.FresnelGlow", fresnel_glow);
    r.insert("Ops.Gl.ShaderEffects.PerlinAreaDeform_v4", perlin_area_deform_v4);
    r.insert("Ops.Gl.ShaderEffects.TransformTextureCoordinates", transform_texture_coordinates);
    r.insert("Ops.Gl.ShaderEffects.VertexDisplacementMap_v4", vertex_displacement_map_v4);
    r.insert("Ops.Gl.ShaderEffects.VertexDisplacementMap_v5", vertex_displacement_map_v5);
}
