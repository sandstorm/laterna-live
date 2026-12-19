//! `ParamValue`: a control's value, and its JSON.

use serde_json::{json, Value as Json};

use crate::ParamKind;

/// A control's value. Which one a control takes follows from its `ParamKind` (`fits`).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "Json", into = "Json")]
// (its JSON is that of the variant inside: a number, true / false, [r, g, b, a], [x, y], a string)
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(untagged))]
pub enum ParamValue {
    /// `Float`, or `Choice` (one of its values)
    Float(f64),
    /// `Bool`, or `Event` (true: it fires)
    Bool(bool),
    /// `Color`: r, g, b, a, 0..1 each
    Color([f64; 4]),
    /// `Point`: x, y
    Point([f64; 2]),
    /// `Text`, or `Image`: a file name in the source's folder, or "show:<path>" in the show's folder
    Text(String),
}

impl ParamValue {
    /// From its JSON: a number, true / false, [r, g, b, a] (or [r, g, b]: opaque), [x, y], a string.
    pub fn from_json(v: &Json) -> Result<ParamValue, String> {
        let wrong = || format!("not a control value (a number, true / false, [r, g, b, a], [x, y] or a text): {}", v);
        let number = |v: &Json| v.as_f64().filter(|n| n.is_finite());
        Ok(match v {
            Json::Number(_) => ParamValue::Float(number(v).ok_or_else(wrong)?),
            Json::Bool(b) => ParamValue::Bool(*b),
            Json::String(s) => ParamValue::Text(s.clone()),
            Json::Array(a) => {
                let n: Vec<f64> = a.iter().map(number).collect::<Option<_>>().ok_or_else(wrong)?;
                match n[..] {
                    [x, y] => ParamValue::Point([x, y]),
                    [r, g, b] => ParamValue::Color([r, g, b, 1.0]),
                    [r, g, b, a] => ParamValue::Color([r, g, b, a]),
                    _ => return Err(wrong()),
                }
            }
            _ => return Err(wrong()),
        })
    }

    /// Its JSON.
    pub fn to_json(&self) -> Json {
        match self {
            ParamValue::Float(n) => json!(n),
            ParamValue::Bool(b) => json!(b),
            ParamValue::Color(c) => json!(c),
            ParamValue::Point(p) => json!(p),
            ParamValue::Text(s) => json!(s),
        }
    }

    /// Whether a control of `kind` takes it.
    pub fn fits(&self, kind: &ParamKind) -> bool {
        matches!(
            (self, kind),
            (ParamValue::Float(_), ParamKind::Float { .. } | ParamKind::Choice { .. })
                | (ParamValue::Bool(_), ParamKind::Bool | ParamKind::Event)
                | (ParamValue::Color(_), ParamKind::Color)
                | (ParamValue::Point(_), ParamKind::Point { .. })
                | (ParamValue::Text(_), ParamKind::Text | ParamKind::Image)
        )
    }

    /// As one number: a float, a bool as 0 or 1.
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            ParamValue::Float(n) => Some(*n),
            ParamValue::Bool(b) => Some(*b as u8 as f64),
            _ => None,
        }
    }

    /// As numbers: a float or a bool as one, a colour as four, a point as two.
    pub fn numbers(&self) -> Vec<f64> {
        match self {
            ParamValue::Color(c) => c.to_vec(),
            ParamValue::Point(p) => p.to_vec(),
            v => v.as_f64().into_iter().collect(),
        }
    }

    pub fn as_color(&self) -> Option<[f64; 4]> {
        match self {
            ParamValue::Color(c) => Some(*c),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            ParamValue::Text(s) => Some(s),
            _ => None,
        }
    }
}

impl TryFrom<Json> for ParamValue {
    type Error = String;

    fn try_from(v: Json) -> Result<ParamValue, String> {
        ParamValue::from_json(&v)
    }
}

impl From<ParamValue> for Json {
    fn from(v: ParamValue) -> Json {
        v.to_json()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_both_ways() {
        let back = |v: Json| ParamValue::from_json(&v).unwrap().to_json();
        for v in [json!(0.5), json!(3.0), json!(true), json!("show:images/a.png"), json!([0.25, 1.0, 0.0, 0.5]), json!([0.5, 0.75])] {
            assert_eq!(back(v.clone()), v);
        }
        assert_eq!(ParamValue::from_json(&json!([1, 0, 0])), Ok(ParamValue::Color([1.0, 0.0, 0.0, 1.0])), "no alpha: opaque");
        for wrong in [json!(null), json!({"r": 1}), json!([1]), json!([1, 2, 3, 4, 5]), json!([1, "x"])] {
            let e = ParamValue::from_json(&wrong).unwrap_err();
            assert!(e.contains("not a control value"), "{}", e);
        }
    }

    #[test]
    fn fits_its_kind() {
        let float = ParamKind::Float { min: None, max: None };
        assert!(ParamValue::Float(1.0).fits(&float) && !ParamValue::Bool(true).fits(&float));
        assert!(ParamValue::Bool(true).fits(&ParamKind::Event));
        assert!(ParamValue::Text("a.png".into()).fits(&ParamKind::Image));
        assert!(!ParamValue::Point([0.0, 1.0]).fits(&ParamKind::Color));
    }
}
