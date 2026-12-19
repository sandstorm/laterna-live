//! The ISF document: the JSON header in the shader's first comment (inputs, passes, imported images) and the
//! GLSL after it. ISF 2 (ISFVSN "2"); ISF 1 files read the same way (PERSISTENT_BUFFERS, vv_FragNormCoord).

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
    let h: Json = serde_json::from_str(json_text).or_else(|_| serde_json::from_str(&strip_trailing_commas(json_text))).map_err(|e| format!("ISF header: {}", e))?;
    let mut d = Doc { body: src[end + 2..].to_string(), ..Default::default() };
    d.description = h["DESCRIPTION"].as_str().map(String::from);
    d.credit = h["CREDIT"].as_str().map(String::from);
    for i in h["INPUTS"].as_array().into_iter().flatten() {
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
        d.inputs.push(Input { name, kind, label: i["LABEL"].as_str().map(String::from), default, min: i["MIN"].clone(), max: i["MAX"].clone(), values, labels, samples });
    }
    // ISF 1: PERSISTENT_BUFFERS names targets that persist
    let persistent_v1: Vec<String> = match &h["PERSISTENT_BUFFERS"] {
        Json::Array(a) => a.iter().filter_map(|v| v.as_str().map(String::from)).collect(),
        Json::Object(o) => o.keys().cloned().collect(),
        _ => vec![],
    };
    for p in h["PASSES"].as_array().into_iter().flatten() {
        let target = p["TARGET"].as_str().filter(|t| !t.is_empty()).map(String::from);
        let persistent = p["PERSISTENT"].as_bool().unwrap_or(false) || p["PERSISTENT"].as_i64() == Some(1) || target.as_ref().is_some_and(|t| persistent_v1.contains(t));
        let float = p["FLOAT"].as_bool().unwrap_or(false) || p["FLOAT"].as_i64() == Some(1);
        let size = |v: &Json| match v {
            Json::String(s) => Some(s.clone()),
            Json::Number(n) => Some(n.to_string()),
            _ => None,
        };
        d.passes.push(Pass { target, persistent, float, width: size(&p["WIDTH"]), height: size(&p["HEIGHT"]) });
    }
    if d.passes.is_empty() {
        d.passes.push(Pass::default());
    }
    match &h["IMPORTED"] {
        Json::Object(o) => {
            for (k, v) in o {
                d.imported.push((v["NAME"].as_str().unwrap_or(k).to_string(), v["PATH"].as_str().unwrap_or("").to_string()));
            }
        }
        Json::Array(a) => {
            for v in a {
                if let Some(n) = v["NAME"].as_str() {
                    d.imported.push((n.to_string(), v["PATH"].as_str().unwrap_or("").to_string()));
                }
            }
        }
        _ => {}
    }
    Ok(d)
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

/// A pass size expression: numbers, $WIDTH, $HEIGHT, $<input>, + - * / ( ) and floor, ceil, round, min, max, abs,
/// sqrt, pow.
pub fn eval(expr: &str, var: &dyn Fn(&str) -> Option<f64>) -> Result<f64, String> {
    let t: Vec<char> = expr.chars().filter(|c| !c.is_whitespace()).collect();
    let mut p = Parser { t, i: 0, var };
    let v = p.sum()?;
    if p.i != p.t.len() {
        return Err(format!("{}: unexpected {:?}", expr, p.t[p.i]));
    }
    Ok(v)
}

struct Parser<'a> {
    t: Vec<char>,
    i: usize,
    var: &'a dyn Fn(&str) -> Option<f64>,
}

impl Parser<'_> {
    fn peek(&self) -> Option<char> {
        self.t.get(self.i).copied()
    }
    fn sum(&mut self) -> Result<f64, String> {
        let mut v = self.product()?;
        while let Some(c @ ('+' | '-')) = self.peek() {
            self.i += 1;
            let r = self.product()?;
            v = if c == '+' { v + r } else { v - r };
        }
        Ok(v)
    }
    fn product(&mut self) -> Result<f64, String> {
        let mut v = self.unary()?;
        while let Some(c @ ('*' | '/')) = self.peek() {
            self.i += 1;
            let r = self.unary()?;
            v = if c == '*' { v * r } else { v / r };
        }
        Ok(v)
    }
    fn unary(&mut self) -> Result<f64, String> {
        if self.peek() == Some('-') {
            self.i += 1;
            return Ok(-self.unary()?);
        }
        self.atom()
    }
    fn word(&mut self) -> String {
        let s = self.i;
        while self.peek().is_some_and(|c| c.is_alphanumeric() || c == '_') {
            self.i += 1;
        }
        self.t[s..self.i].iter().collect()
    }
    fn atom(&mut self) -> Result<f64, String> {
        match self.peek() {
            Some('(') => {
                self.i += 1;
                let v = self.sum()?;
                if self.peek() != Some(')') {
                    return Err("missing )".into());
                }
                self.i += 1;
                Ok(v)
            }
            Some('$') => {
                self.i += 1;
                let w = self.word();
                (self.var)(&w).ok_or(format!("unknown ${}", w))
            }
            Some(c) if c.is_ascii_digit() || c == '.' => {
                let s = self.i;
                while self.peek().is_some_and(|c| c.is_ascii_digit() || c == '.') {
                    self.i += 1;
                }
                let n: String = self.t[s..self.i].iter().collect();
                n.parse().map_err(|_| format!("bad number {}", n))
            }
            Some(c) if c.is_alphabetic() => {
                let f = self.word();
                if self.peek() != Some('(') {
                    return Err(format!("{}: a function needs (", f));
                }
                self.i += 1;
                let mut args = vec![self.sum()?];
                while self.peek() == Some(',') {
                    self.i += 1;
                    args.push(self.sum()?);
                }
                if self.peek() != Some(')') {
                    return Err("missing )".into());
                }
                self.i += 1;
                let a = args[0];
                let b = args.get(1).copied().unwrap_or(0.0);
                Ok(match f.as_str() {
                    "floor" => a.floor(),
                    "ceil" => a.ceil(),
                    "round" => a.round(),
                    "abs" => a.abs(),
                    "sqrt" => a.sqrt(),
                    "min" => a.min(b),
                    "max" => a.max(b),
                    "pow" => a.powf(b),
                    _ => return Err(format!("unknown function {}", f)),
                })
            }
            c => Err(format!("unexpected {:?}", c)),
        }
    }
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

    #[test]
    fn size_expressions() {
        let v = |n: &str| match n {
            "WIDTH" => Some(1920.0),
            "HEIGHT" => Some(1080.0),
            "blur" => Some(4.0),
            _ => None,
        };
        assert_eq!(eval("$WIDTH/2", &v).unwrap(), 960.0);
        assert_eq!(eval("floor($HEIGHT / (3 + 1))", &v).unwrap(), 270.0);
        assert_eq!(eval("max($WIDTH/$blur, 16)", &v).unwrap(), 480.0);
        assert_eq!(eval("-2*-3", &v).unwrap(), 6.0);
        assert!(eval("$NOPE", &v).is_err());
    }
}
