//! The UI's messages as commands. An error is the text the UI shows.

use laterna_core::api::command::{BeatCommand, Command, IdentifyAsk, KeyCommand, MeCommand, MeId, OutputCommand, RouteRequest, SceneId, SetupRequest, ShowCommand, ValueCommand, WindowAsk, WindowCommand};
use laterna_core::Rate;
use laterna_core::show::route::Route;
use laterna_core::show::state::{Follow, Layout, Role};
use laterna_core::api::snapshot::{ParamValue, Snapshot};
use laterna_core::api::wizard::WizardAnswer;
use serde_json::Value;

fn str_of(v: &Value, k: &str) -> Option<String> {
    v.get(k).and_then(|x| x.as_str()).map(String::from)
}

/// {"me": 0, "action": "cue", "id": "video/03-lt-bar", "key": k, "value": x}: what Operate's buttons and keys do.
/// "me" is the ME (by number; the active one if not given), "id" the scene, "key" a key layer (0..), "value" a
/// number (brightness 0..1, automix beats). `s`: the show as Operate saw it (the toggles, the active ME).
pub fn act(v: &Value, s: &Snapshot) -> Result<Command, String> {
    let me = MeId(v["me"].as_u64().map_or(s.active, |m| m as usize));
    let action = v["action"].as_str().unwrap_or("");
    let scene = || str_of(v, "id").map(SceneId).ok_or(format!("{}: which scene (\"id\")?", action));
    let value = v["value"].as_f64();
    let on = |c| Ok(Command::Me(me, c));
    if let Some(k) = v["key"].as_u64().map(|k| k as usize) {
        let c = match action {
            "keysource" => KeyCommand::Source(scene()?),
            "keyarm" => KeyCommand::Arm(scene()?),
            "keycut" => KeyCommand::Cut,
            "keyauto" => KeyCommand::Auto,
            "keytie" => KeyCommand::Tie,
            "keyrate+" => KeyCommand::RateUp,
            "keyrate-" => KeyCommand::RateDown,
            _ => return Err(format!("unknown key action {}", action)),
        };
        return on(MeCommand::Key(k, c));
    }
    match action {
        "cue" => on(MeCommand::Cue(scene()?)),
        "program" => on(MeCommand::Program(scene()?)),
        "cut" => on(MeCommand::Cut),
        "auto" => on(MeCommand::Auto),
        "ftb" => on(MeCommand::Ftb),
        "rate+" => on(MeCommand::RateUp),
        "rate-" => on(MeCommand::RateDown),
        "brightness" => on(MeCommand::Brightness(value.ok_or("brightness needs a value")?.clamp(0.0, 1.0) as f32)),
        "automix" => on(MeCommand::Automix(value.map(|v| v.clamp(0.0, 256.0) as u16))),
        "me" => Ok(Command::Show(ShowCommand::ActiveMe(me))),
        "rescan" => Ok(Command::Show(ShowCommand::Rescan)),
        "reloadpgm" => Ok(Command::Show(ShowCommand::ReloadOnAir(!s.reload_on_air))),
        "output" => Ok(Command::Outputs(OutputCommand::Window(me, WindowCommand::Toggle))),
        "fullscreen" => Ok(Command::Outputs(OutputCommand::Window(me, WindowCommand::Fullscreen))),
        "ontop" => Ok(Command::Outputs(OutputCommand::OnTop(!s.on_top))),
        "displayrate" => Ok(Command::Outputs(OutputCommand::DisplayRate(me))),
        "showrate" => Ok(Command::Outputs(OutputCommand::ShowRate(me))),
        _ => Err(format!("unknown action {}", action)),
    }
}

/// A message on Operate's socket (or POST /api/message): {"act": …} (see `act`), {"layout": …}, or one of a scene's
/// controls (the SEL strip): {"param": {id, name, value}}, {"hue": {id, name, pos}}, {"anim": {id, name, anim}} (what
/// the value follows; null: fixed), {"follow": {id, name}} (the next of fixed, beat, sound), {"preset": {id, slot,
/// op: "store" | "recall"}}, {"reset": id}, {"randomize": id}; {"beat": …} (see `beat`), {"sel": id | null},
/// {"bank": {me: name, n}}, {"role": {id, role: "background" | "key"}}.
pub fn message(v: &Value, s: &Snapshot) -> Result<Command, String> {
    if let Some(a) = v.get("act") {
        return act(a, s);
    }
    if let Some(l) = v.get("layout") {
        return Ok(Command::Show(ShowCommand::Layout(Layout::parse(l)?)));
    }
    let named = |p: &Value, what: &str| match (str_of(p, "id"), str_of(p, "name")) {
        (Some(id), Some(name)) => Ok((SceneId(id), name)),
        _ => Err(format!("{} {{id, name, …}}", what)),
    };
    let values = |(id, c)| Ok(Command::Values(id, c));
    if let Some(p) = v.get("param") {
        let (id, name) = named(p, "param")?;
        let value = ParamValue::from_json(&p["value"]).map_err(|e| format!("{}: {}", name, e))?;
        return values((id, ValueCommand::Set { name, value }));
    }
    if let Some(p) = v.get("hue") {
        let (id, name) = named(p, "hue")?;
        return values((id, ValueCommand::Hue { name, pos: p["pos"].as_f64().ok_or("hue {id, name, pos}")? }));
    }
    if let Some(p) = v.get("anim") {
        let (id, name) = named(p, "anim")?;
        let follow = if p["anim"].is_null() { None } else { Some(Follow::from_json(&p["anim"]).map_err(|e| format!("{}: {}", name, e))?) };
        return values((id, ValueCommand::Follow { name, follow }));
    }
    if let Some(p) = v.get("follow") {
        let (id, name) = named(p, "follow")?;
        return values((id, ValueCommand::NextFollow { name }));
    }
    if let Some(p) = v.get("preset") {
        let (Some(id), Some(slot)) = (str_of(p, "id"), p["slot"].as_u64()) else { return Err("preset {id, slot, op}".into()) };
        let c = if p["op"] == "store" { ValueCommand::StorePreset(slot as usize) } else { ValueCommand::RecallPreset(slot as usize) };
        return values((SceneId(id), c));
    }
    if let Some(id) = v["reset"].as_str() {
        return values((id.into(), ValueCommand::Reset));
    }
    if let Some(id) = v["randomize"].as_str() {
        return values((id.into(), ValueCommand::Randomize));
    }
    if let Some(b) = v.get("beat") {
        return Ok(Command::Show(ShowCommand::Beat(beat(b))));
    }
    if let Some(p) = v.get("role") {
        let (Some(id), Some(role)) = (str_of(p, "id"), p["role"].as_str()) else { return Err("role {id, role}".into()) };
        return Ok(Command::Show(ShowCommand::Role(SceneId(id), Role::parse(role)?)));
    }
    if let Some(sel) = v.get("sel") {
        return Ok(Command::Show(ShowCommand::Select(sel.as_str().map(SceneId::from))));
    }
    if let Some(p) = v.get("bank") {
        let me = s.mes.iter().position(|m| Some(m.name.as_str()) == p["me"].as_str()).ok_or("bank {me, n}: no such ME")?;
        return Ok(Command::Show(ShowCommand::Bank(MeId(me), p["n"].as_u64().unwrap_or(0) as usize)));
    }
    Err("unknown message".into())
}

/// {"tap": true} | {"resync": true} | {"scale": 2 | 0.5} | {"bpm": 128} | {"auto": bool} | {"look": true} (for the
/// sound inputs), or settings {input, channels, attack, release}.
pub fn beat(v: &Value) -> BeatCommand {
    let yes = |k: &str| v[k] == true;
    if yes("tap") {
        BeatCommand::Tap
    } else if yes("resync") {
        BeatCommand::Resync
    } else if let Some(by) = v["scale"].as_f64() {
        BeatCommand::Scale(by)
    } else if let Some(bpm) = v["bpm"].as_f64() {
        BeatCommand::Bpm(bpm)
    } else if let Some(on) = v["auto"].as_bool() {
        BeatCommand::Auto(on)
    } else if yes("look") {
        BeatCommand::Look
    } else {
        BeatCommand::Settings(v.clone())
    }
}

/// POST /api/outputs {"routes": [...], "fps": f, "trim": bool}: a routing (with each output window's "on" and
/// "display"), the show's frame rate from now on; "trim": only trims changed. None: {"retry": true}, the outputs
/// that failed are tried again.
pub fn routing(v: &Value) -> Result<Option<RouteRequest>, String> {
    if v["retry"] == true {
        return Ok(None);
    }
    let asked = v["routes"].as_array().ok_or("{\"routes\": [...]} needed")?;
    let routes = asked.iter().map(|r| Route::parse(r, None)).collect::<Result<Vec<_>, _>>()?;
    let windows = asked
        .iter()
        .enumerate()
        .filter(|(_, r)| r.get("window").is_some())
        .map(|(route, r)| WindowAsk { route, open: r["on"].as_bool(), display: r["display"].as_u64().map(|d| d as usize) })
        .collect();
    let fps = match &v["fps"] {
        Value::Null => None,
        f => Some(f.as_f64().and_then(Rate::from_fps).ok_or("the show's frame rate is a number above 0")?),
    };
    Ok(Some(RouteRequest { routes, windows, fps, trim: v["trim"] == true }))
}

/// POST /api/identify {"outputs": [{"output": a route, "lines": [name, connection], "flash": bool}]}.
pub fn identify(v: &Value) -> Result<Vec<IdentifyAsk>, String> {
    let line = |v: &Value| v.as_str().unwrap_or_default().chars().take(60).collect::<String>();
    v["outputs"].as_array().into_iter().flatten().map(|o| Ok(IdentifyAsk { route: Route::parse(&o["output"], None)?, lines: [line(&o["lines"][0]), line(&o["lines"][1])], flash: o["flash"] == true })).collect()
}

/// POST /api/setup {"start": true, "simulate": bool} | {"n": question, "answer": {..}} | {"cancel": true}; anything
/// else asks what to show.
pub fn setup_request(v: &Value) -> Result<SetupRequest, String> {
    Ok(if v["start"] == true {
        SetupRequest::Start { simulate: v["simulate"] == true }
    } else if v["cancel"] == true {
        SetupRequest::Cancel
    } else if let Some(n) = v["n"].as_u64() {
        let answer = serde_json::from_value::<WizardAnswer>(v["answer"].clone()).map_err(|e| format!("an answer the setup does not know: {}", e))?;
        SetupRequest::Answer(n, answer)
    } else {
        SetupRequest::Look
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use laterna_core::api::snapshot::MeSnapshot;
    use serde_json::json;

    fn show() -> Snapshot {
        Snapshot { mes: vec![MeSnapshot { name: "LED".into(), ..Default::default() }, MeSnapshot { name: "STAGE".into(), ..Default::default() }], active: 1, ..Default::default() }
    }

    #[test]
    fn actions_from_operate() {
        let s = show();
        let me = |m, c| Ok(Command::Me(MeId(m), c));
        assert_eq!(act(&json!({"action": "cue", "me": 0, "id": "led/b"}), &s), me(0, MeCommand::Cue("led/b".into())));
        assert_eq!(act(&json!({"action": "program", "id": "led/b"}), &s), me(1, MeCommand::Program("led/b".into())), "the active ME");
        assert!(act(&json!({"action": "cue"}), &s).unwrap_err().contains("which scene"), "a scene by its id");
        assert_eq!(act(&json!({"action": "me", "me": 0}), &s), Ok(Command::Show(ShowCommand::ActiveMe(MeId(0)))));
        assert_eq!(act(&json!({"action": "auto"}), &s), me(1, MeCommand::Auto));
        assert_eq!(act(&json!({"action": "ontop"}), &s), Ok(Command::Outputs(OutputCommand::OnTop(true))), "a toggle: the other way");
        assert_eq!(act(&json!({"action": "reloadpgm"}), &Snapshot { reload_on_air: true, ..show() }), Ok(Command::Show(ShowCommand::ReloadOnAir(false))));
        assert_eq!(act(&json!({"action": "output", "me": 0}), &s), Ok(Command::Outputs(OutputCommand::Window(MeId(0), WindowCommand::Toggle))));
        assert!(act(&json!({"action": "quit"}), &s).is_err(), "Operate cannot quit the show");
        assert_eq!(act(&json!({"action": "keyarm", "key": 1, "id": "lt/a"}), &s), me(1, MeCommand::Key(1, KeyCommand::Arm("lt/a".into()))));
        assert_eq!(act(&json!({"action": "keyrate-", "key": 0}), &s), me(1, MeCommand::Key(0, KeyCommand::RateDown)));
        assert!(act(&json!({"action": "dskauto", "key": 0}), &s).is_err(), "no older names");
        assert!(act(&json!({"action": "cut", "key": 0}), &s).is_err(), "a key action has its own name");
        assert_eq!(act(&json!({"action": "brightness", "value": 1.5}), &s), me(1, MeCommand::Brightness(1.0)));
        assert!(act(&json!({"action": "brightness"}), &s).is_err(), "brightness needs a value");
        assert_eq!(act(&json!({"action": "automix", "value": 8}), &s), me(1, MeCommand::Automix(Some(8))));
        assert_eq!(act(&json!({"action": "automix"}), &s), me(1, MeCommand::Automix(None)));
    }

    #[test]
    fn messages_from_operate() {
        let s = show();
        let values = |c| Ok(Command::Values("sh/a".into(), c));
        assert_eq!(message(&json!({"act": {"action": "cut", "me": 0}}), &s), Ok(Command::Me(MeId(0), MeCommand::Cut)));
        assert!(message(&json!({"layout": {"order": [1]}}), &s).is_err());
        assert!(matches!(message(&json!({"layout": {"order": ["sh/a"]}}), &s), Ok(Command::Show(ShowCommand::Layout(l))) if l.order == ["sh/a"]));
        assert_eq!(message(&json!({"param": {"id": "sh/a", "name": "level", "value": 0.5}}), &s), values(ValueCommand::Set { name: "level".into(), value: ParamValue::Float(0.5) }));
        assert!(message(&json!({"param": {"id": "sh/a"}}), &s).is_err());
        let wrong = message(&json!({"param": {"id": "sh/a", "name": "level", "value": {"x": 1}}}), &s).unwrap_err();
        assert!(wrong.starts_with("level: not a control value"), "{}", wrong);
        assert_eq!(message(&json!({"hue": {"id": "sh/a", "name": "tint", "pos": 0.25}}), &s), values(ValueCommand::Hue { name: "tint".into(), pos: 0.25 }));
        assert_eq!(message(&json!({"anim": {"id": "sh/a", "name": "level", "anim": null}}), &s), values(ValueCommand::Follow { name: "level".into(), follow: None }));
        let up = json!({"mode": "audio", "band": "bass", "each": "level", "from": 0.0, "to": 1.0, "soft": false});
        assert!(matches!(message(&json!({"anim": {"id": "sh/a", "name": "level", "anim": up}}), &s), Ok(Command::Values(_, ValueCommand::Follow { follow: Some(f), .. })) if f.to_json() == up));
        assert!(message(&json!({"anim": {"id": "sh/a", "name": "level", "anim": {"mode": "beat"}}}), &s).unwrap_err().starts_with("level: no curve"));
        assert_eq!(message(&json!({"follow": {"id": "sh/a", "name": "level"}}), &s), values(ValueCommand::NextFollow { name: "level".into() }));
        assert_eq!(message(&json!({"preset": {"id": "sh/a", "slot": 3, "op": "store"}}), &s), values(ValueCommand::StorePreset(3)));
        assert_eq!(message(&json!({"preset": {"id": "sh/a", "slot": 3, "op": "recall"}}), &s), values(ValueCommand::RecallPreset(3)));
        assert_eq!(message(&json!({"reset": "sh/a"}), &s), values(ValueCommand::Reset));
        assert_eq!(message(&json!({"randomize": "sh/a"}), &s), values(ValueCommand::Randomize));
        assert_eq!(message(&json!({"sel": "sh/a"}), &s), Ok(Command::Show(ShowCommand::Select(Some("sh/a".into())))));
        assert_eq!(message(&json!({"sel": null}), &s), Ok(Command::Show(ShowCommand::Select(None))));
        assert_eq!(message(&json!({"bank": {"me": "STAGE", "n": 2}}), &s), Ok(Command::Show(ShowCommand::Bank(MeId(1), 2))));
        assert_eq!(message(&json!({"role": {"id": "sh/a", "role": "key"}}), &s), Ok(Command::Show(ShowCommand::Role("sh/a".into(), Role::Key))));
        assert!(message(&json!({"role": {"id": "sh/a", "role": "lt"}}), &s).is_err());
        assert_eq!(message(&json!({"beat": {"tap": true}}), &s), Ok(Command::Show(ShowCommand::Beat(BeatCommand::Tap))));
        assert_eq!(beat(&json!({"bpm": 128})), BeatCommand::Bpm(128.0));
        assert_eq!(beat(&json!({"attack": 0.5})), BeatCommand::Settings(json!({"attack": 0.5})));
        assert!(message(&json!({"nope": 1}), &s).is_err());
    }

    #[test]
    fn setup_requests() {
        let r = routing(&json!({"routes": [{"syphon": "x", "me": "LED"}, {"window": true, "me": "LED", "on": false, "display": 1}], "fps": 25})).unwrap().unwrap();
        assert_eq!(r.routes.len(), 2);
        assert_eq!(r.windows, [WindowAsk { route: 1, open: Some(false), display: Some(1) }]);
        assert_eq!((r.fps, r.trim), (Some(Rate::per_second(25)), false));
        assert_eq!(routing(&json!({"retry": true})), Ok(None));
        assert!(routing(&json!({})).is_err());
        assert!(routing(&json!({"routes": [], "fps": "x"})).is_err());
        let asks = identify(&json!({"outputs": [{"output": {"syphon": "x", "me": "LED"}, "lines": ["Syphon", "x"], "flash": true}]})).unwrap();
        assert_eq!((asks[0].lines.clone(), asks[0].flash), (["Syphon".to_string(), "x".to_string()], true));
        assert_eq!(setup_request(&json!({"n": 3, "answer": {"pick": 1}})), Ok(SetupRequest::Answer(3, WizardAnswer::Pick { pick: 1 })));
        assert!(setup_request(&json!({"n": 3, "answer": {"me": "A"}})).is_err(), "a feed too");
        assert_eq!(setup_request(&json!({"start": true})), Ok(SetupRequest::Start { simulate: false }));
        assert_eq!(setup_request(&Value::Null), Ok(SetupRequest::Look));
    }
}
