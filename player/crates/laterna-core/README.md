# laterna-core

**A live show of scenes: its data, and the switcher that loads, mixes, keys and sends its scenes to outputs.**

The centre, in the sense of ports and adapters: no files, sockets, devices or windows. What it needs from outside
comes in through its ports (`SourceLoader`, `OutputFactory` and `Output`, `Store`, `ConfigStore`, `Windows`,
`DisplayRefreshes`); what operates it is a `Command`, what it shows is a `Snapshot`.

## A show, briefly

A show is groups of scenes; a scene is one column of the grid (a folder with a cables patch or a shader) and renders
on a thread of its own once something cues it. An ME (mix effects bus) has a program (PGM, on air), a preview (PVW,
next), key layers over the program, and outputs it feeds: each output gets a feed (program, clean, keys only) at a
trim. CUT swaps program and preview, AUTO dissolves into the preview and then swaps, FTB fades to black. The show
clock ticks the MEs together: a tick is a frame number at the show's rate (`Tick { n, at: FrameTime }`, the rate a
`Rate` such as 50/1 or 60000/1001), and a scene's time in seconds is computed from it once per frame. What is
measured (stage times, costs, drops, swaps) is a `Duration`; milliseconds are for whoever shows them.

```
 Scene { id: "led/01-waves", name: "01-waves", group: 0, file: "show/led/01-waves/patch.json" }
 Route { sink: DeckLink("0:1080p50:fill"), me: "LED", feed: Program, ftb: true, trim: 1.0, on: true }
```

## Core Idea

```
 Catalog (the scenes) ─┐    Store::load ──► State (ShowState, PerFrame swapped whole) ──► Store::save
                       ▼
 Show::with(catalog, store, Arc<dyn SourceLoader>) ── Show { catalog, state, sources, controls, costs, beat }
                       │
                       ▼
 Switcher::start(Config, Show, Ports) ── the clock, one thread per ME, one thread for the commands
   Handle::send(Command) ──► the switcher's thread ──► me::Cmd per ME, values, routing, setup, measuring
   Handle::snapshot()    ◄── Snapshot, published after each batch of commands, at least every 30 ms
   ME thread, per tick:  pace ─► program (PGM/PVW, AUTO/CUT/FTB) ─► keys ─► feeds (Mixer) ─► Output::present
   scenes:               SourceThread (SourceLoader::load ─► Source::frame) ─► FrameRing ─► the MEs
   windows:              Windows::window(me, ..) asked; OutputCommand::WindowShown answers
   failures:             a scene's panic stays in its source; an output's OutputError says Retry, Reopen or GiveUp

 Multiview::draw(ctx, &Snapshot) ── the MEs' frames as one picture, for whoever shows it
```

## Input

The ports, implemented once: scenes to sources, routes to outputs, the state and the config kept, the windows.

```rust
impl SourceLoader for MyKinds {
    fn find(&self, dir: &Path) -> Option<PathBuf> { ... }             // the file a scene folder shows
    fn kind(&self, file: &Path) -> &'static str { ... }               // "cables", "isf", ...
    fn stamp(&self, file: &Path) -> Option<SystemTime> { ... }        // a new time: a new source
    fn load(&self, ctx: &OffscreenGlContext, file: &Path) -> Result<Box<dyn Source>, String> { ... } // in its Env (live, seed)
}
let outputs = |routes: &[Route]| -> Result<Vec<Box<dyn Output>>, OutputError> { ... };  // an OutputFactory
```

Then commands, at any time, from any thread; `send` never blocks:

```rust
show.send(Command::Me(MeId(0), MeCommand::Cue(SceneId("led/01-waves".into()))));  // then Cut, Auto, Ftb, Key(k, ..)
show.send(Command::Values(id, ValueCommand::Set { name: "speed".into(), value: json!(0.5) }));
```

## Output

Every frame each routed `Output` gets `present(gl, fbo, index)` with its feed in `fbo` (GL rows bottom-up). The
`Snapshot` is swapped whole, so a reader sees one moment:

```rust
let s = show.snapshot();
s.mes[0].view.pgm; s.mes[0].view.pvw;  // Option<(scene id, ..)>: on air and next
s.mes[0].view.down;                    // outputs that failed and why; tried again as their OutputError says
s.state.params;                        // the scenes' values, presets, buttons: what Store keeps
switcher.ending();                     // Some(Restart) once another number of MEs is saved, Some(Measured) after a measuring run
switcher.rebuilt();                    // MEs started again in place with new settings (name, size, keys, fps): new frames
```

## Example: one ME plays a scene into an output

```rust
use std::sync::Arc;
use laterna_base_gl::OffscreenGlContext;
use laterna_core::clock::Rate;
use laterna_core::catalog::{Catalog, Scene};
use laterna_core::command::{Command, MeCommand, MeId, SceneId};
use laterna_core::me::{MeConfig, MeSpec};
use laterna_core::output::NoWindows;
use laterna_core::route::{Feed, Route, Sink};
use laterna_core::show::Show;
use laterna_core::show_config::Group;
use laterna_core::store::testing::MemoryStore;
use laterna_core::switcher::{Config, Ports, Switcher};
use laterna_core::testing::{recorded, recording_outputs, TestLoader, RED};

fn main() -> Result<(), String> {
    // One group with one scene; its file names the test source that fills red.
    let groups = vec![Group { name: "led".into(), folder: "show/led".into(), restart: None }];
    let scenes = vec![Scene { id: "led/01-red".into(), name: "01-red".into(), group: 0, file: format!("show/led/01-red/{}", RED).into() }];
    let catalog = Catalog::fixed("show".into(), groups, scenes);
    // The show: its state kept in memory, scenes loaded by TestLoader (a real one loads patches and shaders).
    let show = Show::with(catalog, Box::new(MemoryStore::default()), Arc::new(TestLoader), false)?;

    // An ME of 64x32 at 25 fps; its program goes to an output that keeps frames 1 to 50 in memory.
    let route = Route { sink: Sink::Png("led-out".into(), (1..=50).collect()), me: "LED".into(), feed: Feed::Program, ftb: true, trim: 1.0, on: true };
    let led = MeSpec { name: "LED".into(), config: MeConfig { width: Some(64), height: Some(32), ..Default::default() }, routes: vec![route], window: None };
    let config = Config { mes: vec![led], clock: None, fps: Rate::per_second(25), vsync: false, rate: 1.0, automix: false, restore: false, reload_on_air: false, on_top: false, multiview: false, measure: None };
    // The MEs share their frames with this context (a multiview would draw in it).
    let gl = OffscreenGlContext::new(16, 16)?;
    let ports = Ports { outputs: Arc::new(recording_outputs), config: None, windows: Arc::new(NoWindows), wizard: None, log: |_| vec![], gl: gl.share_group() };
    let switcher = Switcher::start(config, show, ports)?;

    // Cue the scene and cut it on air; a second later the output has had its frames.
    let handle = switcher.handle();
    handle.send(Command::Me(MeId(0), MeCommand::Cue(SceneId("led/01-red".into()))));
    std::thread::sleep(std::time::Duration::from_millis(300));
    handle.send(Command::Me(MeId(0), MeCommand::Cut));
    std::thread::sleep(std::time::Duration::from_secs(1));
    println!("on air: {:?}, {} frames out", handle.snapshot().mes[0].view.pgm, recorded("led-out").len());
    Ok(()) // dropping the switcher closes the outputs and keeps the state
}
```

`testing` (always built) has the `TestLoader` sources (red, a control, a crash, a hang), a show of them, recording
outputs, and `store::testing` a `MemoryStore` and `MemoryConfig`. Depends on `laterna-base-gl`, `laterna-base-media`
(the pixel font of the test picture and the multiview),
`laterna-source`, `laterna-algo-frametime`, `laterna-algo-audio-beat`, serde, arc-swap, parking_lot, thiserror and log.
