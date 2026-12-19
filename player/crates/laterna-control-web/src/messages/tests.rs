use laterna_core::api::command::{BankId, BeatCommand, Command, DskCommand, DskId, MeCommand, MeId, OutputCommand, PresetSlot, SceneId, WizardRequest, ShowCommand, TempoScale, SceneCommand, WindowRequest, WindowCommand};
use laterna_core::api::snapshot::{MeSnapshot, ParamValue, Snapshot};
use laterna_core::api::wizard::WizardAnswer;
use laterna_core::show::settings::{AlwaysOnTop, EditorReload};
use laterna_core::show::state::{Role, SceneLook};
use laterna_core::FrameRate;
use laterna_core::api::me_view::{DskView, MeView};
use laterna_core::show::automix::{Automix, Take};
use laterna_core::show::brightness::Brightness;
use laterna_core::show::config::DisplayId;
use serde_json::{Value, json};

use super::*;

fn show() -> Snapshot {
    let dsks = MeView { dsks: vec![DskView::default(), DskView { source: Some("lt/a".into()), on_air: true, ..Default::default() }], ..Default::default() };
    let stage = MeSnapshot { name: "STAGE".into(), view: std::sync::Arc::new(dsks), ..Default::default() };
    Snapshot { mes: vec![MeSnapshot { name: "LED".into(), ..Default::default() }, stage], active_me: MeId(1), ..Default::default() }
}

fn act(v: Value, s: &Snapshot) -> Result<Command, String> {
    read::<Act>(&v, "act")?.command(s)
}

fn message(v: Value, s: &Snapshot) -> Result<Command, String> {
    read::<Message>(&v, "message")?.command(s)
}

#[test]
fn actions_from_operate() {
    let s = show();
    let me = |m, c| Ok(Command::Me(MeId(m), c));
    assert_eq!(act(json!({"action": "cue", "me": 0, "id": "led/b"}), &s), me(0, MeCommand::Cue("led/b".into())));
    assert_eq!(act(json!({"action": "program", "id": "led/b"}), &s), me(1, MeCommand::Program("led/b".into())), "the active ME");
    assert!(act(json!({"action": "cue"}), &s).unwrap_err().contains("which scene"), "a scene by its id");
    assert_eq!(act(json!({"action": "me", "me": 0}), &s), Ok(Command::Show(ShowCommand::ActiveMe(MeId(0)))));
    assert_eq!(act(json!({"action": "auto"}), &s), me(1, MeCommand::Auto));
    assert!(act(json!({"action": "ontop"}), &s).is_err(), "no toggles: the new value is sent");
    assert_eq!(message(json!({"alwaysOnTop": false}), &s), Ok(Command::Outputs(OutputCommand::SetAlwaysOnTop(AlwaysOnTop(false)))));
    assert_eq!(message(json!({"editorReload": "preview"}), &s), Ok(Command::Show(ShowCommand::SetEditorReload(EditorReload::PreviewOnly))));
    assert_eq!(act(json!({"action": "output", "me": 0}), &s), Ok(Command::Outputs(OutputCommand::Window(MeId(0), WindowCommand::Show { open: true, display: None }))), "the new value");
    assert!(act(json!({"action": "quit"}), &s).is_err(), "Operate cannot quit the show");
    assert_eq!(act(json!({"action": "dskarm", "dsk": 1, "id": "lt/a"}), &s), me(1, MeCommand::Dsk(DskId(1), DskCommand::Arm { scene: "lt/a".into(), armed: true })));
    assert_eq!(act(json!({"action": "dskauto", "dsk": 1}), &s), me(1, MeCommand::Dsk(DskId(1), DskCommand::Auto { on_air: false })), "on air: off");
    assert_eq!(act(json!({"action": "ftb"}), &s), me(1, MeCommand::FadeToBlack(true)));
    assert_eq!(act(json!({"action": "dskrate-", "dsk": 0}), &s), me(1, MeCommand::Dsk(DskId(0), DskCommand::RateDown)));
    assert!(act(json!({"action": "keyauto", "dsk": 0}), &s).is_err(), "no older names");
    assert!(act(json!({"action": "cut", "dsk": 0}), &s).is_err(), "a DSK action has its own name");
    assert!(act(json!({"action": "dskauto"}), &s).is_err(), "a DSK action needs its DSK");
    assert_eq!(act(json!({"action": "brightness", "value": 1.5}), &s), me(1, MeCommand::Brightness(Brightness::FULL)));
    assert!(act(json!({"action": "brightness"}), &s).is_err(), "brightness needs a value");
    let automix = Automix { gap: "2-16".parse().unwrap(), take: Take::Random };
    assert_eq!(message(json!({"automix": {"automix": {"gap": {"random": {"min": 2, "max": 16}}, "take": "random"}}}), &s), me(1, MeCommand::Automix(Some(automix))));
    assert_eq!(message(json!({"automix": {"me": 0, "automix": null}}), &s), me(0, MeCommand::Automix(None)));
    assert!(message(json!({"automix": {"automix": {"gap": {"every": 6}}}}), &s).is_err(), "1, 2 or a multiple of 4 beats");
    assert!(act(json!({"action": "automix", "value": 8}), &s).is_err(), "no older form");
}

#[test]
fn messages_from_operate() {
    let s = show();
    let values = |c| Ok(Command::Scene("sh/a".into(), c));
    assert_eq!(message(json!({"act": {"action": "cut", "me": 0}}), &s), Ok(Command::Me(MeId(0), MeCommand::Cut)));
    assert!(message(json!({"arrangement": {"order": [1]}}), &s).is_err());
    assert!(matches!(message(json!({"arrangement": {"order": ["sh/a"]}}), &s), Ok(Command::Show(ShowCommand::SetArrangement(l))) if l.order == [SceneId::from("sh/a")]));
    assert_eq!(message(json!({"param": {"id": "sh/a", "name": "level", "value": 0.5}}), &s), values(SceneCommand::SetValue { name: "level".into(), value: ParamValue::Float(0.5) }));
    assert!(message(json!({"param": {"id": "sh/a"}}), &s).is_err());
    let wrong = message(json!({"param": {"id": "sh/a", "name": "level", "value": {"x": 1}}}), &s).unwrap_err();
    assert!(wrong.starts_with("level: not a control value"), "{}", wrong);
    assert_eq!(message(json!({"hue": {"id": "sh/a", "name": "tint", "pos": 0.25}}), &s), values(SceneCommand::Hue { name: "tint".into(), pos: 0.25 }));
    assert_eq!(message(json!({"setAnimation": {"id": "sh/a", "name": "level", "animation": null}}), &s), values(SceneCommand::SetAnimation { name: "level".into(), animation: None }));
    let up = json!({"mode": "audio", "band": "bass", "each": "level", "from": 0.0, "to": 1.0, "soft": false});
    assert!(matches!(message(json!({"setAnimation": {"id": "sh/a", "name": "level", "animation": up}}), &s), Ok(Command::Scene(_, SceneCommand::SetAnimation { animation: Some(a), .. })) if serde_json::to_value(a).unwrap() == up));
    let wrong = message(json!({"setAnimation": {"id": "sh/a", "name": "level", "animation": {"mode": "beat"}}}), &s).unwrap_err();
    assert!(wrong.contains("missing field `curve`"), "{}", wrong);
    assert_eq!(message(json!({"cycleAnimation": {"id": "sh/a", "name": "level"}}), &s), values(SceneCommand::CycleAnimation { name: "level".into() }));
    assert_eq!(message(json!({"preset": {"id": "sh/a", "slot": 3, "op": "store"}}), &s), values(SceneCommand::StorePreset(PresetSlot(3))));
    assert_eq!(message(json!({"preset": {"id": "sh/a", "slot": 3, "op": "recall"}}), &s), values(SceneCommand::RecallPreset(PresetSlot(3))));
    assert_eq!(message(json!({"reset": "sh/a"}), &s), values(SceneCommand::Reset));
    assert_eq!(message(json!({"randomize": "sh/a"}), &s), values(SceneCommand::Randomize));
    assert_eq!(message(json!({"selected": "sh/a"}), &s), Ok(Command::Show(ShowCommand::Select(Some("sh/a".into())))));
    assert_eq!(message(json!({"selected": null}), &s), Ok(Command::Show(ShowCommand::Select(None))));
    assert_eq!(message(json!({"bank": {"me": "STAGE", "n": 2}}), &s), Ok(Command::Show(ShowCommand::Bank(MeId(1), BankId(2)))));
    assert!(message(json!({"bank": {"me": "NOPE", "n": 2}}), &s).is_err());
    let key = SceneLook::default().with_role(Role::Key);
    assert_eq!(message(json!({"look": {"scene": "sh/a", "look": {"role": "key"}}}), &s), Ok(Command::Show(ShowCommand::SetLook("sh/a".into(), key))));
    assert!(message(json!({"look": {"scene": "sh/a", "look": {"role": "lt"}}}), &s).is_err());
    assert!(message(json!({"nope": 1}), &s).is_err());
}

#[test]
fn beat_messages() {
    let beat = |v: Value| BeatCommand::from(read::<BeatMessage>(&v, "beat").unwrap());
    assert_eq!(beat(json!({"tap": true})), BeatCommand::Tap);
    assert_eq!(beat(json!({"bpm": 128})), BeatCommand::Bpm(128.0));
    assert_eq!(beat(json!({"scale": "half"})), BeatCommand::Scale(TempoScale::Half));
    assert_eq!(beat(json!({"auto": false})), BeatCommand::Auto(false));
    assert_eq!(beat(json!({"attack": 0.5})), BeatCommand::Settings(json!({"attack": 0.5})));
    assert_eq!(beat(json!({"input": "Mic", "channels": "1-2"})), BeatCommand::Settings(json!({"input": "Mic", "channels": "1-2"})));
}

#[test]
fn setup_requests() {
    let routing = |v: Value| match read::<OutputsRequest>(&v, "outputs")? {
        OutputsRequest::Routing(r) => r.request().map(Some),
        OutputsRequest::Retry { .. } => Ok(None),
    };
    let r = routing(json!({"routes": [{"syphon": "x", "me": "LED"}, {"window": true, "me": "LED", "open": false, "display": 1}], "frameRate": 25})).unwrap().unwrap();
    assert_eq!(r.routes.len(), 2);
    assert!(!r.routes[1].open, "a window's open is its route's too");
    assert_eq!(r.windows, [WindowRequest { route: 1, open: Some(false), display: Some(DisplayId(1)) }]);
    assert_eq!((r.frame_rate, r.trim), (Some(FrameRate::per_second(25)), false));
    let w = routing(json!({"routes": [{"window": true, "me": "LED"}], "trim": true})).unwrap().unwrap();
    assert_eq!((w.windows[0].open, w.windows[0].display, w.trim), (None, None, true), "a window as it is");
    assert_eq!(routing(json!({"retry": true})), Ok(None));
    assert!(routing(json!({})).is_err());
    assert!(routing(json!({"routes": [], "frameRate": "x"})).is_err());
    assert!(routing(json!({"routes": [], "frameRate": 0})).is_err());
    let requests = read::<IdentifyRequestJson>(&json!({"outputs": [{"output": {"syphon": "x", "me": "LED"}, "lines": ["Syphon", "x"], "flash": true}]}), "identify").unwrap().requests().unwrap();
    assert_eq!((requests[0].lines.clone(), requests[0].flash), (["Syphon".to_string(), "x".to_string()], true));
    let setup = |v: Value| read::<WizardRequestJson>(&v, "setup").map(WizardRequest::from);
    assert_eq!(setup(json!({"n": 3, "answer": {"pick": 1}})), Ok(WizardRequest::Answer(3, WizardAnswer::Pick { pick: 1 })));
    assert!(setup(json!({"n": 3, "answer": {"me": "A"}})).is_err(), "a feed too");
    assert_eq!(setup(json!({"start": true})), Ok(WizardRequest::Start { simulate: false }));
    assert_eq!(setup(json!({"cancel": true})), Ok(WizardRequest::Cancel));
    let mes = read::<MesRequest>(&json!({"mes": [{"was": null, "name": "B", "width": 1920, "height": 1080, "dsks": null, "frameRate": "60000/1001"}]}), "mes").unwrap();
    assert_eq!(serde_json::to_value(&mes.mes).unwrap(), json!([{"was": null, "name": "B", "width": 1920, "height": 1080, "dsks": null, "frameRate": 59.94}]), "as people write it");
}
