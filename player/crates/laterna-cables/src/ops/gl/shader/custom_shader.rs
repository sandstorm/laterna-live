//! Ops.Gl.Shader.CustomShader_v2: a material from user GLSL. Uniform declarations in the code
//! become input ports (created when the patch's values are set, like cables' onLoadedValueSet).

use crate::cgl::{Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Dir, Engine, Kind, Op, OpId, PortId, Value};
use crate::ops::Registry;
use crate::ops::gl::image_compose::effect::DEFAULT_VERT;

const DEFAULT_FRAG: &str = "\nIN vec2 texCoord;\n{{MODULES_HEAD}}\nvoid main()\n{\n    vec4 col=vec4(0.5,0.5,0.5,1.0);\n    {{MODULE_COLOR}}\n    outColor = col;\n}";

const TEX_SLOT_OFF: i32 = 7;

const BLACKLIST: [&str; 7] = ["modelMatrix", "viewMatrix", "normalMatrix", "mvMatrix", "projMatrix", "inverseViewMatrix", "camPos"];

enum Uni {
    Float(PortId),
    Int(PortId),
    Bool(PortId),
    /// vec2/3/4: one float port per component
    Vec(Vec<PortId>),
    /// float[n] and mat4: array ports (not sent: the player has no array/matrix uniform values)
    Array(PortId),
    Tex(PortId),
}

struct CustomShader {
    op: OpId,
    frag: PortId,
    vert: PortId,
    as_material: PortId,
    trigger: PortId,
    shader: ShaderId,
    /// (uniform name, ports)
    uniforms: Vec<(String, Uni)>,
    needs_update: bool,
}

pub fn custom_shader_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let frag = b.in_string("Fragment Code", "");
    let vert = b.in_string("Vertex Code", "");
    let as_material = b.in_bool("Use As Material", true);
    let trigger = b.out_trigger("trigger");
    b.out_object("Shader");
    b.out_string("Code Fragment");
    b.out_string("Code Vertex");
    let errors = b.out_number("Has Errors");
    b.e.set(errors, Value::Bool(false));
    b.e.set(frag, Value::Str(DEFAULT_FRAG.into()));
    b.e.set(vert, Value::Str(DEFAULT_VERT.into()));
    let mut s = Shader::new("customshader", DEFAULT_VERT, DEFAULT_FRAG);
    s.set_modules(&["MODULE_VERTEX_POSITION", "MODULE_COLOR", "MODULE_BEGIN_FRAG", "MODULE_VERTEX_MODELVIEW"]);
    let shader = b.e.cgl.add_shader(s);
    Box::new(CustomShader { op: b.op, frag, vert, as_material, trigger, shader, uniforms: vec![], needs_update: true })
}

impl CustomShader {
    fn has_input(&self, name: &str) -> bool {
        self.uniforms.iter().any(|(n, _)| n == name)
    }

    /// parseUniforms: "UNI <type> <names>" / "uniform <type> <names>" statements
    fn parse_uniforms(&mut self, e: &mut Engine, src: &str) {
        for line in src.split('\n') {
            for stmt in line.split(';') {
                let raw: Vec<String> = stmt.split(' ').map(|w| w.trim().to_string()).collect();
                if raw.first().map(|w| w != "UNI" && w != "uniform").unwrap_or(true) {
                    continue;
                }
                let mut varnames = raw.get(2).cloned().unwrap_or_default();
                if raw.len() > 4 {
                    for w in &raw[3..] {
                        varnames += w;
                    }
                }
                let words: Vec<&String> = raw.iter().filter(|w| !w.is_empty()).collect();
                let ty = words.get(1).map(|s| s.as_str()).unwrap_or("");
                let names: Vec<String> = if varnames.is_empty() { vec![] } else { varnames.split(',').map(String::from).collect() };
                for n in names {
                    if BLACKLIST.contains(&n.as_str()) {
                        continue;
                    }
                    let trimmed = n.trim();
                    let (uni, array_len) = match trimmed.rfind('[') {
                        Some(i) if trimmed.ends_with(']') && trimmed[i + 1..trimmed.len() - 1].chars().all(|c| c.is_ascii_digit()) && i + 1 < trimmed.len() - 1 => {
                            (trimmed[..i].to_string(), trimmed[i + 1..trimmed.len() - 1].parse::<usize>().ok())
                        }
                        _ => (trimmed.to_string(), None),
                    };
                    let add = |e: &mut Engine, name: &str, kind: Kind, v: Value| e.add_port(self.op, name, Dir::In, kind, v);
                    match ty {
                        "float" if !self.has_input(&uni) => {
                            if array_len.is_some() {
                                let p = add(e, &uni, Kind::Array, Value::None);
                                self.uniforms.push((uni, Uni::Array(p)));
                            } else {
                                let p = add(e, &uni, Kind::Value, Value::Num(0.0));
                                e.cgl.shaders[self.shader].add_uniform(Stage::Undeclared, &uni, UniformValue::F1(0.0));
                                self.uniforms.push((uni, Uni::Float(p)));
                            }
                        }
                        "int" if !self.has_input(&uni) => {
                            let p = add(e, &uni, Kind::Value, Value::Num(0.0));
                            e.cgl.shaders[self.shader].add_uniform(Stage::Undeclared, &uni, UniformValue::I1(0));
                            self.uniforms.push((uni, Uni::Int(p)));
                        }
                        "bool" if !self.has_input(&uni) => {
                            let p = add(e, &uni, Kind::Value, Value::Bool(false));
                            e.cgl.shaders[self.shader].add_uniform(Stage::Undeclared, &uni, UniformValue::Bool(false));
                            self.uniforms.push((uni, Uni::Bool(p)));
                        }
                        "mat4" if !self.has_input(&uni) => {
                            let p = add(e, &uni, Kind::Array, Value::None);
                            self.uniforms.push((uni, Uni::Array(p)));
                        }
                        "sampler2D" | "samplerCube" if !self.has_input(&uni) => {
                            let p = add(e, &uni, Kind::Object, Value::None);
                            let slot = TEX_SLOT_OFF + self.uniforms.iter().filter(|(_, u)| matches!(u, Uni::Tex(_))).count() as i32;
                            e.cgl.shaders[self.shader].add_uniform(Stage::Undeclared, &uni, UniformValue::Tex(slot));
                            // newInputTex.set(getTempTexture(cgl))
                            let t = e.temp_texture();
                            e.set(p, Value::Obj(t));
                            self.uniforms.push((uni, Uni::Tex(p)));
                        }
                        "vec2" | "vec3" | "vec4" if !self.has_input(&uni) => {
                            let num = match ty {
                                "vec4" => 4,
                                "vec3" => 3,
                                _ => 2,
                            };
                            let zero = match num {
                                2 => UniformValue::F2([0.0; 2]),
                                3 => UniformValue::F3([0.0; 3]),
                                _ => UniformValue::F4([0.0; 4]),
                            };
                            e.cgl.shaders[self.shader].add_uniform(Stage::Undeclared, &uni, zero);
                            let ports = ["X", "Y", "Z", "W"][..num].iter().map(|c| add(e, &format!("{uni} {c}"), Kind::Value, Value::Num(0.0))).collect();
                            self.uniforms.push((uni, Uni::Vec(ports)));
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    fn update_shader(&mut self, e: &mut Engine) {
        let (vert, frag) = (e.get(self.vert).as_str().to_string(), e.get(self.frag).as_str().to_string());
        e.cgl.shaders[self.shader].set_source(&vert, &frag);
        self.parse_uniforms(e, &vert);
        self.parse_uniforms(e, &frag);
        self.needs_update = false;
    }

    /// uniform values from their ports (cables' port-bound uniforms and setVectorValues)
    fn set_values(&self, e: &mut Engine) {
        for (name, u) in &self.uniforms {
            let v = match u {
                Uni::Float(p) => UniformValue::F1(e.num(*p) as f32),
                Uni::Int(p) => UniformValue::I1(e.num(*p) as i32),
                Uni::Bool(p) => UniformValue::Bool(e.bool(*p)),
                Uni::Vec(ps) => {
                    let c: Vec<f32> = ps.iter().map(|p| e.num(*p) as f32).collect();
                    match c.len() {
                        2 => UniformValue::F2([c[0], c[1]]),
                        3 => UniformValue::F3([c[0], c[1], c[2]]),
                        _ => UniformValue::F4([c[0], c[1], c[2], c[3]]),
                    }
                }
                _ => continue,
            };
            e.cgl.shaders[self.shader].set_uniform(name, v);
        }
    }
}

impl Op for CustomShader {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.frag || p == self.vert {
            if e.is_linked(self.frag) && e.get(self.frag).as_str().is_empty() {
                return;
            }
            self.needs_update = true;
        } else if let Some((_, Uni::Tex(tp))) = self.uniforms.iter().find(|(_, u)| matches!(u, Uni::Tex(t) if *t == p)) {
            // a texture input set to nothing gets the temp texture again
            let tp = *tp;
            if matches!(e.get(tp), Value::None) {
                let t = e.temp_texture();
                e.set(tp, Value::Obj(t));
            }
        }
    }
    fn values_set(&mut self, e: &mut Engine) {
        self.update_shader(e);
    }
    fn init(&mut self, e: &mut Engine) {
        self.update_shader(e);
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        self.set_values(e);
        if self.needs_update {
            self.update_shader(e);
        }
        // pushTextures
        for (name, u) in &self.uniforms {
            if let Uni::Tex(p) = u {
                let t = e.texture(*p).unwrap_or_else(|| e.cgl.empty_texture());
                e.cgl.shaders[self.shader].push_texture(name, t);
            }
        }
        let mat = e.bool(self.as_material);
        if mat {
            e.cgl.push_shader(self.shader);
        }
        e.trigger(self.trigger);
        e.cgl.shaders[self.shader].pop_textures();
        if mat {
            e.cgl.pop_shader();
        }
    }
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.Shader.CustomShader_v2", custom_shader_v2);
}
