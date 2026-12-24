# laterna-core

**A live show of scenes as data, the commands and snapshot to operate it, and the ports it is played through.**

The centre, in the sense of ports and adapters: plain values and traits. No threads of its own (only
`ports::retire_on_thread` lends one to an output that closes slowly), no GL calls, no files, sockets, devices or
windows. Adapters (stores, outputs, controllers) implement its ports or speak its `Command` and `Snapshot`,
and need nothing else.

## A show, briefly

A show is groups of scenes; a scene is one column of the grid (a folder with a cables patch or a shader). An ME (mix
effects bus) has a program (PGM, on air), a preview (PVW, next), DSKs (downstream keys) over the program, and outputs it feeds:
each output gets a feed (program, clean, keys only) at a trim. CUT swaps program and preview, AUTO dissolves into
the preview and then swaps, FTB fades to black. Frame rates are exact `FrameRate`s (50/1, 60000/1001).

```
 Group  { name: "led", folder: "show/led", restart: None }
 Scene  { id: "led/01-waves", name: "01-waves", group: 0, file: "show/led/01-waves/patch.json" }
 Route  { sink: DeckLink("0:1080p50:fill"), shows: Me { me: "LED", feed: Program, ftb: true }, trim: 1.0, open: true }
 Route  { sink: Window(OutputWindow { id: 1, display: None, full_screen: false, keep_afloat: true }), shows: Multiview, .. }
 ShowState: arrangement (order, buttons, banks), scenes (SceneLook by id), controls (SceneControls by id), onAir (MeOnAir by ME), selected, beat
 SceneLook { role: Key, name: Some("Name"), auto_restart: None, frame_rate_cap: None, render_scale: None }
 SceneControls: values { "speed": Float(0.5), "tint": Color([1.0, 0.5, 0.0, 1.0]) }   ParamValue by name
                animations { "speed": Animation { signal: Beat { curve: Sine, beats: 4.0 }, ends: Numbers(0.5, 2.0), soft: false } }
                presets { PresetSlot(1): Preset { values, animations } }
```

```rust
use laterna_core::api::snapshot::ParamValue;
use laterna_show_types::controls::Animation;
use laterna_core::show::state::{Role, SceneLook, ShowState};
use serde_json::json;

// A value is changed by making a new one: the old state stays as it was. Each part changes on its own.
let state = ShowState::default()
    .with_look("lt/03-name", SceneLook::default().with_role(Role::Key))
    .with_controls("led/01-waves", |controls| controls.with_value("speed", ParamValue::Float(0.5)));
assert_eq!(state.controls("led/01-waves").values()["speed"], ParamValue::Float(0.5));

// JSON (state.json, a page's message) is parsed once, where it comes in; what is wrong is an error there.
let up: Animation = serde_json::from_value(json!({"mode": "beat", "curve": "sine", "beats": 4, "from": 0.5, "to": 2})).unwrap();
let state = state.with_controls("led/01-waves", |controls| controls.with_animations([("speed".into(), up)].into()));
assert_eq!(state.controls("led/01-waves").animations()["speed"].mode(), "beat");
assert!(serde_json::from_value::<Animation>(json!({"mode": "beat", "curve": "wobble"})).is_err());
```

## Core Idea

```
 show/   ShowConfig (show.json, checked)   Catalog ── Scene, Group     route::Route (sink, what it shows)
         ShowState (state.json) ── State (owns it while the show runs: change(), PerFrame for the MEs)
         banks, hue, Costs; restart::Drastic (which new routing starts the show again)
         timeline::Timeline (timeline.json: songs, tracks of clips)     state::SoundOutputs (where songs are heard)
         state::Music (the music player: playlist, where it stands, volume, options)
                                  │
 api/    SwitcherHandle::send(Command) ───┼──► CommandInbox::commands()      (whatever plays the show)
         SwitcherHandle::snapshot()  ◄────┴─── CommandInbox::publish(Snapshot { mes: [MeSnapshot { view: MeView }], state, answers, .. })
         (a command with a RequestId ──► its Answered { id, answer } in Snapshot::answers)
                                  │
 ports/  SourceLoader   scenes ──► Box<dyn Source>          Store        ShowState kept
         OutputFactory  routes ──► Box<dyn Output>          ConfigStore  show.json kept
         Windows, DisplayRefreshes  output windows          retire_on_thread  a failed output closed aside
```

The three parts are independent: `show` is data, `api` carries it between threads, `ports` are traits for adapters.

## Input

Commands, from any thread; `send` never blocks:

```rust
handle.send(Command::Me(MeId(0), MeCommand::Cue { scene: SceneId("led/01-waves".into()) }));  // then Cut, Auto, FadeToBlack { on }, Dsk { dsk, command }
handle.send(Command::Scene(SceneId("led/01-waves".into()), SceneCommand::SetValue { name: "speed".into(), value: ParamValue::Float(0.5) }));
// a command that has an answer names itself; the answer comes in the snapshot (below)
let ask = RequestId::fresh();
handle.send(Command::Outputs(OutputCommand::Retry(ask)));
// what only the show's own parts tell it (windows, a hardware controller, the editor) is an InternalCommand
handle.send(InternalCommand::Displays(vec!["Built-in".into()]));
```

A `Command` is JSON too (`api::command_json`), as a page sends it: its target, then what to do and its values.

```rust
let cue: Command = serde_json::from_str(r#"{"me": 0, "do": "cue", "scene": "led/01-waves"}"#)?;
let value: Command = serde_json::from_str(r#"{"scene": "led/01-waves", "do": "setValue", "name": "speed", "value": 0.5}"#)?;
let tap: Command = serde_json::from_str(r#"{"do": "tap"}"#)?;
```

A port implemented once, e.g. where the state is kept:

```rust
impl Store for MyStore {
    fn load(&self) -> Result<ShowState, String> { ... }   // as last kept
    fn save(&self, state: &ShowState) { ... }             // returns at once; written elsewhere
}
```

## Output

The `Snapshot` is swapped whole, so a reader sees one moment: everything that comes out of the show is in it, answers too. Only
the latest answer per kind is kept (`Answers`: route, retry, mes, setup), which is enough while one operator at a
time routes, saves MEs or runs the DeckLink setup; every controller sees it, and a reload or a second device shows the
setup at the same question.

```rust
let s = handle.snapshot();
s.mes[0].view.program; s.mes[0].view.preview;  // Option<OnProgram / OnPreview>: on air and next
s.mes[0].view.down;                    // outputs that failed and why
s.state.values("led/01-waves");        // the scenes' values, presets, roles: what Store keeps
s.outputs.routes;                      // the routing in effect, windows and the multiview's outputs too
s.outputs.multiview.down;              // outputs of the multiview that failed
s.outputs.setup;                       // the DeckLink setup: running, its question now (WizardStep), how it ended
s.answers.retry.as_ref().filter(|a| a.id == ask); // Some(Answered { id, answer: Ok(()) }) once it is done
```

## Example: a controller and the side that answers it

```rust
use laterna_show_types::ids::{MeId, SceneId};
use laterna_core::api::command::{Command, Inbound, MeCommand};
use laterna_core::api::handle;
use laterna_core::api::me_view::{MeView, OnProgram};
use laterna_core::api::snapshot::{MeSnapshot, Snapshot};
use laterna_core::show::state::ShowState;
use std::sync::Arc;
use std::time::Duration;

fn main() {
    // One pair: the SwitcherHandle goes to every controller, the CommandInbox to what plays the show.
    let (handle, inbox) = handle::pair();

    // A controller cues a scene on ME 0 and takes it.
    handle.send(Command::Me(MeId(0), MeCommand::Cue { scene: SceneId("led/01-waves".into()) }));
    handle.send(Command::Me(MeId(0), MeCommand::Cut));

    // The playing side takes the commands in a batch and publishes what it did.
    let first = inbox.wait(Duration::from_millis(10));
    let taken: Vec<Inbound> = first.into_iter().chain(inbox.commands()).collect();
    let view = MeView { program: Some(OnProgram { scene: "led/01-waves".into(), render_time: Duration::ZERO }), ..Default::default() };
    let me = MeSnapshot { name: "LED".into(), size: (768, 256), view: Arc::new(view), ..Default::default() };
    inbox.publish(Snapshot { mes: vec![me], state: Arc::new(ShowState::default()), ..Default::default() });

    // The controller reads the new moment whole.
    println!("{} commands; on air: {:?}", taken.len(), handle.snapshot().mes[0].view.program);
}
```

`testing` has a `MemoryStore` and a `MemoryConfig` (the state and show.json kept in memory) and `capture_log` /
`log_lines` for tests of adapters. Depends on `laterna-algo-frametime` (`FrameRate`, the measured costs in the
snapshot), `laterna-source` (`Source`, `Param`), `laterna-base-gl` (only the types in the ports' signatures: a GL
context, a framebuffer), serde, arc-swap, parking_lot, thiserror and log.

Feature `ts`: `ts_rs::TS` on the types surfaces see as JSON (the state, routes, `Animation`, the DeckLink setup's
question, `BeatPage`, `MeEdit`, the commands: `command_json::CommandJson` is the TypeScript type of `Command`), so that a controller written in TypeScript can generate its types from them.
