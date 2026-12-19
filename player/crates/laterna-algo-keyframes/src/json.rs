//! Anim.deserialize: an Anim from the JSON cables saves.

use serde_json::Value as Json;

use crate::anim::sort;
use crate::{Anim, Key, Loop};

impl Anim {
    /// Anim.deserialize({keys: [{t, v, e, cp1, cp2, clipId}], loop})
    pub fn from_json(obj: &Json) -> Anim {
        let looping = match obj.get("loop") {
            Some(Json::Bool(b)) => *b as u32,
            v => num(v).unwrap_or(0.0) as u32,
        };
        // keys may be an array or an object with numeric keys ("for (const ani in obj.keys)")
        let json_keys: Vec<&Json> = match obj.get("keys") {
            Some(Json::Array(k)) => k.iter().collect(),
            Some(Json::Object(m)) => m.values().collect(),
            _ => vec![],
        };
        let mut keys = vec![];
        for k in json_keys {
            let e = num(k.get("e")).unwrap_or(0.0) as u32;
            let mut key = Key::new(0.0, 0.0, e);
            key.time = num(k.get("t")).or_else(|| num(k.get("time"))).unwrap_or(0.0);
            key.value = num(k.get("v")).or_else(|| num(k.get("value"))).unwrap_or(0.0);
            if k.get("cp1").is_some() {
                key.cp1 = pair(k.get("cp1"));
                key.cp2 = pair(k.get("cp2"));
            }
            // AnimKey.set: "if (obj.clipId) this.clipId = obj.clipId"
            key.clip_id = k.get("clipId").and_then(|c| c.as_str()).filter(|c| !c.is_empty()).map(String::from);
            keys.push(key);
        }
        sort(&mut keys);
        Anim::built(keys, Loop::from_cables(looping), 0)
    }
}

fn num(v: Option<&Json>) -> Option<f64> {
    match v? {
        Json::Number(n) => n.as_f64(),
        Json::Bool(b) => Some(*b as u8 as f64),
        Json::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

fn pair(v: Option<&Json>) -> Option<[f64; 2]> {
    let a = v?.as_array()?;
    Some([a.first()?.as_f64()?, a.get(1)?.as_f64()?])
}
