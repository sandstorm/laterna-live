//! The controls' tests: values reach running and new copies and are kept; presets, reset, randomize.

use laterna_show_types::ids::PresetSlot;
use laterna_show_timeline::TrackTarget;
use laterna_core::api::command::BeatCommand;
use laterna_show_types::controls::Animation;
use laterna_core::show::state::{SettingsCommand, SoundSettings};
use laterna_source::ParamValue;
use serde_json::{json, Value};

use crate::source::registry::SourceRequest;
use crate::source::{AUDIO, SourceThread, Status};
use crate::testing::{read_pixel, test_show};

/// Controls of a scene: a value set reaches a running copy and a new one, is saved; presets, reset,
/// randomize within the ranges.
#[test]
fn controls_values_presets() {
    let _gl = laterna_base_gl::TEST_LOCK.lock();
    let show = test_show();
    let store = &show.store;
    let controls = &show.controls;
    let e = show.catalog.find(&"video/02-glow".into()).unwrap();
    assert_eq!(controls.param_defs(&"video/02-glow".into()).iter().map(|p| p.name.as_str()).collect::<Vec<_>>()[..1], [AUDIO], "first, for every patch");
    assert_eq!(controls.own_params(&"video/02-glow".into()).len(), 3, "read from the file before it runs");

    let gl = laterna_base_gl::OffscreenGlContext::new(8, 8).unwrap();
    let red = |s: &SourceThread| {
        let t = std::time::Instant::now();
        for n in 1.. {
            s.tick(crate::clock::Tick::frame(n, crate::clock::FrameRate::per_second(50)), Default::default());
            std::thread::sleep(std::time::Duration::from_millis(30));
            if s.status() == Status::Ready {
                let px = read_pixel(&gl, s, 0, (4, 4));
                if px[0] > 0 || t.elapsed().as_secs() > 5 {
                    return px[0];
                }
            } else if t.elapsed().as_secs() > 5 {
                return 0;
            }
        }
        unreachable!()
    };
    let a = show.sources.source(SourceRequest { target: TrackTarget { me: "A".into(), dsk: None }, scene: &e, size: (8, 8), scale: Default::default(), fresh: false, held: false, own: false }, gl.share_group()).unwrap();
    controls.set_param(&"video/02-glow".into(), &"level".into(), ParamValue::Float(1.0));
    assert_eq!(red(&a), 255, "live on the running copy");
    let b = show.sources.source(SourceRequest { target: TrackTarget { me: "A".into(), dsk: None }, scene: &e, size: (8, 8), scale: Default::default(), fresh: true, held: false, own: false }, gl.share_group()).unwrap();
    assert_eq!(red(&b), 255, "a new copy starts with it");
    drop((a, b));

    controls.store_preset(&"video/02-glow".into(), PresetSlot(3));
    assert_eq!(show.state.presets(&"video/02-glow".into()), std::array::from_fn(|k| k == 2));
    controls.reset(&"video/02-glow".into());
    assert!(show.state.values(&"video/02-glow".into()).is_empty());
    controls.recall_preset(&"video/02-glow".into(), PresetSlot(3));
    assert_eq!(show.state.values(&"video/02-glow".into())["level"], ParamValue::Float(1.0));
    assert_eq!(show.state.values(&"video/02-glow".into())["on"], ParamValue::Bool(true), "a preset holds every value");

    // a value that follows the beat: on a running copy and a new one, kept by presets, fixed again with null
    let animation = |v: Value| serde_json::from_value::<Animation>(v).unwrap();
    let up = animation(json!({"mode": "audio", "band": "all", "from": 0.5, "to": 1.0}));
    controls.set_animation(&"video/02-glow".into(), &"level".into(), Some(up));
    controls.set_animation(&"video/02-glow".into(), &"tint".into(), Some(up));
    assert!(show.state.animations(&"video/02-glow".into()).get("tint").is_none(), "a colour does not follow numbers");
    let c = show.sources.source(SourceRequest { target: TrackTarget { me: "A".into(), dsk: None }, scene: &e, size: (8, 8), scale: Default::default(), fresh: true, held: false, own: false }, gl.share_group()).unwrap();
    assert!((127..=128).contains(&red(&c)), "silence: where it starts");
    assert_eq!(controls.animation_values(&"video/02-glow".into(), None)["level"], ParamValue::Float(0.5));
    drop(c);
    controls.store_preset(&"video/02-glow".into(), PresetSlot(4));
    controls.recall_preset(&"video/02-glow".into(), PresetSlot(3));
    assert!(show.state.animations(&"video/02-glow".into()).is_empty(), "stored before it was animated");
    controls.recall_preset(&"video/02-glow".into(), PresetSlot(4));
    assert_eq!(show.state.animations(&"video/02-glow".into())["level"], up);
    controls.beat(BeatCommand::Sound(SoundSettings { attack: Some(0.5), ..Default::default() }));
    show.state.command(SettingsCommand::SetArrangement { arrangement: laterna_core::show::state::Arrangement::parse(&json!({"order": [], "buttons": {}})).unwrap() }).unwrap();
    assert_eq!(show.state.to_json()["beat"]["attack"], json!(0.5));
    assert_eq!(show.state.animations(&"video/02-glow".into())["level"], up, "an arrangement from the page keeps it");
    controls.set_animation(&"video/02-glow".into(), &"level".into(), None);
    assert!(show.state.animations(&"video/02-glow".into()).is_empty());
    // the button over the fader: fixed, beat, sound, fixed; each as it was last
    let next = |n: &str| {
        controls.cycle_animation(&"video/02-glow".into(), &n.into());
        show.state.animations(&"video/02-glow".into()).get(n).copied()
    };
    assert_eq!(serde_json::to_value(next("level").unwrap()).unwrap()["curve"], "sine", "never followed the beat: a first choice");
    let beat = animation(json!({"mode": "beat", "curve": "up", "beats": 2, "from": 0.2, "to": 0.4}));
    controls.set_animation(&"video/02-glow".into(), &"level".into(), Some(beat));
    assert_eq!(next("level"), Some(up), "the sound as it was set");
    assert_eq!(next("level"), None);
    assert_eq!(next("level"), Some(beat));
    next("level");
    next("level");
    assert_eq!(serde_json::to_value(next("tint").unwrap()).unwrap()["curve"], "randomColor");
    let a = serde_json::to_value(next("tint").unwrap()).unwrap();
    assert_eq!((&a["mode"], &a["band"], &a["each"]), (&json!("audio"), &json!("bass"), &json!("randomColor")));
    assert_eq!(next("tint"), None);
    // a colour's fader: blue is two thirds around, the top is white, the bottom black
    assert!((controls.hues(&"video/02-glow".into(), None)["tint"] - (0.1 + 0.8 * 2.0 / 3.0)).abs() < 1e-9);
    controls.set_hue(&"video/02-glow".into(), &"tint".into(), 1.0);
    assert_eq!(show.state.values(&"video/02-glow".into())["tint"], ParamValue::Color([1.0, 1.0, 1.0, 0.5]));
    controls.set_hue(&"video/02-glow".into(), &"tint".into(), 0.0);
    assert_eq!(show.state.values(&"video/02-glow".into())["tint"], ParamValue::Color([0.0, 0.0, 0.0, 0.5]));
    controls.set_hue(&"video/02-glow".into(), &"tint".into(), 0.97);
    assert_eq!(controls.hues(&"video/02-glow".into(), None)["tint"], 0.97, "where it was put");

    controls.randomize(&"video/02-glow".into());
    let v = show.state.values(&"video/02-glow".into());
    let level = v["level"].as_f64().unwrap();
    assert!((0.0..=1.0).contains(&level));
    assert_eq!(v["tint"].as_color().unwrap()[3], 0.5, "alpha kept");
    assert_eq!(v["on"], ParamValue::Bool(true), "bools stay");
    // a pinned value stays as it is
    controls.pin(&"video/02-glow".into(), &"tint".into(), true);
    let tint = v["tint"].clone();
    for _ in 0..5 {
        controls.randomize(&"video/02-glow".into());
        assert_eq!(show.state.values(&"video/02-glow".into())["tint"], tint, "pinned");
    }
    controls.pin(&"video/02-glow".into(), &"tint".into(), false);
    controls.randomize(&"video/02-glow".into());
    assert_ne!(show.state.values(&"video/02-glow".into())["tint"], tint, "not pinned any more");

    // kept in the state (the store writes it); a new arrangement keeps them
    show.state.command(SettingsCommand::SetArrangement { arrangement: laterna_core::show::state::Arrangement::parse(&json!({"order": [], "buttons": {}})).unwrap() }).unwrap();
    controls.set_param(&"video/02-glow".into(), &"level".into(), ParamValue::Float(0.25));
    controls.set_param(&"video/02-glow".into(), &"level".into(), ParamValue::Bool(true));
    assert_eq!(store.saved().controls(&"video/02-glow".into()).values()["level"], ParamValue::Float(0.25), "a bool for a number: refused");
    assert!(store.saved().controls(&"video/02-glow".into()).filled_slots()[2]);
}
