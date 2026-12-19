mod legacy;

use std::sync::Arc;
use std::time::{Duration, Instant};

use laterna_algo_frametime::{Cost, Rate, TimeWindowStats, Times, STAGES};
use laterna_core::api::command::{ControllerView, FaderView};
use laterna_core::api::snapshot::{BeatPage, KeyLayerView, MeSnapshot, MeView, OutputWindow, OutputsView, Param, ParamKind, ParamValue, SceneInfo, Snapshot, SoundInput};
use laterna_core::api::wizard::{CardPicture, SetupView, WizardEnd, WizardItem, WizardQuestion, WizardScreen, WizardStep};
use laterna_core::show::catalog::Scene;
use laterna_core::show::config::Group;
use laterna_core::show::route::Route;
use laterna_core::show::state::{BeatSettings, Follow, Role, ShowState, Values};
use serde_json::{json, Value};

use super::health::{health, timing};
use super::*;
use crate::images::ImageLibrary;

fn scene(id: &str) -> Scene {
    Scene { id: id.into(), name: id.rsplit('/').next().unwrap().into(), group: 0, file: Default::default() }
}

fn param(name: &str, kind: ParamKind, default: ParamValue) -> Param {
    Param { name: name.into(), label: name.to_uppercase(), kind, default }
}

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// A show with something in every field the UI reads: two MEs (one with keys, a failed output, frame timing and
/// drops), scenes with controls, values, follows and presets, a controller, the beat, the routing, the DeckLink setup.
fn busy_show() -> Snapshot {
    let route = |v| Route::parse(&v, None).unwrap();
    let mut drops = laterna_algo_frametime::Drops::default();
    drops.add(Instant::now() - Duration::from_secs(3), 2, "a took 30 ms".into());
    let window = TimeWindowStats { fps: 49.5, late: 1, longest: ms(31), mean: Times([ms(1); STAGES]), worst: Times([ms(3); STAGES]), gpu: [Some(ms(2)); STAGES] };
    let led = MeView {
        pgm: Some(("led/a b".into(), ms(3))),
        pvw: Some(("led/c".into(), ms(1), true)),
        mix: Some(0.25),
        rate: 1.0,
        ftb: 0.5,
        ftb_on: true,
        brightness: 0.8,
        automix: 8,
        timing: Some(window),
        target_fps: Rate::per_second(50),
        wrong_hz: Some(60.0),
        fps: 49.9,
        loading: vec!["led/c".into()],
        drops,
        pace: ms(20),
        uneven_hz: Some(59.94),
        warnings: vec!["led/x crashed".into()],
        down: vec![(route(json!({"decklink": "0:1080p50:fill", "me": "LED", "trim": 0.5})), "busy".into())],
        retry_in: 3,
        keys: vec![KeyLayerView { src: Some("lt/x".into()), on: true, level: 0.5, tie: true, rate: 0.75 }, KeyLayerView::default()],
        ..Default::default()
    };
    let stage = MeView { error: Some("stopped".into()), target_fps: Rate::new(60000, 1001), ..Default::default() };
    let up = Follow::from_json(&json!({"mode": "beat", "curve": "sine", "beats": 4, "from": [0, 0, 0, 1], "to": [1, 0.5, 0, 1]})).unwrap();
    let state = ShowState::default()
        .with_role("lt/x", Role::Key)
        .with_value("led/a b", "speed", ParamValue::Float(0.5))
        .with_value("led/a b", "tint", ParamValue::Color([1.0, 0.5, 0.0, 1.0]))
        .with_follows("led/a b", [("tint".to_string(), up)].into())
        .with_preset("led/a b", 3, Values::from([("speed".to_string(), ParamValue::Float(1.0))]))
        .with_sel(Some("led/a b".into()))
        .with_brightness("LED", 0.8);
    let params = vec![
        param("speed", ParamKind::Float { min: Some(0.0), max: Some(4.0) }, ParamValue::Float(1.0)),
        param("tint", ParamKind::Color, ParamValue::Color([1.0; 4])),
        param("mode", ParamKind::Choice { values: vec![0.0, 1.0], labels: vec!["a".into(), "b".into()] }, ParamValue::Float(0.0)),
        param("at", ParamKind::Point { min: None, max: Some([1.0, 1.0]) }, ParamValue::Point([0.5, 0.5])),
        param("logo", ParamKind::Image, ParamValue::Text("a.png".into())),
        param("go", ParamKind::Event, ParamValue::Bool(false)),
    ];
    let cost = Cost { mean: ms(5), cpu: ms(2), max: ms(9), turn: ms(1), fps: 50.0, gpu: Some(ms(1)) };
    let info = vec![
        SceneInfo { kind: "cables", params, params_known: true, follow_values: Values::from([("tint".to_string(), ParamValue::Color([0.5; 4]))]), hues: [("tint".to_string(), 0.25)].into(), cost: Some((cost, true)), ..Default::default() },
        SceneInfo { kind: "isf", restart: true, note: Some("failed".into()), cost: Some((Cost { gpu: None, ..cost }, false)), ..Default::default() },
        SceneInfo { kind: "shadertoy", ..Default::default() },
    ];
    let question = WizardQuestion::Pick(WizardScreen {
        step: "1 of 2".into(),
        text: vec!["a".into()],
        notes: vec![],
        pic: Some(CardPicture { labels: vec!["1".into(), "2".into()], below: vec!["".into(), "fill".into()], clock: true, current: Some(0) }),
        prompt: "which?".into(),
        items: vec![WizardItem { label: "x".into(), hint: "".into(), disabled: Some("no".into()) }],
        initial: 0,
        arrows: true,
    });
    let setup = SetupView { running: true, off_air: true, step: Some(WizardStep { n: 7, question }), ended: Some(WizardEnd { ok: false, text: "cancelled".into() }) };
    let beat = BeatPage { settings: BeatSettings::default(), bpm: Some(128.0), beat: Some(3.5), auto: true, confidence: 0.75, levels: [0.1, 0.2, 0.3, 0.4], devices: vec![SoundInput { name: "Mic".into(), channels: 2 }], error: None, silent: false };
    Snapshot {
        mes: vec![
            MeSnapshot { name: "LED".into(), size: (768, 256), view: Arc::new(led), bank: 2, window: Some(OutputWindow { open: true, has: true, display: Some(1) }) },
            MeSnapshot { name: "STAGE".into(), size: (1920, 1080), view: Arc::new(stage), bank: 0, window: None },
        ],
        active: 1,
        scenes: Arc::new(vec![scene("led/a b"), scene("lt/x"), scene("led/c")]),
        groups: vec![Group { name: "LED".into(), folder: "led".into(), restart: None }, Group { name: "LT".into(), folder: "lt".into(), restart: Some(true) }],
        info,
        state: Arc::new(state),
        beat: laterna_core::api::snapshot::BeatView { page: beat, ..Default::default() },
        log: vec!["one".into(), "two".into()],
        reload_on_air: true,
        on_top: true,
        multiview: true,
        outputs: OutputsView {
            routes: vec![route(json!({"syphon": "wall", "me": "LED", "feed": "clean"})), route(json!({"window": true, "me": "LED", "on": false}))],
            displays: vec!["Built-in".into(), "LG".into()],
            fps: Rate::new(60000, 1001),
            show_mes: Some(json!({"fps": 50, "mes": [{"name": "LED", "keys": 2, "fps": null}, {"name": "STAGE", "keys": null, "fps": "60000/1001"}]})),
            setup: Some(setup),
        },
        controller: ControllerView { device: Some("APC".into()), me: "LED".into(), bank: 1, sel: Some("led/a b".into()), faders: vec![FaderView { label: "speed".into(), value: 0.5, hw: Some(0.25), caught: false }] },
        ..Default::default()
    }
}

/// `v` without what changes between two calls (the seconds since the last drop).
fn steady(mut v: Value) -> Value {
    for me in v["mes"].as_array_mut().into_iter().flatten() {
        me["health"]["lastDrop"] = Value::Null;
    }
    v
}

#[test]
fn the_same_json_as_before() {
    let images = ImageLibrary::new(std::env::temp_dir().join("cn-no-such-show"));
    for editor in [true, false] {
        let x = Extra { editor, images: &images, build: "b" };
        for s in [busy_show(), Snapshot::default()] {
            let typed = serde_json::to_value(state(&s, &x)).unwrap();
            assert_eq!(steady(typed), steady(legacy::state(&s, &x)));
        }
    }
    let devices = || vec![("0".to_string(), "DeckLink Duo".to_string(), vec!["1080p50".to_string()])];
    for s in [busy_show(), Snapshot { multiview: true, ..Default::default() }, Snapshot::default()] {
        let typed = outputs(&s, devices().into_iter().map(|(id, name, modes)| Device { id, name, modes }).collect(), true, true, 7);
        assert_eq!(serde_json::to_value(typed).unwrap(), legacy::outputs(&s, devices(), true, true, 7));
        assert_eq!(serde_json::to_value(wizard(&s, None)).unwrap(), legacy::wizard(&s));
    }
    let mut with_error = legacy::wizard(&busy_show());
    with_error["error"] = json!("no");
    assert_eq!(serde_json::to_value(wizard(&busy_show(), Some("no".into()))).unwrap(), with_error);
}

#[test]
fn state_lists_mes_and_tally() {
    let images = ImageLibrary::new(std::env::temp_dir().join("cn-no-such-show"));
    let x = Extra { editor: true, images: &images, build: "b" };
    let v = serde_json::to_value(state(&busy_show(), &x)).unwrap();
    assert_eq!(v["mes"][0]["pgm"]["name"], "led/a b");
    assert_eq!(v["entries"][0]["edit"], "/edit/led/a%20b");
    assert_eq!(v["entries"][1]["edit"], Value::Null, "only cables has the editor");
    assert_eq!((&v["entries"][0]["role"], &v["entries"][1]["role"]), (&json!("background"), &json!("key")), "as stored");
    assert_eq!(v["entries"][1]["restart"], true);
    assert_eq!(v["entries"][0]["presets"][2], true);
    assert_eq!(v["mes"][0]["size"], json!([768, 256]));
    assert_eq!(v["controller"]["bank"], 2, "counted from 1");
    assert_eq!(serde_json::to_value(state(&Snapshot::default(), &x)).unwrap()["entries"], json!([]));
    let t = timing(&TimeWindowStats { fps: 50.0, mean: Times([ms(1); STAGES]), ..Default::default() }, Rate::per_second(50));
    assert_eq!((t.period_ms, t.work, t.stages[0].name.as_str()), (20.0, 6.0, "clock"), "waiting (clock, display, pace) left out");
}

#[test]
fn health_of_the_scene_on_air() {
    let w = TimeWindowStats { fps: 50.0, mean: Times([ms(1); STAGES]), ..Default::default() };
    let mut v = MeView { pace: ms(20), timing: Some(w), ..Default::default() };
    let cost = Cost { mean: ms(5), gpu: Some(ms(1)), ..Default::default() };
    let h = health(&v, Some(cost), 0.0, 0.5);
    assert_eq!((h.smooth, h.dropped, h.headroom, h.limit.as_deref()), (true, 0, Some(0.5), Some("GPU")));
    assert_eq!(h.load.unwrap().patch, 0.25);
    assert_eq!(health(&v, None, 0.0, 0.5).headroom, None, "nothing on air");
    v.drops.add(Instant::now(), 2, "a took 30 ms".into());
    let h = health(&v, Some(cost), 0.0, 0.5);
    assert_eq!((h.smooth, h.dropped, h.cause.as_deref()), (false, 2, Some("a took 30 ms")));
}
