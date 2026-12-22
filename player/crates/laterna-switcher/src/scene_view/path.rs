//! A clip's camera path and its shot camera, from its look: what the 3D view draws.

use laterna_algo_camera::{Camera, CameraNames};
use laterna_core::show::state::Values;
use laterna_core::show::timeline::{Clip, Timeline};
use laterna_source::{Param, ParamValue};

use super::overlay::Path;

/// Points of the path per second of the clip, and at most this many: a smooth line at the 3D view's size.
const PER_SECOND: f64 = 24.0;
const MOST: usize = 600;
/// Keyframes of the camera's values this close (seconds) are one camera key (as on the page: camera-keys.ts).
const ONE_KEY: f64 = 0.03;

/// The camera of `values` (None: one of its eight is not a number there).
pub fn camera_of(names: &CameraNames, values: &Values) -> Option<Camera> {
    names.camera(|name| match values.get(name) {
        Some(ParamValue::Float(v)) => Some(*v),
        _ => None,
    })
}

/// Where the camera of `clip` is over its length, and its keys (`selected`: the one that many seconds after the clip's start).
pub fn path(timeline: &Timeline, clip: &Clip, params: &[Param], names: &CameraNames, selected: Option<f64>) -> Path {
    let at = |time: f64| camera_of(names, &timeline.look(clip, params, time).values).map(|camera| camera.pos);
    let steps = ((clip.length * PER_SECOND) as usize).clamp(1, MOST);
    let points = (0..=steps).filter_map(|k| at(clip.start + clip.length * k as f64 / steps as f64)).collect();
    let times = key_times(clip, names);
    let keys = times.iter().filter_map(|&key| Some((at(clip.start + key)?, selected.is_some_and(|s| (s - key).abs() < 1e-6)))).collect();
    Path { points, keys }
}

/// The moments (seconds after the clip's start) of its camera keys: any of the eight keyed there, inside the clip.
fn key_times(clip: &Clip, names: &CameraNames) -> Vec<f64> {
    let mut all: Vec<f64> = names.0.iter().filter_map(|name| clip.keyframes.get(name)).flat_map(|keys| keys.0.iter().map(|key| key.at)).filter(|at| (-0.01..=clip.length + 0.01).contains(at)).collect();
    all.sort_by(f64::total_cmp);
    let mut times: Vec<f64> = vec![];
    for at in all {
        if times.last().is_none_or(|last| at - last >= ONE_KEY) {
            times.push(at);
        }
    }
    times
}

#[cfg(test)]
mod tests {
    use super::*;
    use laterna_core::show::timeline::{Ease, Keyframe, Keyframes};
    use laterna_source::ParamKind;

    fn params() -> Vec<Param> {
        laterna_algo_camera::NAMES.iter().map(|name| format!("shader/{}", name)).map(|name| Param { name: name.clone(), label: name, kind: ParamKind::Float { min: None, max: None }, default: ParamValue::Float(1.0) }).collect()
    }

    #[test]
    fn the_path_runs_through_the_keys_and_the_selected_one_is_marked() {
        let mut clip: Clip = serde_json::from_value(serde_json::json!({ "id": 1, "start": 10.0, "length": 4.0, "scene": "g/s" })).unwrap();
        let keys = |a: f64, b: f64| Keyframes(vec![Keyframe { at: 1.0, value: ParamValue::Float(a), ease: Ease::Smooth }, Keyframe { at: 3.0, value: ParamValue::Float(b), ease: Ease::Smooth }]);
        clip.keyframes.insert("shader/camPosX".into(), keys(-2.0, 2.0));
        let timeline = Timeline::default();
        let params = params();
        let names = CameraNames::of(params.iter().map(|param| param.name.as_str())).unwrap();
        let path = path(&timeline, &clip, &params, &names, Some(3.0));
        assert_eq!(path.points.len(), 97);
        assert_eq!((path.points[0][0], path.points[96][0]), (-2.0, 2.0));
        assert_eq!(path.keys, vec![([-2.0, 1.0, 1.0], false), ([2.0, 1.0, 1.0], true)]);
    }
}
