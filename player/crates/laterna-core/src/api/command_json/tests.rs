//! Each family's JSON as documented: read from the text, written back to the same value.

use serde_json::{json, Value};

use super::names;
use crate::api::command::*;
use crate::show::routing::me_edit::MeEdit;
use laterna_show_types::ids::{BankId, DskId, MeId, PresetSlot, SceneId};
use crate::api::speed_editor::{PageId, SpeedEditorKey, SpeedEditorWheel};
use laterna_show_mixing::{Automix, BarPosition, Brightness, DskCommand, MeCommand, Take};
use laterna_show_types::colour::Harmony;
use crate::show::settings::{EditorReload, FullScreen, Open, ShowMode};
use laterna_show_types::sound::SoundOutputId;
use crate::show::state::{Arrangement, SceneLook, SettingsCommand, SoundSettings};
use laterna_show_music::{AfterSong, MusicCommand, MusicSongId};
use laterna_show_timeline::{ClipId, TimelineCommand, TimelineEdit};
use laterna_source::ParamValue;

/// `text` reads as `command`, and `command` writes the same JSON.
fn same(text: &str, command: Command) {
    let read: Command = serde_json::from_str(text).unwrap_or_else(|e| panic!("{}: {}", text, e));
    assert_eq!(read, command, "{}", text);
    assert_eq!(serde_json::to_value(&command).unwrap(), serde_json::from_str::<Value>(text).unwrap(), "{}", text);
}

/// Why `text` is no command.
fn refused(text: &str) -> String {
    serde_json::from_str::<Command>(text).unwrap_err().to_string()
}

#[test]
fn an_me() {
    let me = |c| Command::Me(MeId(0), c);
    same(r#"{"me": 0, "do": "cue", "scene": "led/x"}"#, me(MeCommand::Cue { scene: "led/x".into() }));
    same(r#"{"me": 0, "do": "program", "scene": "led/x"}"#, me(MeCommand::Program { scene: "led/x".into() }));
    same(r#"{"me": 0, "do": "cut"}"#, me(MeCommand::Cut));
    same(r#"{"me": 0, "do": "auto"}"#, me(MeCommand::Auto));
    same(r#"{"me": 0, "do": "fadeToBlack", "on": true}"#, me(MeCommand::FadeToBlack { on: true }));
    same(r#"{"me": 0, "do": "rateUp"}"#, me(MeCommand::RateUp));
    same(r#"{"scene": "g/a", "do": "pin", "name": "colBg", "pinned": true}"#, Command::Scene("g/a".into(), SceneCommand::Pin { name: "colBg".into(), pinned: true }));
    same(r#"{"me": 0, "do": "brightness", "brightness": 0.5}"#, me(MeCommand::Brightness { brightness: Brightness::new(0.5) }));
    same(r#"{"me": 0, "do": "transitionBar", "position": 0.25}"#, me(MeCommand::TransitionBar { position: BarPosition::new(0.25) }));
    let automix = Automix { gap: "2-16".parse().unwrap(), take: Take::Random };
    same(r#"{"me": 0, "do": "automix", "automix": {"gap": {"random": {"min": 2, "max": 16}}, "take": "random"}}"#, me(MeCommand::Automix { automix: Some(automix) }));
    same(r#"{"me": 0, "do": "automix", "automix": null}"#, me(MeCommand::Automix { automix: None }));
    same(r#"{"me": 0, "do": "keepColors", "on": true}"#, me(MeCommand::KeepColors { on: true }));
    assert!(refused(r#"{"do": "cue", "scene": "led/x"}"#).contains("which me"), "no ME: none is taken for it");
    assert!(refused(r#"{"me": 0, "do": "cue"}"#).contains("missing field `scene`"));
    assert!(refused(r#"{"me": 0, "do": "automix", "automix": {"gap": {"every": 6}}}"#).starts_with("automix:"), "1, 2 or a multiple of 4 beats");
}

/// A value nobody knows is said to be wrong, not the command.
#[test]
fn a_wrong_value() {
    let wrong = refused(r#"{"me": 0, "do": "automix", "automix": {"gap": {"every": 8}, "take": "sideways"}}"#);
    assert!(wrong.starts_with("automix: unknown variant `sideways`"), "{}", wrong);
}

#[test]
fn a_dsk() {
    let dsk = |c| Command::Me(MeId(0), MeCommand::Dsk { dsk: DskId(1), command: c });
    same(r#"{"me": 0, "dsk": 1, "do": "arm", "scene": "lt/a", "armed": true}"#, dsk(DskCommand::Arm { scene: "lt/a".into(), armed: true }));
    same(r#"{"me": 0, "dsk": 1, "do": "source", "scene": "lt/a"}"#, dsk(DskCommand::Source { scene: "lt/a".into() }));
    same(r#"{"me": 0, "dsk": 1, "do": "cut", "onAir": false}"#, dsk(DskCommand::Cut { on_air: false }));
    same(r#"{"me": 0, "dsk": 1, "do": "auto", "onAir": true}"#, dsk(DskCommand::Auto { on_air: true }));
    same(r#"{"me": 0, "dsk": 1, "do": "rateDown"}"#, dsk(DskCommand::RateDown));
    assert!(refused(r#"{"me": 0, "dsk": 1, "do": "cue", "scene": "x"}"#).contains("unknown variant"), "an ME's command is no DSK's");
}

#[test]
fn a_scene() {
    let scene = |c| Command::Scene("led/x".into(), c);
    same(r#"{"scene": "led/x", "do": "setValue", "name": "speed", "value": 0.5}"#, scene(SceneCommand::SetValue { name: "speed".into(), value: ParamValue::Float(0.5) }));
    same(r#"{"scene": "led/x", "do": "hue", "name": "tint", "pos": 0.25}"#, scene(SceneCommand::Hue { name: "tint".into(), pos: 0.25 }));
    same(r#"{"scene": "led/x", "do": "setAnimation", "name": "speed", "animation": null}"#, scene(SceneCommand::SetAnimation { name: "speed".into(), animation: None }));
    let up = json!({"mode": "audio", "band": "bass", "each": "level", "from": 0.0, "to": 1.0, "soft": false});
    let text = json!({"scene": "led/x", "do": "setAnimation", "name": "speed", "animation": up}).to_string();
    same(&text, scene(SceneCommand::SetAnimation { name: "speed".into(), animation: Some(serde_json::from_value(up).unwrap()) }));
    same(r#"{"scene": "led/x", "do": "cycleAnimation", "name": "speed"}"#, scene(SceneCommand::CycleAnimation { name: "speed".into() }));
    same(r#"{"scene": "led/x", "do": "setHarmony", "harmony": "splitComplementary"}"#, scene(SceneCommand::SetHarmony { harmony: Some(Harmony::SplitComplementary) }));
    same(r#"{"scene": "led/x", "do": "storePreset", "slot": 3}"#, scene(SceneCommand::StorePreset { slot: PresetSlot(3) }));
    same(r#"{"scene": "led/x", "do": "recallPreset", "slot": 3}"#, scene(SceneCommand::RecallPreset { slot: PresetSlot(3) }));
    same(r#"{"scene": "led/x", "do": "reset"}"#, scene(SceneCommand::Reset));
    same(r#"{"scene": "led/x", "do": "randomize"}"#, scene(SceneCommand::Randomize));
    assert!(refused(r#"{"scene": "led/x", "do": "setValue", "name": "speed", "value": {"x": 1}}"#).starts_with("setValue:"));
    assert!(refused(r#"{"scene": "led/x", "do": "setAnimation", "name": "speed", "animation": {"mode": "beat"}}"#).contains("missing field `curve`"));
}

#[test]
fn the_music() {
    let music = Command::Music;
    let (one, two) = (MusicSongId(1), MusicSongId(2));
    same(r#"{"do": "playMusic"}"#, music(MusicCommand::PlayMusic));
    same(r#"{"do": "pauseMusic"}"#, music(MusicCommand::PauseMusic));
    same(r#"{"do": "fadeOutMusic"}"#, music(MusicCommand::FadeOutMusic));
    same(r#"{"do": "nextSong"}"#, music(MusicCommand::NextSong));
    same(r#"{"do": "chooseSong", "song": 1}"#, music(MusicCommand::ChooseSong { song: one }));
    same(r#"{"do": "seekMusic", "at": 60.5}"#, music(MusicCommand::SeekMusic { at: 60.5 }));
    same(r#"{"do": "playFolder", "folder": "set", "files": ["set/a.mp3"]}"#, music(MusicCommand::PlayFolder { folder: "set".into(), files: vec!["set/a.mp3".into()] }));
    same(r#"{"do": "addSongs", "files": ["set/a.mp3"]}"#, music(MusicCommand::AddSongs { files: vec!["set/a.mp3".into()] }));
    same(r#"{"do": "dropSong", "song": 1}"#, music(MusicCommand::DropSong { song: one }));
    same(r#"{"do": "moveSong", "song": 1, "before": 2}"#, music(MusicCommand::MoveSong { song: one, before: Some(two) }));
    same(r#"{"do": "moveSong", "song": 1, "before": null}"#, music(MusicCommand::MoveSong { song: one, before: None }));
    same(r#"{"do": "setMusicVolume", "volume": 0.5}"#, music(MusicCommand::SetMusicVolume { volume: 0.5 }));
    same(r#"{"do": "setAfterSong", "after": "keepGoing"}"#, music(MusicCommand::SetAfterSong { after: AfterSong::KeepGoing }));
    same(r#"{"do": "matchLoudness", "on": false}"#, music(MusicCommand::MatchLoudness { on: false }));
    same(r#"{"do": "setMusicOutputs", "outputs": [1]}"#, music(MusicCommand::SetMusicOutputs { outputs: vec![SoundOutputId(1)] }));
    assert!(!music(MusicCommand::PlayMusic).needs_setup());
}

/// The keys O and F (the page's and the windows') change the installation's outputs: locked outside setup mode.
#[test]
fn output_windows_need_setup_mode() {
    assert!(Command::Outputs(OutputCommand::ShowWindow { me: MeId(0), open: Open(false) }).needs_setup());
    assert!(Command::Outputs(OutputCommand::Fullscreen { me: MeId(0), on: FullScreen(true) }).needs_setup());
    assert!(!Command::Outputs(OutputCommand::DisplayRate { me: MeId(0) }).needs_setup());
}

#[test]
fn a_timeline() {
    let timeline = |c| Command::Timeline("shows/a".into(), c);
    same(r#"{"timeline": "shows/a", "do": "play"}"#, timeline(TimelineCommand::Play));
    same(r#"{"timeline": "shows/a", "do": "stop"}"#, timeline(TimelineCommand::Stop));
    same(r#"{"timeline": "shows/a", "do": "fadeOut"}"#, timeline(TimelineCommand::FadeOut));
    same(r#"{"timeline": "shows/a", "do": "addSongFile", "file": "set/a.mp3"}"#, timeline(TimelineCommand::AddSongFile { file: "set/a.mp3".into() }));
    same(r#"{"timeline": "shows/a", "do": "seek", "at": 60.5}"#, timeline(TimelineCommand::Seek { at: 60.5 }));
    same(r#"{"timeline": "shows/a", "do": "scrub", "at": 12.25, "moment": 815.5}"#, timeline(TimelineCommand::Scrub { at: 12.25, moment: 815.5 }));
    assert!(!timeline(TimelineCommand::Scrub { at: 1.0, moment: 1.0 }).needs_setup());
    same(r#"{"timeline": "shows/a", "do": "lock", "locked": false}"#, timeline(TimelineCommand::Lock { locked: false }));
    same(r#"{"timeline": "shows/a", "do": "edit", "edits": [{"do": "removeClip", "id": 7}]}"#, timeline(TimelineCommand::Edit { edits: vec![TimelineEdit::RemoveClip { id: ClipId(7) }] }));
    assert!(refused(r#"{"timeline": "shows/a", "do": "cut"}"#).contains("unknown variant"));
}

#[test]
fn the_outputs() {
    let outputs = |c| Command::Outputs(c);
    same(r#"{"do": "fullscreen", "me": 1, "on": true}"#, outputs(OutputCommand::Fullscreen { me: MeId(1), on: FullScreen(true) }));
    same(r#"{"do": "showWindow", "me": 1, "open": false}"#, outputs(OutputCommand::ShowWindow { me: MeId(1), open: Open(false) }));
    same(r#"{"do": "displayRate", "me": 0}"#, outputs(OutputCommand::DisplayRate { me: MeId(0) }));
    same(r#"{"do": "showRate", "me": 0}"#, outputs(OutputCommand::ShowRate { me: MeId(0) }));
    let identify: Command = serde_json::from_str(r#"{"do": "identify", "outputs": [{"route": {"syphon": "x", "me": "LED"}, "lines": ["Syphon", "x"], "flash": true}]}"#).unwrap();
    let Command::Outputs(OutputCommand::Identify { outputs }) = identify else { panic!("{:?}", identify) };
    assert_eq!((outputs[0].lines.clone(), outputs[0].flash), (["Syphon".to_string(), "x".to_string()], true));
    let test: Command = serde_json::from_str(r#"{"do": "delayTest", "output": {"syphon": "x", "me": "LED"}}"#).unwrap();
    assert!(test.needs_setup(), "flashes on an output and clicks on the PA: Setup only");
    let Command::Outputs(OutputCommand::DelayTest { output }) = test else { panic!("{:?}", test) };
    assert_eq!(output.sink, crate::show::routing::route::Sink::Syphon("x".into()));
}

#[test]
fn the_tempo() {
    let beat = |c| Command::Show(ShowCommand::Beat(c));
    same(r#"{"do": "tap"}"#, beat(BeatCommand::Tap));
    same(r#"{"do": "resync"}"#, beat(BeatCommand::Resync));
    same(r#"{"do": "scale", "scale": "half"}"#, beat(BeatCommand::Scale { scale: TempoScale::Half }));
    same(r#"{"do": "bpm", "bpm": 128.0}"#, beat(BeatCommand::Bpm { bpm: 128.0 }));
    same(r#"{"do": "autoTempo", "on": false}"#, beat(BeatCommand::AutoTempo { on: false }));
    same(r#"{"do": "findInputs"}"#, beat(BeatCommand::FindInputs));
    same(r#"{"do": "sound", "input": "Mic", "channels": "1-2"}"#, beat(BeatCommand::Sound(SoundSettings { input: Some("Mic".into()), channels: Some("1-2".into()), ..Default::default() })));
}

#[test]
fn the_show() {
    let show = |c| Command::Show(c);
    let settings = |c| show(ShowCommand::Settings(c));
    same(r#"{"do": "rescan"}"#, show(ShowCommand::Rescan));
    same(r#"{"do": "select", "scene": "led/x"}"#, settings(SettingsCommand::Select { scene: Some("led/x".into()) }));
    same(r#"{"do": "select", "scene": null}"#, settings(SettingsCommand::Select { scene: None }));
    same(r#"{"do": "activeMe", "me": 1}"#, show(ShowCommand::ActiveMe { me: MeId(1) }));
    same(r#"{"do": "bank", "me": 1, "bank": 2}"#, show(ShowCommand::Bank { me: MeId(1), bank: BankId(2) }));
    same(r#"{"do": "setEditorReload", "reload": "preview"}"#, show(ShowCommand::SetEditorReload { reload: EditorReload::PreviewOnly }));
    same(r#"{"do": "editTimeline", "scene": "g/evening", "view": "tiles"}"#, show(ShowCommand::EditTimeline { scene: "g/evening".into(), view: EditedView::Tiles }));
    let older: Command = serde_json::from_str(r#"{"do": "editTimeline", "scene": "g/evening"}"#).unwrap();
    assert_eq!(older, show(ShowCommand::EditTimeline { scene: "g/evening".into(), view: EditedView::Timeline }), "the view is optional");
    same(r#"{"do": "speedEditorLights", "page": "p", "lights": ["cut"], "wheel": "absolute", "take": false}"#, show(ShowCommand::SpeedEditorLights { page: PageId("p".into()), lights: vec![SpeedEditorKey::Cut], wheel: SpeedEditorWheel::Absolute, take: false }));
    same(r#"{"do": "closeTimeline", "scene": "g/evening"}"#, show(ShowCommand::CloseTimeline { scene: "g/evening".into() }));
    same(r#"{"do": "setMode", "mode": "setup"}"#, show(ShowCommand::SetMode { mode: ShowMode::Setup }));
    same(r#"{"do": "setLook", "scene": "led/x", "look": {"role": "key"}}"#, settings(SettingsCommand::SetLook { scene: "led/x".into(), look: serde_json::from_str::<SceneLook>(r#"{"role": "key"}"#).unwrap() }));
    let arranged: Command = serde_json::from_str(r#"{"do": "setArrangement", "arrangement": {"order": ["sh/a"]}}"#).unwrap();
    assert!(matches!(arranged, Command::Show(ShowCommand::Settings(SettingsCommand::SetArrangement { arrangement: Arrangement { ref order, .. } })) if order == &[SceneId::from("sh/a")]));
    assert!(refused(r#"{"do": "setArrangement", "arrangement": {"order": [1]}}"#).starts_with("setArrangement:"));
}

#[test]
fn what_is_no_command() {
    assert_eq!(refused(r#"{"do": "quit"}"#), "there is no command \"quit\"");
    assert_eq!(refused(r#"{"act": {"action": "cut"}}"#), "a command needs \"do\"");
    assert!(refused(r#"{"do": "mes"}"#).contains("no command"), "a request with an answer has no JSON");
    assert!(refused(r#"{"do": "sceneSaved", "scene": "x"}"#).contains("no command"), "nor has an internal command");
    assert!(refused(r#"{"do": "linkSongFolder", "folder": "/"}"#).contains("no command"), "a folder is looked at before it is linked");
}

#[test]
fn every_name_belongs_to_one_family() {
    // the families but the DSK's are told apart by "do" alone: a name in two of them would hide one
    let families = [names::<MeCommand>(), names::<SceneCommand>(), names::<MusicCommand>(), names::<OutputCommand>(), names::<BeatCommand>(), names::<SettingsCommand>(), names::<ShowCommand>()];
    assert!(families.iter().all(|names| !names.is_empty()), "{:?}", families);
    let all = families.concat();
    assert!(all.len() > 30, "{:?}", all);
    for name in &all {
        assert_eq!(all.iter().filter(|other| *other == name).count(), 1, "{} in two families", name);
    }
}

#[test]
fn the_bodies_of_requests_with_an_answer() {
    use crate::api::wizard::WizardAnswer;
    let wizard = |text: &str| serde_json::from_str::<WizardRequest>(text).map_err(|e| e.to_string());
    assert_eq!(wizard(r#"{"do": "start", "simulate": true}"#), Ok(WizardRequest::Start { simulate: true }));
    assert_eq!(wizard(r#"{"do": "start"}"#), Ok(WizardRequest::Start { simulate: false }));
    assert_eq!(wizard(r#"{"do": "answer", "n": 3, "answer": {"pick": 1}}"#), Ok(WizardRequest::Answer { n: 3, answer: WizardAnswer::Pick { pick: 1 } }));
    assert!(wizard(r#"{"do": "answer", "n": 3, "answer": {"me": "A"}}"#).is_err(), "a feed too");
    assert_eq!(wizard(r#"{"do": "cancel"}"#), Ok(WizardRequest::Cancel));
    assert_eq!(wizard(r#"{"do": "look"}"#), Ok(WizardRequest::Look));
    let mes: Vec<MeEdit> = serde_json::from_str(r#"[{"was": null, "name": "B", "width": 1920, "height": 1080, "dsks": null, "frameRate": "60000/1001"}]"#).unwrap();
    assert_eq!(serde_json::to_value(&mes).unwrap(), json!([{"was": null, "name": "B", "width": 1920, "height": 1080, "dsks": null, "frameRate": 59.94}]), "as people write it");
}
