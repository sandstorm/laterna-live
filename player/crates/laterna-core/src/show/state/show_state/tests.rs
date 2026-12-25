use super::*;
use laterna_show_types::ids::PresetSlot;
use laterna_show_mixing::{Brightness, OnAir};
use crate::show::config::Group;
use crate::show::catalog::Scene;
use crate::show::settings::{AutoRestart, AutomixPicks};
use laterna_show_types::controls::{Animations, Values};
use crate::show::state::{FrameRateCap, Row};
use laterna_source::ParamValue;
use serde_json::json;

#[test]
fn round_trip_keeps_everything() {
    let beat = json!({"mode": "beat", "curve": "sine", "beats": 4.0, "from": 0.0, "to": 1.0, "soft": false});
    let audio = json!({"mode": "audio", "band": "bass", "each": "level", "from": 1.0, "to": 0.0, "soft": true});
    let v = json!({"version": 4,
        "arrangement": {"order": ["g/a"], "buttons": {"*": {"pvw": {"g/a": false}}}, "banks": {"LED": {"cols": 8, "slots": [["g/a", null]]}}},
        "scenes": {"g/a": {"role": "key", "name": "Opener", "autoRestart": true, "automix": false, "frameRateCap": {"fps": 2.0, "blend": false}, "renderScale": {"div": 2, "dither": true}}},
        "controls": {"g/a": {"values": {"level": 0.5, "tint": [1.0, 0.5, 0.0, 1.0]}, "animations": {"level": beat}, "lastAnimations": {"level": {"audio": audio}},
            "presets": {"3": {"values": {"level": 1.0}}}}},
        "onAir": {"LED": {"program": "g/a", "preview": null, "brightness": 0.5}},
        "selected": "g/a", "beat": {"input": "x", "channels": "1,2", "autoLevel": false, "level": 6.0, "attack": 0.5, "release": 0.25},
        "sound": {"outputs": [{"id": 3, "name": "Click", "device": "Fireface", "channel": 5, "level": -3.0, "role": "monitor"}], "delay": 40.0},
        "timelinePositions": {"g/evening": 61.5}, "songFolders": ["/music/set"],
        "music": {"songs": [{"id": 4, "file": "set/a.mp3"}], "current": 4, "position": 12.5, "volume": 0.5, "afterSong": "stop", "matchLoudness": false, "folder": "/music/set", "outputs": [3]}});
    let s = ShowState::from_json(&v).unwrap();
    assert_eq!(s.to_json(), v, "written as read");
    assert_eq!(ShowState::from_json(&s.to_json()).unwrap(), s);
    assert_eq!(s.on_air(&"LED".into()).on_air(), Some(OnAir { program: Some("g/a".into()), preview: None }));
    let controls = s.controls(&"g/a".into());
    assert_eq!(controls.preset(PresetSlot(3)).map(|p| (p.values.clone(), p.animations.clone())), Some((Values::from([("level".into(), ParamValue::Float(1.0))]), Animations::new())));
    assert_eq!(controls.values()["tint"], ParamValue::Color([1.0, 0.5, 0.0, 1.0]));
    assert_eq!(controls.animations()["level"].mode(), "beat");
    assert_eq!(s.look(&"g/a".into()).role, Role::Key);
}

#[test]
fn another_version_is_not_read() {
    assert!(ShowState::from_json(&json!({"version": 3, "order": []})).unwrap_err().contains("version 3"));
    assert!(ShowState::from_json(&json!({})).is_err());
}

#[test]
fn what_makes_no_sense_is_left_out() {
    let s = ShowState::from_json(&json!({"version": 4, "scenes": {"x": {"frameRateCap": {"fps": 2}}, "y": {"frameRateCap": {"fps": 0}}},
        "onAir": {"A": {"brightness": 3.0}}, "beat": {"attack": 99}, "timelinePositions": {"x": -4, "y": 2}, "future": 1})).unwrap();
    assert_eq!(s.scenes.keys().map(SceneId::as_str).collect::<Vec<_>>(), ["x"], "a default look is not kept");
    assert_eq!(s.look(&"x".into()).frame_rate_cap, Some(FrameRateCap { fps: 2.0, blend: true }), "crossfade by default");
    assert_eq!((s.on_air(&"A".into()).brightness, s.on_air(&"B".into()).brightness), (Brightness::FULL, Brightness::FULL));
    assert_eq!(s.beat.as_ref().unwrap().attack, 5.0);
    assert_eq!(s.timeline_positions(), &BTreeMap::from([("y".into(), 2.0)]), "none before the start");
    assert!(s.to_json().get("future").is_none(), "a key not known is left out");
    assert!(ShowState::from_json(&json!({"version": 4, "scenes": {"x": {"autoRestart": 1}}})).is_err(), "a wrong type is an error");
}

/// Automix may pick a scene unless its settings say not to.
#[test]
fn automix_leaves_out_what_is_set_so() {
    let set = |state: ShowState, id: &str, picks| state.with_look(&id.into(), SceneLook { automix: Some(AutomixPicks(picks)), ..Default::default() }.cleaned());
    let s = set(set(ShowState::default(), "g/off", false), "g/on", true);
    let f = s.per_frame(AutoRestart(false));
    assert_eq!((f.automix(&"g/a".into()), f.automix(&"g/off".into()), f.automix(&"g/on".into())), (AutomixPicks(true), AutomixPicks(false), AutomixPicks(true)));
    assert_eq!(s.to_json()["scenes"], json!({"g/off": {"role": "background", "automix": false}}), "as usual: not kept");
}

#[test]
fn parts_change_on_their_own() {
    let s = ShowState::default().with_controls(&"x".into(), |c| c.with_value(&"level".into(), ParamValue::Float(1.0))).with_on_air(&"LED".into(), |m| m.with_brightness(Brightness::new(0.4217)));
    let s = s.with_arrangement(Arrangement::parse(&json!({"order": ["x"]})).unwrap());
    assert_eq!(s.arrangement().order, [SceneId::from("x")]);
    assert_eq!((s.controls(&"x".into()).values()["level"].clone(), s.on_air(&"LED".into()).brightness), (ParamValue::Float(1.0), Brightness::new(0.422)), "the rest stays");
    let before = s.clone().with_selected(Some("x".into()));
    let after = before.clone().with_controls(&"x".into(), |c| c.with_values(Values::new())).with_selected(None);
    assert_eq!((before.controls(&"x".into()).values().len(), before.selected()), (1, Some(&"x".into())), "the old one is as it was");
    assert!(after.controls.is_empty() && after.selected().is_none(), "nothing set: not kept");
    let on = after.with_on_air(&"A".into(), |m| m.with_on_air(OnAir { program: None, preview: Some("x".into()) })).without_on_air();
    assert_eq!((on.on_air(&"A".into()).on_air(), on.on_air(&"LED".into()).brightness), (None, Brightness::new(0.422)), "--fresh keeps the brightness");
}

#[test]
fn mes_renamed_crosswise() {
    let s = ShowState::default().with_on_air(&"A".into(), |m| m.with_on_air(OnAir { program: Some("x".into()), preview: None })).with_on_air(&"B".into(), |m| m.with_brightness(Brightness::new(0.5)));
    let s = s.with_mes_renamed(&[("A".into(), "B".into()), ("B".into(), "A".into())]);
    assert_eq!((s.on_air(&"A".into()).on_air(), s.on_air(&"B".into()).on_air()), (None, Some(OnAir { program: Some("x".into()), preview: None })));
    assert_eq!(s.on_air(&"A".into()).brightness, Brightness::new(0.5));
}

#[test]
fn restart_and_visibility() {
    let scene = |id: &str, group| Scene { id: id.into(), name: id.rsplit('/').next().unwrap().into(), group, file: Default::default() };
    let groups = [Group { name: "bg".into(), folder: "bg".into(), auto_restart: None }, Group { name: "lt".into(), folder: "lt".into(), auto_restart: Some(AutoRestart(true)) }];
    let s = ShowState::default().with_look(&"bg/a".into(), SceneLook { auto_restart: Some(AutoRestart(true)), ..Default::default() });
    let f = s.per_frame(AutoRestart(false));
    assert!(f.auto_restart(&scene("bg/a", 0), &groups).0, "set for it");
    assert!(!f.auto_restart(&scene("bg/b", 0), &groups).0);
    assert!(!f.auto_restart(&scene("bg/lt-x", 0), &groups).0, "no name rule: a background");
    let s = s.with_look(&"bg/k".into(), SceneLook::default().with_role(Role::Key));
    let f = s.per_frame(AutoRestart(false));
    assert!(f.auto_restart(&scene("bg/k", 0), &groups).0, "a key");
    assert!(f.auto_restart(&scene("lt/y", 1), &groups).0, "its group restarts");
    assert!(s.per_frame(AutoRestart(true)).auto_restart(&scene("bg/b", 0), &groups).0, "--auto-restart");
    assert!(!f.usually_restarts(&scene("bg/a", 0), &groups).0, "whatever is set for it");
    let s = s.with_arrangement(Arrangement::parse(&json!({"buttons": {"*": {"pvw": {"bg/a": false}}}})).unwrap());
    assert!(!s.visible(&"LED".into(), Row::Pgm, &"bg/a".into()), "PGM follows PVW, \"*\" for all");
    assert!(s.visible(&"LED".into(), Row::Pvw, &"bg/b".into()) && !s.visible(&"LED".into(), Row::Dsk(laterna_show_types::ids::DskId(0)), &"bg/b".into()), "a background");
    assert!(!s.visible(&"LED".into(), Row::Pvw, &"bg/k".into()) && s.visible(&"LED".into(), Row::Dsk(laterna_show_types::ids::DskId(7)), &"bg/k".into()), "a key");
    assert!(s.with_look(&"bg/k".into(), SceneLook::default()).scenes.get("bg/k").is_none(), "a background with nothing set is not stored");
}
