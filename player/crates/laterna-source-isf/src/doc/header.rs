//! The header: ISF 2 (ISFVSN "2"); ISF 1 files read the same way (PERSISTENT_BUFFERS, vv_FragNormCoord).

use serde_json::Value as Json;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Event,
    Bool,
    Long,
    Float,
    Point2D,
    Color,
    Image,
    Audio,
    AudioFft,
}

#[derive(Clone, Debug)]
pub struct Input {
    pub name: String,
    pub kind: Kind,
    pub label: Option<String>,
    pub default: Json,
    pub min: Json,
    pub max: Json,
    /// long: the values and their labels
    pub values: Vec<f64>,
    pub labels: Vec<String>,
    /// audio / audioFFT: samples or bins wanted (MAX)
    pub samples: Option<usize>,
}

impl Input {
    /// An image the shader samples (an image input, audio as an image).
    pub fn is_image(&self) -> bool {
        matches!(self.kind, Kind::Image | Kind::Audio | Kind::AudioFft)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Pass {
    pub target: Option<String>,
    pub persistent: bool,
    pub float: bool,
    /// size expressions ("$WIDTH/2"); None: the render size
    pub width: Option<String>,
    pub height: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Doc {
    pub description: Option<String>,
    pub credit: Option<String>,
    pub inputs: Vec<Input>,
    /// at least one (a document without PASSES has one pass to the output)
    pub passes: Vec<Pass>,
    /// (name, file below the shader's folder; empty: a black image)
    pub imported: Vec<(String, String)>,
    /// the GLSL after the header
    pub body: String,
}

/// Splits the header off and reads it.
pub fn parse(src: &str) -> Result<Doc, String> {
    let start = src.find("/*").ok_or("no ISF header (a /*{ … }*/ comment first)")?;
    let end = src[start..].find("*/").map(|e| start + e).ok_or("the ISF header comment is not closed")?;
    let json_text = src[start + 2..end].trim();
    let h: Json = serde_json::from_str(json_text)
        .or_else(|_| serde_json::from_str(&strip_trailing_commas(json_text)))
        .map_err(|e| format!("ISF header: {}", e))?;
    let mut d = Doc { body: src[end + 2..].to_string(), ..Default::default() };
    d.description = h["DESCRIPTION"].as_str().map(String::from);
    d.credit = h["CREDIT"].as_str().map(String::from);
    for i in h["INPUTS"].as_array().into_iter().flatten() {
        d.inputs.push(input(i)?);
    }
    d.passes = passes(&h);
    d.imported = imported(&h["IMPORTED"]);
    Ok(d)
}

/// One of INPUTS.
fn input(i: &Json) -> Result<Input, String> {
    let name = i["NAME"].as_str().ok_or("an input without NAME")?.to_string();
    let kind = match i["TYPE"].as_str().unwrap_or("") {
        "event" => Kind::Event,
        "bool" => Kind::Bool,
        "long" => Kind::Long,
        "float" => Kind::Float,
        "point2D" => Kind::Point2D,
        "color" => Kind::Color,
        "image" => Kind::Image,
        "audio" => Kind::Audio,
        "audioFFT" => Kind::AudioFft,
        t => return Err(format!("input {}: unknown TYPE {:?}", name, t)),
    };
    let values: Vec<f64> = i["VALUES"].as_array().into_iter().flatten().filter_map(|v| v.as_f64()).collect();
    let labels: Vec<String> = i["LABELS"].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(String::from)).collect();
    let default = if i["DEFAULT"].is_null() { i["IDENTITY"].clone() } else { i["DEFAULT"].clone() };
    let samples = if matches!(kind, Kind::Audio | Kind::AudioFft) { i["MAX"].as_u64().map(|n| n as usize) } else { None };
    Ok(Input {
        name,
        kind,
        label: i["LABEL"].as_str().map(String::from),
        default,
        min: i["MIN"].clone(),
        max: i["MAX"].clone(),
        values,
        labels,
        samples,
    })
}

/// PASSES; at least one (a document without them has one pass to the output).
fn passes(h: &Json) -> Vec<Pass> {
    // ISF 1: PERSISTENT_BUFFERS names targets that persist
    let persistent_v1: Vec<String> = match &h["PERSISTENT_BUFFERS"] {
        Json::Array(a) => a.iter().filter_map(|v| v.as_str().map(String::from)).collect(),
        Json::Object(o) => o.keys().cloned().collect(),
        _ => vec![],
    };
    let mut passes = vec![];
    for p in h["PASSES"].as_array().into_iter().flatten() {
        let target = p["TARGET"].as_str().filter(|t| !t.is_empty()).map(String::from);
        let persistent_v2 = p["PERSISTENT"].as_bool().unwrap_or(false) || p["PERSISTENT"].as_i64() == Some(1);
        let persistent = persistent_v2 || target.as_ref().is_some_and(|t| persistent_v1.contains(t));
        let float = p["FLOAT"].as_bool().unwrap_or(false) || p["FLOAT"].as_i64() == Some(1);
        let size = |v: &Json| match v {
            Json::String(s) => Some(s.clone()),
            Json::Number(n) => Some(n.to_string()),
            _ => None,
        };
        passes.push(Pass { target, persistent, float, width: size(&p["WIDTH"]), height: size(&p["HEIGHT"]) });
    }
    if passes.is_empty() {
        passes.push(Pass::default());
    }
    passes
}

/// IMPORTED, as an object by name or a list with NAMEs: (name, path).
fn imported(imported: &Json) -> Vec<(String, String)> {
    let path = |v: &Json| v["PATH"].as_str().unwrap_or("").to_string();
    match imported {
        Json::Object(o) => o.iter().map(|(k, v)| (v["NAME"].as_str().unwrap_or(k).to_string(), path(v))).collect(),
        Json::Array(a) => a.iter().filter_map(|v| Some((v["NAME"].as_str()?.to_string(), path(v)))).collect(),
        _ => vec![],
    }
}

/// Some ISF files have trailing commas in their header (the reference parsers accept them).
fn strip_trailing_commas(s: &str) -> String {
    let b: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut in_str = false;
    for i in 0..b.len() {
        let c = b[i];
        if c == '"' && (i == 0 || b[i - 1] != '\\') {
            in_str = !in_str;
        }
        if !in_str && c == ',' {
            let next = b[i + 1..].iter().find(|c| !c.is_whitespace());
            if matches!(next, Some(']') | Some('}')) {
                continue;
            }
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_inputs_passes() {
        let src = r#"/*{
  "ISFVSN": "2", "DESCRIPTION": "test",
  "INPUTS": [
    {"NAME": "speed", "TYPE": "float", "DEFAULT": 0.5, "MIN": 0, "MAX": 2},
    {"NAME": "mode", "TYPE": "long", "VALUES": [0, 1], "LABELS": ["a", "b"], "DEFAULT": 1},
    {"NAME": "tint", "TYPE": "color", "DEFAULT": [1, 0, 0, 1]},
    {"NAME": "wave", "TYPE": "audio", "MAX": 256},
  ],
  "PASSES": [{"TARGET": "buf", "PERSISTENT": true, "FLOAT": true, "WIDTH": "$WIDTH/2"}, {}],
  "IMPORTED": {"logo": {"PATH": "logo.png"}}
}*/
void main() { gl_FragColor = vec4(1.0); }"#;
        let d = parse(src).unwrap();
        assert_eq!(d.inputs.len(), 4);
        assert_eq!(d.inputs[1].values, vec![0.0, 1.0]);
        assert_eq!(d.inputs[3].samples, Some(256));
        assert!(d.passes[0].persistent && d.passes[0].float);
        assert_eq!(d.passes[0].width.as_deref(), Some("$WIDTH/2"));
        assert_eq!(d.passes[1].target, None);
        assert_eq!(d.imported, vec![("logo".to_string(), "logo.png".to_string())]);
        assert!(d.body.contains("gl_FragColor"));
    }
}
