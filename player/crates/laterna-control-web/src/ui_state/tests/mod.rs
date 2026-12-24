use std::sync::Arc;
use std::time::{Duration, Instant};

use laterna_algo_frametime::{Cost, FrameRate, STAGES, TimeWindowStats, Times};
use laterna_core::show::show_seconds::ShowSeconds;
use laterna_core::show::ids::SceneId;
use laterna_core::api::command::{FaderView, ControllerView};
use laterna_core::show::ids::{BankId, MeId, PresetSlot};
use laterna_core::api::me_view::{DisplayFit, DskView, FadeToBlack, Fit, MeView, OnPreview, OnProgram, RetryIn};
use laterna_core::api::snapshot::{BeatPage, MeSnapshot, MultiviewView, OutputsView, Param, ParamKind, ParamValue, SceneInfo, Snapshot, SoundInput};
use laterna_core::api::wizard::{CardPicture, WizardEnd, WizardItem, WizardQuestion, WizardScreen, WizardStep, WizardView};
use laterna_core::ports::SourceKind;
use laterna_core::show::automix::{Automix, Take};
use laterna_core::show::brightness::Brightness;
use laterna_core::show::catalog::Scene;
use laterna_core::show::config::Group;
use laterna_core::show::route::Route;
use laterna_core::show::settings::{AutoRestart, EditorReload, ShowMode, TransitionRate, WindowMode};
use laterna_core::show::state::{Animation, BeatSettings, Role, SceneControls, SceneLook, ShowState, Values};
use serde_json::{Value, json};

mod show_setup;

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
/// drops), scenes with controls, values, animations and presets, a controller, the beat, the routing, the DeckLink setup.
fn busy_show() -> Snapshot {
    let route = |v| serde_json::from_value::<Route>(v).unwrap();
    let mut drops = laterna_algo_frametime::Drops::default();
    drops.add(Instant::now() - Duration::from_secs(3), 2, "a took 30 ms".into());
    let window = TimeWindowStats { fps: 49.5, late: 1, longest: ms(31), mean: Times([ms(1); STAGES]), worst: Times([ms(3); STAGES]), gpu: [Some(ms(2)); STAGES] };
    let led = MeView {
        program: Some(OnProgram { scene: "led/a b".into(), render_time: ms(3) }),
        preview: Some(OnPreview { scene: "led/c".into(), render_time: ms(1), held: true }),
        transition_position: Some(0.25),
        transition_rate: TransitionRate::from_secs(1.0),
        fade_to_black: FadeToBlack { level: 0.5, on: true, rate: TransitionRate::from_secs(1.0) },
        brightness: Brightness::new(0.8),
        automix: Some(Automix { gap: "8".parse().unwrap(), take: Take::Auto }),
        timing: Some(window),
        frame_rate: FrameRate::per_second(50),
        display_fit: Some(DisplayFit { hz: 59.94, fit: Fit::Uneven }),
        measured_fps: 49.9,
        loading: vec!["led/c".into()],
        drops,
        pace: ms(20),
        warnings: vec!["led/x crashed".into()],
        down: vec![(route(json!({"decklink": "0:1080p50:fill", "me": "LED", "trim": 0.5})), "busy".into())],
        retry_in: RetryIn::After(Duration::from_millis(2500)),
        dsks: vec![DskView { source: Some("lt/x".into()), on_air: true, level: 0.5, tie: true, rate: TransitionRate::from_secs(0.75) }, DskView::default()],
        ..Default::default()
    };
    let stage = MeView { error: Some("stopped".into()), frame_rate: FrameRate::new(60000, 1001), ..Default::default() };
    let up = serde_json::from_value::<Animation>(json!({"mode": "beat", "curve": "sine", "beats": 4, "from": [0, 0, 0, 1], "to": [1, 0.5, 0, 1]})).unwrap();
    let controls = |c: SceneControls| {
        c.with_value(&"speed".into(), ParamValue::Float(0.5))
            .with_value(&"tint".into(), ParamValue::Color([1.0, 0.5, 0.0, 1.0]))
            .with_animations([("tint".into(), up)].into())
            .with_preset(PresetSlot(3), Values::from([("speed".into(), ParamValue::Float(1.0))]))
    };
    let state = ShowState::default()
        .with_look(&"lt/x".into(), SceneLook::default().with_role(Role::Key))
        .with_controls(&"led/a b".into(), controls)
        .with_selected(Some("led/a b".into()))
        .with_on_air(&"LED".into(), |me| me.with_brightness(Brightness::new(0.8)));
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
        SceneInfo { kind: SourceKind::Cables, params, params_known: true, animation_values: Values::from([("tint".into(), ParamValue::Color([0.5; 4]))]), hues: [("tint".into(), 0.25)].into(), cost: Some((cost, true)), ..Default::default() },
        SceneInfo { kind: SourceKind::Isf, auto_restart: AutoRestart(true), note: Some("failed".into()), cost: Some((Cost { gpu: None, ..cost }, false)), ..Default::default() },
        SceneInfo { kind: SourceKind::Shadertoy, ..Default::default() },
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
    let setup = WizardView { running: true, off_air: true, step: Some(WizardStep { n: 7, question }), ended: Some(WizardEnd { ok: false, text: "cancelled".into() }) };
    let beat = BeatPage { settings: BeatSettings::default(), bpm: Some(128.0), beat: Some(3.5), from_song: false, auto: true, confidence: 0.75, levels: [0.1, 0.2, 0.3, 0.4], devices: vec![SoundInput { name: "Mic".into(), channels: 2 }], error: None, silent: false, loudness: Some(laterna_core::api::snapshot::Loudness { peak: -12.0, clipping: false, gain: 6.0 }) };
    Snapshot {
        mes: vec![
            MeSnapshot { name: "LED".into(), size: (768, 256), view: Arc::new(led), bank: BankId(2) },
            MeSnapshot { name: "STAGE".into(), size: (1920, 1080), view: Arc::new(stage), bank: BankId(0) },
        ],
        active_me: MeId(1),
        scenes: Arc::new(vec![scene("led/a b"), scene("lt/x"), scene("led/c")]),
        groups: vec![Group { name: "LED".into(), folder: "led".into(), auto_restart: None }, Group { name: "LT".into(), folder: "lt".into(), auto_restart: Some(AutoRestart(true)) }],
        info,
        state: Arc::new(state),
        beat: laterna_core::api::snapshot::BeatView { page: beat, ..Default::default() },
        log: vec!["one".into(), "two".into()],
        mode: ShowMode::Setup,
        editor_reload: EditorReload::AlsoProgram,
        window_mode: WindowMode::Windows,
        outputs: OutputsView {
            multiview: MultiviewView { down: vec![(route(json!({"syphon": "desk", "multiview": true})), "gone".into())], ..Default::default() },
            routes: vec![route(json!({"window": {"id": 1, "keepAfloat": true}, "multiview": true, "name": "Desk"})), route(json!({"syphon": "wall", "me": "LED", "feed": "clean"})), route(json!({"window": {"id": 2, "display": 1, "fullScreen": true}, "me": "LED"}))],
            revision: Default::default(),
            surfaces: vec![],
            displays: vec!["Built-in".into(), "LG".into()],
            frame_rate: FrameRate::new(60000, 1001),
            show_mes: Some(serde_json::from_value(json!({"frameRate": 50, "mes": [{"name": "LED", "dsks": 2, "frameRate": null}, {"name": "STAGE", "dsks": null, "frameRate": "60000/1001"}]})).unwrap()),
            setup: Some(setup),
        },
        controller: ControllerView { device: Some("APC".into()), me: "LED".into(), bank: BankId(1), first_column: 0, selected: Some("led/a b".into()), faders: vec![FaderView { label: "speed".into(), value: 0.5, hardware: Some(0.25), picked_up: false }] },
        ..Default::default()
    }
}

#[test]
fn state_lists_mes_and_tally() {
    let images = ImageLibrary::new(std::env::temp_dir().join("cn-no-such-show"));
    let x = Extra { editor: true, images: &images, build: "b", start_note: None };
    let v = serde_json::to_value(state(&busy_show(), &x)).unwrap();
    assert_eq!(v["live"]["mes"][0]["program"]["scene"], "led/a b");
    assert_eq!(v["live"]["mes"][0]["retryIn"], json!({"after": 3}), "whole seconds, rounded up");
    assert_eq!(v["live"]["mes"][0]["displayFit"], json!({"hz": 59.94, "fit": "uneven"}));
    assert_eq!(v["show"]["scenes"][0]["edit"], "/edit/led/a%20b");
    assert_eq!(v["show"]["scenes"][1]["edit"], Value::Null, "only cables has the editor");
    assert_eq!((&v["show"]["scenes"][0]["look"]["role"], &v["show"]["scenes"][1]["look"]["role"]), (&json!("background"), &json!("key")), "as stored");
    assert_eq!(v["show"]["scenes"][1]["autoRestart"], true);
    assert_eq!(v["controls"]["led/a b"]["presets"]["3"]["values"]["speed"], 1.0);
    assert_eq!(v["live"]["mes"][0]["size"], json!([768, 256]));
    assert_eq!(v["live"]["controller"]["bank"], 1, "counted from 0, as every bank");
    assert_eq!(serde_json::to_value(state(&Snapshot::default(), &x)).unwrap()["show"]["scenes"], json!([]));
    let t = timing(&TimeWindowStats { fps: 50.0, mean: Times([ms(1); STAGES]), ..Default::default() }, FrameRate::per_second(50));
    assert_eq!((t.period_ms, t.work, t.stages[0].name.as_str()), (20.0, 6.0, "clock"), "waiting (clock, display, pace) left out");
}

/// The multiview's outputs are among the others: their routes name no ME.
#[test]
fn setup_lists_the_multiview() {
    let v = serde_json::to_value(outputs(&busy_show(), vec![], false, true, 1)).unwrap();
    assert_eq!(v["routes"][0], json!({"window": {"id": 1, "fullScreen": false, "keepAfloat": true}, "multiview": true, "name": "Desk", "me": "", "feed": "program", "ftb": true}));
    assert_eq!(v["down"].as_array().unwrap().iter().map(|down| &down["error"]).collect::<Vec<_>>(), ["busy", "gone"]);
    assert_eq!((&v["windowMode"], &v["multiviewError"]), (&json!("windows"), &Value::Null));
    let state = state_json(&busy_show()).whole();
    let me = &serde_json::to_value(state).unwrap()["live"]["mes"][0];
    assert_eq!((&me["windowOpen"], &me["windowFullScreen"]), (&json!(true), &json!(true)));
}

#[test]
fn a_timeline_and_what_is_in_it() {
    let edits = json!([{"do": "putClip", "target": {"me": "LED"}, "clip": {"id": 1, "start": 0, "length": 8, "scene": "led/c"}}]);
    let timeline = laterna_core::show::timeline::Timeline::default().edited(serde_json::from_value(edits).unwrap()).unwrap();
    let view = laterna_core::api::timeline_view::TimelineView { scene: "led/show".into(), timeline: Arc::new(timeline), revision: 4, refused: 2, playing: true, fading_out: true, position: 12.5, on_air: true, locked: true, error: None };
    let show = Snapshot { timelines: vec![view], ..busy_show() };
    let images = ImageLibrary::new(std::env::temp_dir().join("cn-no-such-show"));
    let v = serde_json::to_value(state(&show, &Extra { editor: true, images: &images, build: "b", start_note: None })).unwrap();
    assert_eq!(v["timelines"], json!([{"scene": "led/show", "revision": 4, "refused": 2, "playing": true, "fadingOut": true, "position": 12.5, "onAir": true, "locked": true, "error": null, "hasSongs": false}]));
    let content = serde_json::to_value(timeline_content(&show, "led/show").unwrap()).unwrap();
    assert_eq!((&content["revision"], &content["timeline"]["tracks"][0]["clips"][0]["scene"]), (&json!(4), &json!("led/c")));
    assert!(timeline_content(&show, "led/c").is_none());
}

#[test]
fn songs_and_sound_outputs() {
    use laterna_core::api::song_view::{SongFacts, SongFileState, SongFileView, SongOwner, SongTempo, SoundDevice, SoundView};
    let song = |file: &str, state| SongFileView { owner: SongOwner::Timeline("led/show".into()), file: file.into(), state };
    let facts = |tempo| SongFacts { seconds: 200.5, channels: 3, tempo, loudness: None, peaks: Arc::new(vec![0, 128, 255]) };
    let songs = vec![
        song("a.mp3", SongFileState::Ready(facts(SongTempo::Found { bpm: 128.0, first: 0.25 }))),
        song("b.wav", SongFileState::Ready(facts(SongTempo::Looking))),
        song("c.wav", SongFileState::Failed("no sound".into())),
        song("d.wav", SongFileState::Waiting),
    ];
    let sound = SoundView { devices: vec![SoundDevice { name: "Fireface".into(), channels: 8 }], open: None, warnings: vec!["silent".into()] };
    let show = Snapshot { songs: Arc::new(songs), sound, ..busy_show() };
    let v = sent(&busy_show(), &show);
    assert_eq!(v["sound"]["songs"]["led/show"], json!([
        {"file": "a.mp3", "error": null, "seconds": 200.5, "channels": 3, "looking": false, "beat": {"bpm": 128.0, "first": 0.25}},
        {"file": "b.wav", "error": null, "seconds": 200.5, "channels": 3, "looking": true, "beat": null},
        {"file": "c.wav", "error": "no sound", "seconds": null, "channels": 0, "looking": false, "beat": null},
        {"file": "d.wav", "error": null, "seconds": null, "channels": 0, "looking": true, "beat": null},
    ]));
    assert_eq!((&v["sound"]["now"]["devices"][0]["channels"], &v["sound"]["settings"]["outputs"][1]["name"]), (&json!(8), &json!("Right")));
    let facts_of = |scene: Option<&str>, file: &str| song_facts(&show, &song_owner(scene.map(String::from)), file).map(|facts| facts.peaks.to_vec());
    assert_eq!(facts_of(Some("led/show"), "a.mp3"), Some(vec![0, 128, 255]));
    assert_eq!([facts_of(Some("led/show"), "d.wav"), facts_of(Some("led/c"), "a.mp3"), facts_of(None, "a.mp3")], [None, None, None]);
}

/// The playlist with what is known of its files; that a song plays on is not sent, that it was moved is.
#[test]
fn the_music_player() {
    use laterna_core::api::music_view::{MusicTransport, MusicView};
    use laterna_core::api::song_view::{SongFacts, SongFileState, SongFileView, SongLoudness, SongOwner, SongTempo};
    use laterna_core::show::state::MusicSongId;
    let facts = SongFacts { seconds: 200.5, channels: 2, tempo: SongTempo::None, loudness: Some(SongLoudness { integrated: -9.96, peak: 0.0 }), peaks: Arc::new(vec![7]) };
    let song = |file: &str, state| SongFileView { owner: SongOwner::Music, file: file.into(), state };
    let songs = Arc::new(vec![song("a.mp3", SongFileState::Ready(facts)), song("set/b.mp3", SongFileState::Failed("not found".into()))]);
    let quiet = quiet_show();
    let state = Arc::new((*quiet.state).clone().with_music(quiet.state.music().clone().with_files(["a.mp3", "set/b.mp3"].map(String::from))));
    let at = |origin: f64, position: f64| {
        let music = MusicView { transport: MusicTransport::Playing { origin: ShowSeconds(origin) }, position, next: Some(MusicSongId(1)), held_by: None };
        Snapshot { state: state.clone(), songs: songs.clone(), music, ..quiet_show() }
    };
    let sent_first = sent(&quiet_show(), &at(10.0, 4.0));
    assert_eq!(sent_first["music"], json!({"songs": [
        {"id": 1, "file": "a.mp3", "error": null, "seconds": 200.5, "gain": -4.0},
        {"id": 2, "file": "set/b.mp3", "error": "not found", "seconds": null, "gain": null}],
        "current": 1, "next": 1, "state": "playing", "position": 4.0, "volume": 0.8, "afterSong": "keepGoing", "matchLoudness": true, "outputs": [1, 2], "heldBy": null, "folder": null}));
    assert!(sent_first["sound"].is_null(), "no timeline's files");
    assert_eq!(sent(&at(10.0, 4.0), &at(10.0, 5.0)), Value::Null);
    assert_eq!(sent(&at(10.0, 4.0), &at(-50.0, 65.0))["music"]["position"], 65.0);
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

/// The state's JSON of `show`.
fn state_json(show: &Snapshot) -> StateJson {
    let images = ImageLibrary::new(std::env::temp_dir().join("cn-no-such-show"));
    StateJson::of(&state(show, &Extra { editor: true, images: &images, build: "b", start_note: None }))
}

/// What a page that has `before` gets of `now`, as it reads it (null: no message).
fn sent(before: &Snapshot, now: &Snapshot) -> Value {
    let parts = state_json(now).since(&state_json(before));
    parts.map_or(Value::Null, |parts| serde_json::from_str(&serde_json::to_string(&parts).unwrap()).unwrap())
}

fn keys(v: &Value) -> Vec<&str> {
    v.as_object().unwrap().keys().map(String::as_str).collect()
}

/// (Without its MEs: how long ago a frame was dropped is another number every time.)
fn quiet_show() -> Snapshot {
    Snapshot { mes: vec![], ..busy_show() }
}

/// `quiet_show` with `speed` set in these scenes.
fn with_speed(scenes: &[&str]) -> Snapshot {
    let set = |state: ShowState, scene: &&str| state.with_controls(&SceneId::from(*scene), |controls| controls.with_value(&"speed".into(), ParamValue::Float(2.0)));
    let show = quiet_show();
    Snapshot { state: Arc::new(scenes.iter().fold((*show.state).clone(), set)), ..show }
}

#[test]
fn the_first_message_has_everything() {
    let text = serde_json::to_string(&crate::messages::ServerMessage::State { parts: state_json(&busy_show()).whole() }).unwrap();
    let message: Value = serde_json::from_str(&text).unwrap();
    assert_eq!((&message["type"], keys(&message["parts"])), (&json!("state"), vec!["controls", "live", "log", "music", "show", "sound", "timelines"]));
    assert_eq!(keys(&message["parts"]["controls"]), ["led/a b", "led/c", "lt/x"], "every scene");
    assert_eq!(keys(&message["parts"]["live"]["scenes"]), ["led/a b", "lt/x"], "only those that ran or move");
    assert!(text.contains("\"brightness\":0.8,"), "numbers keep their digits");
}

#[test]
fn then_only_the_parts_that_changed() {
    assert_eq!(sent(&quiet_show(), &quiet_show()), Value::Null, "nothing: no message");
    let logged = Snapshot { log: vec!["three".into()], ..quiet_show() };
    assert_eq!(sent(&quiet_show(), &logged), json!({"log": ["three"]}));
    let mut moved = quiet_show();
    moved.info[0].animation_values.insert("tint".into(), ParamValue::Color([0.75; 4]));
    let live = sent(&quiet_show(), &moved);
    assert_eq!((keys(&live), &live["live"]["scenes"]["led/a b"]["animationValues"]["tint"]), (vec!["live"], &json!([0.75, 0.75, 0.75, 0.75])), "a value that moves by itself");
}

#[test]
fn controls_of_the_scenes_that_changed() {
    assert_eq!(sent(&quiet_show(), &with_speed(&["lt/x"])), json!({"controls": {"lt/x": {"values": {"speed": 2.0}}}}));
    let two = sent(&quiet_show(), &with_speed(&["lt/x", "led/a b"]));
    assert_eq!((keys(&two), keys(&two["controls"])), (vec!["controls"], vec!["led/a b", "lt/x"]));
    assert!(two["controls"]["led/a b"]["presets"]["3"].is_object(), "a scene's controls are whole");
    assert_eq!(sent(&with_speed(&["lt/x"]), &quiet_show()), json!({"controls": {"lt/x": {}}}), "reset to nothing: sent, empty");
}

#[test]
fn a_scene_that_is_gone() {
    let without = Snapshot { scenes: Arc::new(vec![scene("led/a b"), scene("lt/x")]), info: quiet_show().info[..2].to_vec(), ..quiet_show() };
    assert_eq!(keys(&sent(&quiet_show(), &without)), ["show"], "its scenes say so");
    assert_eq!(sent(&without, &quiet_show())["controls"], json!({"led/c": {}}), "there again: with its controls");
}
