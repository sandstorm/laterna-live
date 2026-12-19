//! JSON parsed with JSON.parse key order, for Ops.Number.Preset.

use serde_json::Value as Json;
use crate::engine::Value;

/// A JSON value whose objects keep their keys in JSON.parse order (array-index keys first,
/// ascending, then the rest as written).
pub(super) enum OJson {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<OJson>),
    Obj(Vec<(String, OJson)>),
}

impl OJson {
    pub(super) fn parse(s: &str) -> Option<OJson> {
        serde_json::from_str(s).ok()
    }
    pub(super) fn get(&self, k: &str) -> Option<&OJson> {
        match self {
            OJson::Obj(m) => m.iter().find(|(n, _)| n == k).map(|(_, v)| v),
            _ => None,
        }
    }
    pub(super) fn value(&self) -> Value {
        match self {
            OJson::Num(n) => Value::Num(*n),
            OJson::Bool(b) => Value::Bool(*b),
            OJson::Str(s) => Value::Str(s.as_str().into()),
            _ => Value::None,
        }
    }
    pub(super) fn to_json(&self) -> Json {
        match self {
            OJson::Null => Json::Null,
            OJson::Bool(b) => Json::Bool(*b),
            OJson::Num(n) => serde_json::Number::from_f64(*n).map(Json::Number).unwrap_or(Json::Null),
            OJson::Str(s) => Json::String(s.clone()),
            OJson::Arr(a) => Json::Array(a.iter().map(|v| v.to_json()).collect()),
            OJson::Obj(m) => Json::Object(m.iter().map(|(k, v)| (k.clone(), v.to_json())).collect()),
        }
    }
}

impl<'de> serde::Deserialize<'de> for OJson {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<OJson, D::Error> {
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = OJson;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("JSON")
            }
            fn visit_unit<E>(self) -> Result<OJson, E> {
                Ok(OJson::Null)
            }
            fn visit_bool<E>(self, b: bool) -> Result<OJson, E> {
                Ok(OJson::Bool(b))
            }
            fn visit_i64<E>(self, n: i64) -> Result<OJson, E> {
                Ok(OJson::Num(n as f64))
            }
            fn visit_u64<E>(self, n: u64) -> Result<OJson, E> {
                Ok(OJson::Num(n as f64))
            }
            fn visit_f64<E>(self, n: f64) -> Result<OJson, E> {
                Ok(OJson::Num(n))
            }
            fn visit_str<E>(self, s: &str) -> Result<OJson, E> {
                Ok(OJson::Str(s.to_string()))
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut a: A) -> Result<OJson, A::Error> {
                let mut v = vec![];
                while let Some(x) = a.next_element()? {
                    v.push(x);
                }
                Ok(OJson::Arr(v))
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(self, mut a: A) -> Result<OJson, A::Error> {
                let mut m: Vec<(String, OJson)> = vec![];
                while let Some((k, v)) = a.next_entry::<String, OJson>()? {
                    match m.iter_mut().find(|(n, _)| *n == k) {
                        Some(e) => e.1 = v, // duplicate key: last value, first position
                        None => m.push((k, v)),
                    }
                }
                let index = |k: &str| k.parse::<u32>().ok().filter(|i| i.to_string() == k && *i != u32::MAX);
                m.sort_by_key(|(k, _)| index(k).map(|i| (0, i)).unwrap_or((1, 0)));
                Ok(OJson::Obj(m))
            }
        }
        d.deserialize_any(V)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordered_json_keys() {
        let Some(OJson::Obj(m)) = OJson::parse(r#"{"b":1,"a":2,"2":3,"1":4}"#) else { panic!() };
        let keys: Vec<&str> = m.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, ["1", "2", "b", "a"]);
    }
}
