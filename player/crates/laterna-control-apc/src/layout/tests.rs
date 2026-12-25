use std::sync::Arc;
use std::time::Instant;

use laterna_core::api::command::{BeatCommand, Command, ShowCommand, SceneCommand};
use laterna_show_mixing::{BarPosition, Brightness, DskCommand, DskView, MeCommand, OnPreview, OnProgram};
use laterna_show_types::ids::{BankId, DskId, MeId, PresetSlot, SceneId};
use laterna_core::api::me_view::MeView;
use laterna_core::api::snapshot::{MeSnapshot, Param, ParamKind, ParamValue, SceneInfo, Snapshot};
use laterna_core::show::catalog::Scene;
use laterna_core::show::state::{Role, SceneLook, SettingsCommand, ShowState};
use serde_json::json;

use super::grid::{AUTO, CUT, HOLD, ROW_BANK, ROW_DSK, ROW_PGM, ROW_PRESETS, ROW_PVW, ROW_SEL, TAP};
use super::ApcMemory;
use crate::device::{Button, ButtonLight, Colour, Input, Led, Light};

fn scene(id: &str) -> Scene {
    Scene { id: id.into(), name: id.rsplit('/').next().unwrap().into(), group: 0, file: Default::default() }
}

/// Two shaders (each with the sound's intensity, a "level" slider 0..2 and a colour), one ME with two DSKs.
fn show(state: ShowState) -> Snapshot {
    let params = vec![
        Param { name: "@audio".into(), label: "audio".into(), kind: ParamKind::Float { min: Some(0.0), max: Some(2.0) }, default: ParamValue::Float(1.0) },
        Param { name: "level".into(), label: "level".into(), kind: ParamKind::Float { min: Some(0.0), max: Some(2.0) }, default: ParamValue::Float(0.0) },
        Param { name: "tint".into(), label: "tint".into(), kind: ParamKind::Color, default: ParamValue::Color([0.0, 1.0, 0.0, 1.0]) },
    ];
    let info = SceneInfo { params, hues: [("tint".into(), 0.33)].into(), ..Default::default() };
    let view = MeView { dsks: vec![DskView::default(), DskView::default()], ..Default::default() };
    Snapshot {
        mes: vec![MeSnapshot { name: "LED".into(), view: Arc::new(view), ..Default::default() }],
        scenes: Arc::new(vec![scene("sh/a"), scene("sh/b")]),
        info: vec![info.clone(), info],
        state: Arc::new(state),
        ..Default::default()
    }
}

fn selected(id: Option<&str>) -> Snapshot {
    show(ShowState::default().with_selected(id.map(SceneId::from)))
}

/// A layout and the show it reads; `press` etc. return what it asks the show to do.
struct Apc {
    l: ApcMemory,
    s: Snapshot,
    now: Instant,
}

impl Apc {
    fn new() -> Apc {
        Apc { l: ApcMemory::default(), s: show(ShowState::default()), now: Instant::now() }
    }
    fn input(&mut self, i: Input) -> Vec<Command> {
        self.l.input(i, &self.s, self.now)
    }
    fn press(&mut self, row: usize, col: usize) -> Vec<Command> {
        self.input(Input::Pad { row, col, down: true })
    }
    fn release(&mut self, row: usize, col: usize) -> Vec<Command> {
        self.input(Input::Pad { row, col, down: false })
    }
    fn button(&mut self, button: Button, down: bool) -> Vec<Command> {
        self.input(Input::Button { button, down })
    }
    fn fader(&mut self, index: usize, value: u8) -> Vec<Command> {
        self.input(Input::Fader { index, value: value as f64 / 127.0 })
    }
}

#[test]
fn pads_and_buttons_act() {
    let mut a = Apc::new();
    let me = |c| Command::Me(MeId(0), c);
    let select = |id: &str| Command::Show(ShowCommand::Settings(SettingsCommand::Select { scene: Some(id.into()) }));
    assert_eq!(a.press(ROW_PGM, 1), [select("sh/b"), me(MeCommand::Program { scene: "sh/b".into() })], "switching selects");
    assert_eq!(a.press(ROW_PVW, 0)[1], me(MeCommand::Cue { scene: "sh/a".into() }));
    assert_eq!(a.press(ROW_SEL, 1), [select("sh/b")], "SEL is the shared one");
    a.s = selected(Some("sh/b"));
    assert_eq!(a.press(ROW_SEL, 1), [Command::Show(ShowCommand::Settings(SettingsCommand::Select { scene: None }))], "again: none");
    assert!(a.press(ROW_PGM, 5).is_empty(), "an empty column does nothing");
    assert!(a.press(ROW_DSK, 0).is_empty(), "a background has no button on the DSK rows");
    assert_eq!(a.button(CUT, true), [me(MeCommand::Cut)]);
    assert_eq!(a.button(TAP, true), [Command::Show(ShowCommand::Beat(BeatCommand::Tap))]);
    assert_eq!([TAP, CUT, AUTO], [5, 6, 7].map(Button::Scene), "at the bottom, over Shift");
    assert!(a.button(Button::Scene(4), true).is_empty(), "the gap over them");
    assert_eq!(a.button(Button::Scene(0), true), [Command::Show(ShowCommand::ActiveMe { me: MeId(0) })]);
    assert!(a.button(Button::Scene(1), true).is_empty(), "there is one ME");
    // the buttons over the faders: what the value follows; beside the DSK rows: their AUTO
    assert_eq!(a.button(Button::Track(1), true), [Command::Scene("sh/b".into(), SceneCommand::CycleAnimation { name: "level".into() })]);
    assert_eq!(a.button(Button::Scene(3), true), [me(MeCommand::Dsk { dsk: DskId(1), command: DskCommand::Auto { on_air: true } })]);
    // another bank: empty until a scene is put there
    assert_eq!(a.press(ROW_BANK, 1), [Command::Show(ShowCommand::Bank { me: MeId(0), bank: BankId(1) })]);
    let mut snap = show(ShowState::default());
    snap.mes[0].bank = BankId(1);
    a.s = snap.clone();
    assert!(a.press(ROW_PVW, 2).is_empty());
    let state = ShowState::default().with_arrangement(laterna_core::show::state::Arrangement::parse(&json!({"order": [], "banks": {"LED": {"cols": 8, "slots": [[], [null, null, "sh/b"]]}}})).unwrap());
    snap.state = Arc::new(state);
    a.s = snap;
    assert_eq!(a.press(ROW_PVW, 2)[1], me(MeCommand::Cue { scene: "sh/b".into() }));
}

#[test]
fn presets_of_the_sel_scene() {
    let mut a = Apc::new();
    let values = |c| Command::Scene("sh/a".into(), c);
    assert!(a.press(ROW_PRESETS, 2).is_empty(), "no SEL scene: nothing");
    a.s = selected(Some("sh/a"));
    // Shift + pad stores
    a.button(Button::Shift, true);
    assert_eq!(a.press(ROW_PRESETS, 2), [values(SceneCommand::StorePreset { slot: PresetSlot(3) })]);
    a.button(Button::Shift, false);
    // held: stores too
    assert!(a.press(ROW_PRESETS, 4).is_empty());
    assert!(a.l.tick(&a.s, a.now).is_empty(), "not yet");
    assert_eq!(a.l.tick(&a.s, a.now + HOLD), [values(SceneCommand::StorePreset { slot: PresetSlot(5) })]);
    assert!(a.release(ROW_PRESETS, 4).is_empty(), "stored already");
    // let go early: recalls, if it holds something
    a.press(ROW_PRESETS + 1, 0);
    assert!(a.release(ROW_PRESETS + 1, 0).is_empty(), "an empty slot");
    let state = ShowState::default().with_selected(Some("sh/a".into())).with_controls(&"sh/a".into(), |c| c.with_preset(PresetSlot(8), Default::default()));
    a.s = show(state);
    assert!(a.press(ROW_PRESETS + 1, 0).is_empty(), "on letting go");
    assert_eq!(a.release(ROW_PRESETS + 1, 0), [values(SceneCommand::RecallPreset { slot: PresetSlot(8) })]);
    // at the right the randomizer, below it reset
    assert_eq!(a.press(ROW_PRESETS, 7), [values(SceneCommand::Randomize)]);
    assert_eq!(a.press(ROW_PRESETS + 1, 7), [values(SceneCommand::Reset)]);
}

/// A fader takes over once it reaches the value; then it sets it. Another SEL scene lets go of it.
#[test]
fn faders_pick_up() {
    let mut a = Apc::new();
    a.s = selected(Some("sh/a"));
    let set = |name: &str, v: f64| Command::Scene("sh/a".into(), SceneCommand::SetValue { name: name.into(), value: ParamValue::Float(v) });
    // level is 0 (of 0..2): the fader at the top does nothing
    a.fader(1, 127);
    assert!(a.fader(1, 64).is_empty(), "not there yet");
    assert_eq!(a.fader(1, 0), [set("level", 0.0)], "crossed the value: caught");
    assert_eq!(a.fader(1, 127), [set("level", 2.0)], "the range");
    // the first one: how strongly the sound moves the scene
    a.fader(0, 0);
    assert_eq!(a.fader(0, 127), [set("@audio", 2.0)]);
    // a colour: its hue, caught where it is
    a.fader(2, 0);
    assert_eq!(a.fader(2, 64), [Command::Scene("sh/a".into(), SceneCommand::Hue { name: "tint".into(), pos: 64.0 / 127.0 })]);
    // the last fader: the transition bar, which rests at the bottom: caught there
    assert!(a.fader(8, 30).is_empty());
    assert_eq!(a.fader(8, 0), [Command::Me(MeId(0), MeCommand::TransitionBar { position: BarPosition::START })]);
    // with Shift: the ME's brightness (1.0), caught at the top
    a.button(Button::Shift, true);
    assert!(a.fader(8, 30).is_empty());
    assert_eq!(a.fader(8, 127), [Command::Me(MeId(0), MeCommand::Brightness { brightness: Brightness::FULL })]);
    a.button(Button::Shift, false);
    // another SEL scene: its faders let go, the last one stays the transition bar's
    a.s = selected(Some("sh/b"));
    assert!(a.fader(1, 100).is_empty(), "let go");
    assert!(a.fader(8, 100).is_empty(), "it was moved for the brightness: the bar (at the bottom) has to be caught again");
    assert_eq!(a.fader(8, 0).len(), 1);
}

/// While Shift is held the pads are the bank's columns 9 to 16, as far as the ME has them.
#[test]
fn shift_is_the_second_half_of_the_bank() {
    let with_columns = |cols: u8| {
        let slots = json!([[null, null, null, null, null, null, null, null, null, "sh/b"]]);
        let arrangement = json!({"order": [], "banks": {"LED": {"cols": cols, "slots": slots}}});
        show(ShowState::default().with_arrangement(laterna_core::show::state::Arrangement::parse(&arrangement).unwrap()))
    };
    let mut a = Apc { s: with_columns(16), ..Apc::new() };
    assert!(a.press(ROW_PVW, 1).is_empty(), "column 2 is empty");
    a.button(Button::Shift, true);
    assert_eq!(a.press(ROW_PVW, 1)[1], Command::Me(MeId(0), MeCommand::Cue { scene: "sh/b".into() }), "column 10");
    assert!(a.l.leds(&a.s, a.now).contains(&Led::Pad { row: ROW_PVW, col: 1, light: Light::On(Colour::Grey) }));
    assert_eq!(a.l.controller(&a.s, "APC").unwrap().first_column, 8);
    a.s = with_columns(8);
    assert!(a.press(ROW_PVW, 1).is_empty(), "the ME shows eight columns");
    a.s = with_columns(16);
    a.button(Button::Shift, false);
    assert!(a.press(ROW_PVW, 1).is_empty(), "let go: column 2 again");
}

/// While Shift is held the faders are the scene's sliders 9 to 16, the last one the brightness. Only a fader that moved
/// meanwhile has to pick its value up again.
#[test]
fn shift_is_the_next_eight_sliders() {
    let mut a = Apc { s: selected(Some("sh/a")), ..Apc::new() };
    let slider = |k: usize| Param { name: format!("s{k}"), label: format!("s{k}"), kind: ParamKind::Float { min: Some(0.0), max: Some(1.0) }, default: ParamValue::Float(0.0) };
    a.s.info[0].params = (1..=12).map(slider).collect();
    let set = |name: &str, v: f64| Command::Scene("sh/a".into(), SceneCommand::SetValue { name: name.into(), value: ParamValue::Float(v) });
    assert_eq!(a.fader(0, 0), [set("s1", 0.0)]);
    assert_eq!(a.fader(1, 0), [set("s2", 0.0)]);
    a.button(Button::Shift, true);
    let faders = a.l.controller(&a.s, "APC").unwrap().faders;
    assert_eq!((faders[0].label.as_str(), faders[4].label.as_str(), faders[8].label.as_str()), ("s9", "", "brightness"));
    assert_eq!(a.fader(0, 1), [set("s9", 1.0 / 127.0)]);
    assert_eq!(a.fader(0, 127), [set("s9", 1.0)]);
    assert_eq!(a.button(Button::Track(1), true), [Command::Scene("sh/a".into(), SceneCommand::CycleAnimation { name: "s10".into() })]);
    a.button(Button::Shift, false);
    assert!(a.fader(0, 126).is_empty(), "it is somewhere else than s1");
    assert_eq!(a.fader(1, 127), [set("s2", 1.0)], "it did not move meanwhile");
}

/// What the faders move, for any view to show.
#[test]
fn the_controller_view() {
    let a = Apc { s: selected(Some("sh/a")), ..Apc::new() };
    let view = a.l.controller(&a.s, "APC mini mk2 Control").unwrap();
    assert_eq!((view.me.as_str(), view.selected.as_ref().map(SceneId::as_str)), ("LED", Some("sh/a")));
    assert_eq!((view.faders[1].label.as_str(), view.faders[8].label.as_str()), ("level", "transition"));
    assert!(a.l.controller(&Snapshot::default(), "APC").is_none(), "no ME");
}

/// Tally: PGM red, PVW green, SEL blue; CUT lit once something is cued.
#[test]
fn leds_show_the_me() {
    let mut s = selected(Some("sh/b"));
    s.mes[0].view = Arc::new(MeView { program: Some(OnProgram { scene: "sh/a".into(), render_time: Default::default() }), ..(*s.mes[0].view).clone() });
    let leds = ApcMemory::default().leds(&s, Instant::now());
    let pad = |row, col| leds.iter().find_map(|l| match l {
        Led::Pad { row: r, col: c, light } if (*r, *c) == (row, col) => Some(*light),
        _ => None,
    });
    assert_eq!(pad(ROW_PGM, 0), Some(Light::On(Colour::Red)));
    assert_eq!(pad(ROW_PGM, 1), Some(Light::On(Colour::Grey)));
    assert_eq!(pad(ROW_PVW, 0), Some(Light::On(Colour::Grey)));
    assert_eq!(pad(ROW_SEL, 1), Some(Light::On(Colour::Blue)));
    assert_eq!(pad(ROW_PGM, 2), Some(Light::Off), "an empty column");
    assert_eq!(pad(ROW_PRESETS, 7), Some(Light::On(Colour::Purple)));
    assert_eq!(leds.len(), 64 + 8 + 8);
    assert!(leds.contains(&Led::Button(CUT, ButtonLight::Off)));
    assert!(leds.contains(&Led::Button(Button::Scene(0), ButtonLight::On)), "ME 1 is active");
}

/// A bank: red with a scene of it on program, green on preview, white else; the one shown bright, the others dimmed, empty ones off.
#[test]
fn leds_of_the_banks() {
    let arrangement = laterna_core::show::state::Arrangement::parse(&json!({"order": [], "buttons": {}, "banks": {"LED": {"cols": 8, "slots": [["sh/a"], ["sh/b"]]}}})).unwrap();
    let bank_pads = |program: Option<&str>, preview: Option<&str>| {
        let mut s = show(ShowState::default().with_arrangement(arrangement.clone()));
        let program = program.map(|id| OnProgram { scene: id.into(), render_time: Default::default() });
        let preview = preview.map(|id| OnPreview { scene: id.into(), render_time: Default::default(), held: false });
        s.mes[0].view = Arc::new(MeView { program, preview, ..(*s.mes[0].view).clone() });
        let leds = ApcMemory::default().leds(&s, Instant::now());
        let pad = |col| leds.iter().find_map(|led| match led {
            Led::Pad { row, col: c, light } if *row == ROW_BANK && *c == col => Some(*light),
            _ => None,
        });
        (pad(0).unwrap(), pad(1).unwrap(), pad(2).unwrap())
    };
    assert_eq!(bank_pads(None, None), (Light::On(Colour::White), Light::Dim(Colour::White), Light::Off));
    assert_eq!(bank_pads(Some("sh/b"), None).1, Light::Dim(Colour::Red));
    assert_eq!(bank_pads(None, Some("sh/b")).1, Light::Dim(Colour::Green));
    assert_eq!(bank_pads(Some("sh/a"), Some("sh/a")).0, Light::On(Colour::Red), "the bank shown: on air wins");
    assert_eq!(bank_pads(None, Some("sh/a")).0, Light::On(Colour::Green));
}

/// A key: green comes with the next take, red is on air, blinking red goes with the next take; only loaded it is grey.
/// The bank shown is white.
#[test]
fn leds_of_the_keys_and_the_bank() {
    let pads = |on_air: bool, tie: bool| {
        let mut s = show(ShowState::default().with_look(&"sh/a".into(), SceneLook::default().with_role(Role::Key)));
        let key = DskView { source: Some("sh/a".into()), on_air, level: if on_air { 1.0 } else { 0.0 }, tie, ..Default::default() };
        s.mes[0].view = Arc::new(MeView { dsks: vec![key, DskView::default()], ..Default::default() });
        let leds = ApcMemory::default().leds(&s, Instant::now());
        let light = |row| leds.iter().find_map(|led| match led {
            Led::Pad { row: r, col: 0, light } if *r == row => Some(*light),
            _ => None,
        });
        (light(ROW_DSK).unwrap(), light(ROW_BANK).unwrap())
    };
    assert_eq!(pads(false, true), (Light::On(Colour::Green), Light::On(Colour::Green)), "the key is armed: its bank green");
    assert_eq!(pads(true, false).0, Light::On(Colour::Red));
    assert_eq!(pads(true, true).0, Light::Blink(Colour::Red));
    assert_eq!(pads(false, false).0, Light::On(Colour::Grey));
}
