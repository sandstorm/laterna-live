//! state.json's values and animations as read: one that is no control value (`ParamValue`) or no `Animation` is left out,
//! with a warning saying where it was; the rest of the state stays.

use serde_json::Value as Json;

use laterna_source::ParamValue;

use laterna_show_types::controls::Animation;

type Check = fn(&Json) -> Result<(), String>;

/// The objects that hold values or animations ("*": every key), and what each of their entries must be.
const FIELDS: [(&[&str], Check); 5] = [
    (&["controls", "*", "values"], value),
    (&["controls", "*", "animations"], animation),
    (&["controls", "*", "lastAnimations", "*"], animation),
    (&["controls", "*", "presets", "*", "values"], value),
    (&["controls", "*", "presets", "*", "animations"], animation),
];

fn value(v: &Json) -> Result<(), String> {
    ParamValue::from_json(v).map(drop)
}

fn animation(v: &Json) -> Result<(), String> {
    serde_json::from_value::<Animation>(v.clone()).map(drop).map_err(|e| e.to_string())
}

/// `state` without the values and animations that do not parse.
pub(super) fn without_wrong(mut state: Json) -> Json {
    for (path, check) in FIELDS {
        drop_wrong(&mut state, path, check, "");
    }
    state
}

fn drop_wrong(v: &mut Json, path: &[&str], check: Check, at: &str) {
    let Some(m) = v.as_object_mut() else { return };
    match path.split_first() {
        None => m.retain(|k, leaf| match check(leaf) {
            Ok(()) => true,
            Err(e) => {
                log::warn!("state.json:{} {} left out: {}", at, k, e);
                false
            }
        }),
        Some((&"*", rest)) => {
            for (k, inner) in m.iter_mut() {
                drop_wrong(inner, rest, check, &format!("{} {}", at, k));
            }
        }
        Some((key, rest)) => {
            if let Some(inner) = m.get_mut(*key) {
                drop_wrong(inner, rest, check, &format!("{} {}", at, key));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_what_is_wrong_is_left_out() {
        crate::testing::capture_log();
        let beat = json!({"mode": "beat", "curve": "sine", "beats": 4, "from": 0, "to": 1});
        let v = without_wrong(json!({"controls": {"g/a": {"values": {"level": 0.5, "tint": null}, "presets": {"1": {"values": {"x": {"r": 1}, "y": true}}},
            "animations": {"level": beat, "x": {"mode": "beat"}}}}, "selected": "g/a"}));
        assert_eq!(v, json!({"controls": {"g/a": {"values": {"level": 0.5}, "presets": {"1": {"values": {"y": true}}}, "animations": {"level": beat}}},
            "selected": "g/a"}));
        assert!(crate::testing::log_lines().contains("controls g/a values tint left out"), "{}", crate::testing::log_lines());
    }
}
