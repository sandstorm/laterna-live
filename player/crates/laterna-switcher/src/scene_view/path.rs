//! A clip's camera path and its shot camera, from its look: what the 3D view draws.

use laterna_algo_camera::{Camera, NAMES};
use laterna_core::show::state::Values;
use laterna_core::show::timeline::{Clip, Timeline};
use laterna_source::{Param, ParamValue};

use super::overlay::Path;

/// Points of the path per second of the clip, and at most this many: a smooth line at the 3D view's size.
const PER_SECOND: f64 = 24.0;
const MOST: usize = 600;

/// The camera of `values` (None: one of its eight is not a number there).
pub fn camera_of(values: &Values) -> Option<Camera> {
    Camera::from_values(|name| match values.get(name) {
        Some(ParamValue::Float(v)) => Some(*v),
        _ => None,
    })
}

/// Where the camera of `clip` is over its length, and its keys (`selected`: the one that many seconds after the clip's start).
pub fn path(timeline: &Timeline, clip: &Clip, params: &[Param], selected: Option<f64>) -> Path {
    let at = |time: f64| camera_of(&timeline.look(clip, params, time).values).map(|camera| camera.pos);
    let steps = ((clip.length * PER_SECOND) as usize).clamp(1, MOST);
    let points = (0..=steps).filter_map(|k| at(clip.start + clip.length * k as f64 / steps as f64)).collect();
    let times = clip.keyframes.get(NAMES[0]).map(|keys| keys.0.iter().map(|key| key.at).collect::<Vec<_>>()).unwrap_or_default();
    let keys = times.iter().filter_map(|&key| Some((at(clip.start + key)?, selected.is_some_and(|s| (s - key).abs() < 1e-6)))).collect();
    Path { points, keys }
}

#[cfg(test)]
mod tests {
    use super::*;
    use laterna_core::show::timeline::{Ease, Keyframe, Keyframes};
    use laterna_source::ParamKind;

    fn params() -> Vec<Param> {
        NAMES.iter().map(|name| Param { name: name.to_string(), label: name.to_string(), kind: ParamKind::Float { min: None, max: None }, default: ParamValue::Float(1.0) }).collect()
    }

    #[test]
    fn the_path_runs_through_the_keys_and_the_selected_one_is_marked() {
        let mut clip: Clip = serde_json::from_value(serde_json::json!({ "id": 1, "start": 10.0, "length": 4.0, "scene": "g/s" })).unwrap();
        let keys = |a: f64, b: f64| Keyframes(vec![Keyframe { at: 1.0, value: ParamValue::Float(a), ease: Ease::Smooth }, Keyframe { at: 3.0, value: ParamValue::Float(b), ease: Ease::Smooth }]);
        clip.keyframes.insert("camPosX".into(), keys(-2.0, 2.0));
        let timeline = Timeline::default();
        let path = path(&timeline, &clip, &params(), Some(3.0));
        assert_eq!(path.points.len(), 97);
        assert_eq!((path.points[0][0], path.points[96][0]), (-2.0, 2.0));
        assert_eq!(path.keys, vec![([-2.0, 1.0, 1.0], false), ([2.0, 1.0, 1.0], true)]);
    }
}
