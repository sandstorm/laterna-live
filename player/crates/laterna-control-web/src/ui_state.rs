//! The snapshot as the UI reads it: Operate's state (GET /api/state, pushed on the socket) and Setup's
//! (GET /api/outputs).

use std::time::{Duration, Instant};

use laterna_algo_frametime::{Cost, Stage, TimeWindowStats};
use laterna_core::Rate;
use laterna_core::api::command::ControllerView;
use laterna_core::api::snapshot::{MeView, ParamKind, Snapshot};
use serde_json::{json, Map, Value};

use super::images::ImageLibrary;

/// What the UI knows besides the snapshot.
pub struct Extra<'a> {
    /// the editor is there (scenes of cables get an edit link; thumbnails are served)
    pub editor: bool,
    pub images: &'a ImageLibrary,
    /// which UI this program serves (an open one loads itself again when it meets another)
    pub build: &'a str,
}

/// Operate's state: the scenes (groups, controls, cost), the layout, the MEs with tally, key layers and
/// frame timing, the controller, the beat, the log.
pub fn state(s: &Snapshot, x: &Extra) -> Value {
    let scenes: Vec<Value> = s
        .scenes
        .iter()
        .zip(&s.info)
        .map(|(e, info)| {
            let url = e.id.replace(' ', "%20");
            let thumb = x.editor.then(|| x.images.screenshot(&s.scenes, &e.id)).flatten().map(|(ext, t)| format!("/patch/{}/screenshot.{}?t={}", url, ext, t));
            // an image control's choices (the files of the scene's folder and the show's images/)
            let images = info.params.iter().any(|p| p.kind == ParamKind::Image).then(|| x.images.image_choices(&s.scenes, &e.id));
            let cost = info.cost.map(|(c, live)| json!({"ms": ms(c.mean), "cpuMs": ms(c.cpu), "maxMs": ms(c.max), "turnMs": ms(c.turn), "fps": c.fps, "gpuMs": c.gpu.map(ms), "live": live}));
            json!({
                "id": e.id, "name": e.name, "group": e.group, "role": s.state.role(&e.id),
                "restart": info.restart, "cost": cost,
                "note": info.note, "kind": info.kind,
                "params": info.params.iter().map(|p| p.to_json()).collect::<Vec<_>>(), "images": images, "values": s.state.values(&e.id),
                "anims": s.state.follows(&e.id), "animValues": info.follow_values, "hues": info.hues, "presets": s.state.presets(&e.id),
                "paramsKnown": info.params_known, "edit": (x.editor && info.kind == "cables").then(|| format!("/edit/{}", url)), "thumb": thumb,
            })
        })
        .collect();
    let groups: Vec<Value> = s.groups.iter().map(|g| json!({"name": g.name, "restart": g.restart})).collect();
    // the GPU time of everything that runs, per second
    let running: f32 = s.info.iter().filter_map(|i| i.cost).filter(|(_, live)| *live).filter_map(|(c, _)| Some(c.gpu?.as_secs_f32() * c.fps)).sum();
    let mixers: f32 = s.mes.iter().filter_map(|m| m.view.timing.as_ref()).map(|w| w.gpu.iter().flatten().sum::<Duration>().as_secs_f32() * w.fps).sum();
    let gpu = running + mixers;
    let cost_of = |id: &str| s.scene(id).and_then(|(_, i)| i.cost);
    let mes: Vec<Value> = s
        .mes
        .iter()
        .map(|m| {
            let v = &m.view;
            let on_air = v.pgm.as_ref().and_then(|p| cost_of(&p.0)).filter(|(_, live)| *live).map(|(c, _)| c);
            json!({
                "name": m.name, "size": [m.size.0, m.size.1],
                "pgm": v.pgm.as_ref().map(|p| json!({"name": p.0, "ms": ms(p.1)})),
                "pvw": v.pvw.as_ref().map(|p| json!({"name": p.0, "ms": ms(p.1), "held": p.2})),
                "mix": v.mix, "rate": v.rate, "ftb": v.ftb, "ftbOn": v.ftb_on, "brightness": v.brightness,
                "automix": v.automix, "bank": m.bank, "fps": v.fps, "error": v.error, "warnings": v.warnings, "loading": v.loading,
                "down": down(v),
                "retryIn": v.retry_in, "wrongHz": v.wrong_hz, "targetFps": v.target_fps.fps(), "gpuParts": gpu_parts(v, &cost_of),
                "health": health(v, on_air, v.pgm.as_ref().map_or(0.0, |p| s.per_frame.cap(&p.0).fps), gpu),
                "timing": v.timing.as_ref().map(|w| timing(w, v.target_fps)),
                "keys": v.keys.iter().map(|d| json!({"src": d.src, "on": d.on, "level": d.level, "tie": d.tie, "rate": d.rate})).collect::<Vec<_>>(),
            })
        })
        .collect();
    json!({
        "groups": groups, "entries": scenes, "layout": s.state.to_json(), "build": x.build,
        "mes": mes, "active": s.active, "log": s.log, "editor": x.editor,
        "controller": controller(&s.controller), "sel": s.sel(), "beat": s.beat.page, "setupOffAir": s.outputs.setup.as_ref().is_some_and(|w| w.off_air),
        "reloadPgm": s.reload_on_air, "onTop": s.on_top, "multiview": s.multiview,
    })
}

/// Setup's state: the MEs, the routing, the output windows and displays, the DeckLink devices there are.
/// `devices`: (index, name, output modes); `run`: this run of the process (Setup, waiting for the next one, sees it
/// change).
pub fn outputs(s: &Snapshot, devices: Vec<(String, String, Vec<String>)>, syphon: bool, saves: bool, run: u64) -> Value {
    json!({
        "mes": s.mes.iter().map(|m| json!({"name": m.name, "size": [m.size.0, m.size.1], "keys": m.view.keys.len()})).collect::<Vec<_>>(),
        "routes": s.outputs.routes.iter().map(|r| r.to_json()).collect::<Vec<_>>(),
        // per ME: its output window (null: started without windows)
        "windows": s.multiview.then(|| s.mes.iter().filter_map(|m| Some((m.name.clone(), m.window?))).map(|(n, w)| (n, json!({"open": w.open, "has": w.has, "display": w.display}))).collect::<Map<_, _>>()),
        "displays": s.outputs.displays,
        "fps": s.outputs.fps.to_fps_2(),
        "show": s.outputs.show_mes, "run": run,
        "down": s.mes.iter().flat_map(|m| down(&m.view)).collect::<Vec<_>>(),
        "devices": devices.into_iter().map(|(i, name, modes)| json!({"id": i, "name": name, "modes": modes})).collect::<Vec<_>>(),
        // the wizard: there, and running now (Setup shows it)
        "setup": s.outputs.setup.as_ref().map(|w| json!({"running": w.running})),
        "syphon": syphon,
        "saves": saves,
    })
}

/// The DeckLink setup as Setup draws it (GET|POST /api/setup): running, the question and its number, how it ended.
pub fn wizard(s: &Snapshot) -> Value {
    let w = s.outputs.setup.clone().unwrap_or_default();
    json!({
        "running": w.running,
        "n": w.step.as_ref().map_or(0, |step| step.n),
        "question": w.step.map(|step| step.question),
        "ended": w.ended,
    })
}

fn down(v: &MeView) -> Vec<Value> {
    v.down.iter().map(|(r, e)| json!({"output": r.to_json(), "error": e})).collect()
}

pub fn controller(c: &ControllerView) -> Value {
    json!({
        "device": c.device, "me": c.me, "bank": c.bank + 1, "sel": c.sel,
        "faders": c.faders.iter().map(|f| json!({"label": f.label, "value": f.value, "hw": f.hw, "caught": f.caught})).collect::<Vec<_>>(),
    })
}

/// The GPU's load (1.0: all of it) by the scenes this ME has on air and by the one only on preview.
fn gpu_parts(v: &MeView, cost_of: &dyn Fn(&str) -> Option<(Cost, bool)>) -> Value {
    let mut air: Vec<&str> = v.pgm.iter().map(|p| p.0.as_str()).chain(v.keys.iter().filter(|d| d.level > 0.0).filter_map(|d| d.src.as_deref())).collect();
    air.sort();
    air.dedup();
    let of = |id: &str| cost_of(id).filter(|(_, live)| *live).map_or(0.0, |(c, _)| c.gpu.unwrap_or_default().as_secs_f32() * c.fps);
    let pvw = v.pvw.as_ref().map(|p| p.0.as_str()).filter(|p| !air.contains(p));
    json!({"air": air.iter().map(|id| of(id)).sum::<f32>(), "preview": pvw.map_or(0.0, of)})
}

/// The operator's three questions: are frames dropped (how many in the last minute, why), does it play smoothly, and
/// how much room does the scene on air leave (0..1, and what limits it). `cost`, `cap`: the scene on air's; `gpu`: the
/// part of the GPU's time that everything running takes.
fn health(v: &MeView, cost: Option<Cost>, cap: f32, gpu: f32) -> Value {
    let now = Instant::now();
    let last = v.drops.last(now);
    let load = cost.and_then(|c| v.load(&c, cap, gpu).map(|l| (l, if c.mean.is_zero() { 0.0 } else { l.patch * c.cpu.div_duration_f32(c.mean) })));
    json!({
        "dropped": v.drops.last_minute(now), "recent": v.drops.recent(now), "lastDrop": last.map(|d| d.as_secs_f64()), "cause": last.map(|_| v.drops.cause().to_string()),
        "smooth": last.is_none_or(|d| d > Duration::from_secs(10)) && v.uneven_hz.is_none() && v.error.is_none(),
        "unevenHz": v.uneven_hz, "paceMs": ms(v.pace),
        "headroom": load.map(|(l, _)| l.headroom().0), "limit": load.map(|(l, _)| l.headroom().1),
        "load": load.map(|(l, work)| json!({"patch": l.patch, "patchWork": work, "mixer": l.mixer, "gpu": l.gpu})),
    })
}

/// Milliseconds, as the pages show times.
fn ms(d: Duration) -> f64 {
    d.as_nanos() as f64 / 1e6
}

/// A second of an ME's frames: fps, late frames, the frame period, ms per stage (mean, and in the busiest frame).
fn timing(w: &TimeWindowStats, target: Rate) -> Value {
    let stages: Vec<Value> = Stage::ALL.iter().map(|s| json!({"name": s.name(), "idle": s.idle(), "mean": ms(w.mean.get(*s)), "worst": ms(w.worst.get(*s)), "gpu": w.gpu[*s as usize].map(ms)})).collect();
    let gpu = w.gpu.iter().flatten().copied().reduce(|a, b| a + b).map(ms);
    json!({"fps": w.fps, "late": w.late, "worstMs": ms(w.longest), "periodMs": 1000.0 / target.fps(), "work": ms(w.mean.work()), "worstWork": ms(w.worst.work()), "gpu": gpu, "stages": stages})
}

#[cfg(test)]
mod tests {
    use super::*;
    use laterna_algo_frametime::{Times, STAGES};
    use laterna_core::show::catalog::Scene;
    use laterna_core::show::config::Group;
    use laterna_core::show::state::ShowState;
    use laterna_core::api::snapshot::{MeSnapshot, SceneInfo};
    use std::sync::Arc;

    fn scene(id: &str) -> Scene {
        Scene { id: id.into(), name: id.rsplit('/').next().unwrap().into(), group: 0, file: Default::default() }
    }

    #[test]
    fn state_lists_mes_and_tally() {
        let images = ImageLibrary::new(std::env::temp_dir().join("cn-no-such-show"));
        let x = Extra { editor: true, images: &images, build: "b" };
        let view = MeView { pgm: Some(("led/a b".into(), Duration::from_millis(1))), rate: 1.0, ..Default::default() };
        let mut s = Snapshot {
            mes: vec![MeSnapshot { name: "LED".into(), size: (768, 256), view: Arc::new(view), ..Default::default() }],
            scenes: Arc::new(vec![scene("led/a b"), scene("led/lt-x")]),
            info: vec![SceneInfo { kind: "cables", ..Default::default() }, SceneInfo { kind: "isf", restart: true, ..Default::default() }],
            groups: vec![Group { name: "LED".into(), folder: "led".into(), restart: None }],
            state: Arc::new(ShowState::default().with_role("led/lt-x", laterna_core::show::state::Role::Key)),
            ..Default::default()
        };
        let v = state(&s, &x);
        assert_eq!(v["mes"][0]["pgm"]["name"], "led/a b");
        assert_eq!(v["entries"][0]["edit"], "/edit/led/a%20b");
        assert_eq!(v["entries"][1]["edit"], Value::Null, "only cables has the editor");
        assert_eq!((&v["entries"][0]["role"], &v["entries"][1]["role"]), (&json!("background"), &json!("key")), "as stored");
        assert_eq!(v["entries"][1]["restart"], true);
        assert_eq!(v["groups"][0]["name"], "LED");
        assert_eq!(v["mes"][0]["size"], json!([768, 256]));
        assert_eq!((&v["reloadPgm"], &v["sel"]), (&json!(false), &Value::Null));
        assert_eq!(v["layout"]["order"], json!([]));
        assert_eq!(v["entries"][0]["cost"], Value::Null, "no cost before it ran");
        s.info[0].cost = Some((Cost { mean: Duration::from_millis(2), ..Default::default() }, true));
        assert_eq!(state(&s, &x)["entries"][0]["cost"]["live"], true);
        assert_eq!(v["mes"][0]["timing"], Value::Null);
        let w = TimeWindowStats { fps: 50.0, mean: Times([Duration::from_millis(1); STAGES]), ..Default::default() };
        let t = timing(&w, Rate::per_second(50));
        assert_eq!(t["periodMs"], 20.0);
        assert_eq!(t["work"], 6.0, "waiting (clock, display, pace) left out");
        assert_eq!(t["stages"][0]["name"], "clock");
        let o = outputs(&s, vec![], false, false, 1);
        assert_eq!((&o["mes"][0]["name"], &o["routes"], &o["windows"]), (&json!("LED"), &json!([]), &Value::Null));
    }

    #[test]
    fn health_of_the_scene_on_air() {
        let w = TimeWindowStats { fps: 50.0, mean: Times([Duration::from_millis(1); STAGES]), ..Default::default() };
        let mut v = MeView { pace: Duration::from_millis(20), timing: Some(w), ..Default::default() };
        let cost = Cost { mean: Duration::from_millis(5), gpu: Some(Duration::from_millis(1)), ..Default::default() };
        let h = health(&v, Some(cost), 0.0, 0.5);
        assert_eq!((&h["smooth"], &h["dropped"], &h["headroom"], &h["limit"]), (&json!(true), &json!(0), &json!(0.5), &json!("GPU")));
        assert_eq!(h["load"]["patch"], 0.25);
        assert_eq!(health(&v, None, 0.0, 0.5)["headroom"], Value::Null, "nothing on air");
        v.drops.add(Instant::now(), 2, "a took 30 ms".into());
        let h = health(&v, Some(cost), 0.0, 0.5);
        assert_eq!((&h["smooth"], &h["dropped"], &h["cause"]), (&json!(false), &json!(2), &json!("a took 30 ms")));
    }
}
