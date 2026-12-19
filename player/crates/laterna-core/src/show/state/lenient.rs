//! state.json's values and animations as read: one that is no control value (`ParamValue`) or no `Animation` is left out,
//! with a warning saying where it was; the rest of the state stays.

use serde_json::Value as Json;

use laterna_source::ParamValue;

use super::animation::Animation;

type Check = fn(&Json) -> Result<(), String>;

/// The fields that hold values or animations, how deep these lie ({id: {name: value}}: 2), and what they must be.
const FIELDS: [(&str, usize, Check); 5] = [
    ("values", 2, value),
    ("presets", 3, value),
    ("animations", 2, animation),
    ("lastAnimations", 3, animation),
    ("presetAnimations", 3, animation),
];

fn value(v: &Json) -> Result<(), String> {
    ParamValue::from_json(v).map(drop)
}

fn animation(v: &Json) -> Result<(), String> {
    serde_json::from_value::<Animation>(v.clone()).map(drop).map_err(|e| e.to_string())
}

/// `state` without the values and animations that do not parse.
pub(super) fn without_wrong(mut state: Json) -> Json {
    for (field, depth, check) in FIELDS {
        if let Some(v) = state.get_mut(field) {
            drop_wrong(v, depth, check, field);
        }
    }
    state
}

fn drop_wrong(v: &mut Json, depth: usize, check: Check, path: &str) {
    let Some(m) = v.as_object_mut() else { return };
    if depth > 1 {
        for (k, inner) in m.iter_mut() {
            drop_wrong(inner, depth - 1, check, &format!("{} {}", path, k));
        }
        return;
    }
    m.retain(|k, leaf| match check(leaf) {
        Ok(()) => true,
        Err(e) => {
            log::warn!("state.json: {} {} left out: {}", path, k, e);
            false
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_what_is_wrong_is_left_out() {
        crate::testing::capture_log();
        let beat = json!({"mode": "beat", "curve": "sine", "beats": 4, "from": 0, "to": 1});
        let v = without_wrong(json!({"values": {"g/a": {"level": 0.5, "tint": null}}, "presets": {"g/a": {"1": {"x": {"r": 1}, "y": true}}},
            "animations": {"g/a": {"level": beat, "x": {"mode": "beat"}}}, "presetAnimations": {"g/a": {"1": null}}, "selected": "g/a"}));
        assert_eq!(v, json!({"values": {"g/a": {"level": 0.5}}, "presets": {"g/a": {"1": {"y": true}}}, "animations": {"g/a": {"level": beat}},
            "presetAnimations": {"g/a": {"1": null}}, "selected": "g/a"}));
        assert!(crate::testing::log_lines().contains("values g/a tint left out"), "{}", crate::testing::log_lines());
    }
}
