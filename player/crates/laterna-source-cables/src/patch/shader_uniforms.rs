//! The unlinked uniforms of CustomShader ops as controls.

use laterna_source::{Param, ParamKind, ParamValue};
use crate::engine::{Engine, Value};
use super::marks::{Marks, parse_marks};

/// Ops whose GLSL uniforms are ports (cables' CustomShader).
pub(super) const SHADER_OPS: [&str; 1] = ["Ops.Gl.Shader.CustomShader_v2"];

/// A uniform declaration: type, name and what its line comment says (`// range 0 1`, `// hidden`, `// color`).
#[derive(Debug, PartialEq)]
struct Uniform {
    ty: String,
    name: String,
    range: Option<(f64, f64)>,
    hidden: bool,
    color: bool,
}

/// "UNI <type> <name>[, <name>]; // comment" and "uniform ..." lines of GLSL.
fn parse_uniforms(src: &str) -> Vec<Uniform> {
    let mut out = vec![];
    for line in src.lines() {
        let (code, comment) = line.split_once("//").unwrap_or((line, ""));
        let Marks { range, hidden, color } = parse_marks(comment);
        for stmt in code.split(';') {
            let w: Vec<&str> = stmt.split_whitespace().collect();
            if w.len() < 3 || (w[0] != "UNI" && w[0] != "uniform") {
                continue;
            }
            for n in w[2..].join("").split(',').filter(|n| !n.is_empty() && !n.contains('[')) {
                out.push(Uniform { ty: w[1].to_string(), name: n.to_string(), range, hidden, color });
            }
        }
    }
    out
}

/// The controls of a patch's shaders: each uniform port of a CustomShader that is not linked (a linked one is
/// driven by the patch: time, resolution, audio), as a float / bool / point / colour. Name "shader/<uniform>",
/// label the uniform's name; shaders declaring the same uniform (passes of one effect) share the control.
/// Not: textures, matrices, arrays, uniforms starting with "_" or marked `// hidden`.
pub(super) fn shader_uniforms(e: &Engine) -> Vec<(Param, Vec<Vec<crate::engine::PortId>>)> {
    let mut out: Vec<(Param, Vec<Vec<crate::engine::PortId>>)> = vec![];
    for slot in e.ops.iter().filter(|o| SHADER_OPS.contains(&o.name.as_str())) {
        let port = |name: &str| slot.ports.iter().copied().find(|&p| e.ports[p].name == name);
        let code = |name: &str| port(name).map(|p| e.ports[p].value.as_str().to_string()).unwrap_or_default();
        let mut seen = std::collections::HashSet::new();
        for u in parse_uniforms(&code("Vertex Code")).into_iter().chain(parse_uniforms(&code("Fragment Code"))) {
            if u.hidden || u.name.starts_with('_') || !seen.insert(u.name.clone()) {
                continue;
            }
            let comps: &[&str] = match u.ty.as_str() {
                "vec2" => &["X", "Y"],
                "vec3" => &["X", "Y", "Z"],
                "vec4" => &["X", "Y", "Z", "W"],
                _ => &[""],
            };
            let ports: Option<Vec<_>> = comps.iter().map(|c| port(&if c.is_empty() { u.name.clone() } else { format!("{} {}", u.name, c) })).collect();
            let Some(ports) = ports else { continue };
            if ports.iter().any(|&p| !e.ports[p].links.is_empty()) {
                continue;
            }
            let num = |p: crate::engine::PortId| match &e.ports[p].value {
                Value::Num(n) => *n,
                Value::Bool(b) => *b as i32 as f64,
                _ => 0.0,
            };
            let looks_color = u.color || u.name.to_lowercase().contains("col");
            let (kind, default) = match (u.ty.as_str(), comps.len()) {
                ("float" | "int", _) => (ParamKind::Float { min: u.range.map(|r| r.0), max: u.range.map(|r| r.1) }, ParamValue::Float(num(ports[0]))),
                ("bool", _) => (ParamKind::Bool, ParamValue::Bool(num(ports[0]) != 0.0)),
                ("vec2", _) => {
                    let (min, max) = (u.range.map(|r| [r.0, r.0]), u.range.map(|r| [r.1, r.1]));
                    (ParamKind::Point { min, max }, ParamValue::Point([num(ports[0]), num(ports[1])]))
                }
                ("vec3" | "vec4", n) if looks_color => {
                    let a = if n == 4 { num(ports[3]) } else { 1.0 };
                    (ParamKind::Color, ParamValue::Color([num(ports[0]), num(ports[1]), num(ports[2]), a]))
                }
                _ => continue,
            };
            let name = format!("shader/{}", u.name);
            match out.iter_mut().find(|(p, _)| p.name == name) {
                // another pass of the effect: same control, if it is the same kind
                Some((p, groups)) => {
                    if std::mem::discriminant(&p.kind) == std::mem::discriminant(&kind) {
                        groups.push(ports);
                    }
                }
                None => out.push((Param { name, label: u.name.clone(), kind, default }, vec![ports])),
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uniform_declarations_and_comments() {
        let u = parse_uniforms("IN vec2 texCoord;\nUNI float resX;\nUNI float speed; // range 0 2\nUNI vec3 tint; // colour\nuniform bool a, b;\nUNI float _hid;\nUNI float k[4];\nUNI sampler2D tex; // hidden");
        let names: Vec<(&str, &str)> = u.iter().map(|u| (u.ty.as_str(), u.name.as_str())).collect();
        assert_eq!(names, [("float", "resX"), ("float", "speed"), ("vec3", "tint"), ("bool", "a"), ("bool", "b"), ("float", "_hid"), ("sampler2D", "tex")]);
        assert_eq!(u[1].range, Some((0.0, 2.0)));
        assert!(u[2].color && u[6].hidden && !u[0].color);
    }
}
