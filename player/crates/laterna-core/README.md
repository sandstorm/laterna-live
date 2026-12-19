# laterna-core

**A live show of scenes: its data, and the MEs that load, mix, key and send its scenes to outputs.**

The centre, in the sense of ports and adapters: no files, sockets, devices or windows. What it needs from outside
comes in through its ports (`ContentLoader`, `OutputFactory` and `Output`, `Store`, `DisplayRefreshes`); what operates
it is a `Command`, what it shows is a `Snapshot`.

## A show, briefly

A show is groups of scenes; a scene is one column of the grid (a folder with a cables patch or a shader) and renders
on a thread of its own once something cues it. An ME (mix effects bus) has a program (PGM, on air), a preview (PVW,
next), key layers over the program, and outputs it feeds: each output gets a feed (program, clean, keys only) at a
trim. The show clock ticks the MEs together.

```
 Scene { id: "led/01-waves", name: "01-waves", group: 0, file: "show/led/01-waves/patch.json" }
 Route { sink: DeckLink("0:1080p50:fill"), me: "LED", feed: Program, ftb: true, trim: 1.0, on: true }
```

## Core Idea

```
 Catalog (Scan finds the scenes) ─┐       Store::load ──► State (ShowState, PerFrame swapped whole) ──► Store::save
                                  ▼
 Show::with(catalog, store, Arc<dyn ContentLoader>) ── Show { catalog, state, sources, controls, costs, beat }
                                  │ for_me(): MeParts
                                  ▼
 me::start(MeSpec, ShareGroup, MeSettings, Arc<dyn OutputFactory>, Log) ──► MeHandle   (one thread per ME)
     per tick (Clock):  pace ─► commands (Cmd) ─► program (PGM/PVW, AUTO/CUT/FTB) ─► keys ─► compose feeds (Mixer)
                        ─► present (Output::present per route, the output window) ─► publish MeView, Frames
     scenes:  SourceRegistry ─► SourceThread (ContentLoader::load ─► Content::frame) ─► FrameRing ─► the ME
     failures: a scene's panic stays in its source; an output's OutputError says Retry, Reopen or GiveUp

 control surfaces ──► Handle::send(Command) ──► Owner::commands ──► me::Cmd per ME
                  ◄── Handle::snapshot() ◄──── Owner::publish(Snapshot)
```

## Input

The ports, implemented once: scenes to content, routes to outputs, the state kept.

```rust
impl ContentLoader for MyKinds {
    fn find(&self, dir: &Path) -> Option<PathBuf> { ... }             // the file a scene folder shows
    fn kind(&self, file: &Path) -> &'static str { ... }               // "cables", "isf", ...
    fn stamp(&self, file: &Path) -> Option<SystemTime> { ... }        // a new time: a new source
    fn load(&self, ctx: &OffscreenGlContext, file: &Path) -> Result<Box<dyn Content>, String> { ... }
}
let outputs = |routes: &[Route]| -> Result<Vec<Box<dyn Output>>, OutputError> { ... };  // an OutputFactory
let show = Show::with(catalog, Box::new(my_store), Arc::new(MyKinds), false)?;
```

Then commands, at any time, from any thread:

```rust
led.send(Cmd::Me(MeCommand::Cue(SceneId("led/01-waves".into()))));    // to PVW; then Cut, Auto, Ftb, Key(k, ..)
apply_routes(&[("LED".into(), led.sender())], &routes)?;              // a new routing for all MEs at once
```

## Output

Every frame each routed `Output` gets `present(gl, fbo, index)` with its feed in `fbo` (GL rows bottom-up). What the
ME is doing, read whenever you like:

```rust
let v: MeView = led.view.lock().unwrap().clone();
v.pgm; v.pvw;          // Option<(scene id, ..)>: on air and next
v.fps; v.target_fps;   // frames a second now and wanted (an output with its own clock sets the rate)
v.down;                // Vec<(Route, String)>: outputs that failed and why; tried again as their OutputError says
v.warnings;            // Vec<String>: what is wrong, one line each
// the program and preview at the multiview tile size, for a context of the same ShareGroup:
if let Some((i, has_preview)) = led.frames.ring.acquire(gl, reader) { let (pgm, pvw) = led.frames.textures[i]; }
led.frames.ring.release(gl, reader);
```

## Example: one ME plays a scene into an output

```rust
use std::sync::Arc;
use laterna_base_gl::OffscreenGlContext;
use laterna_core::catalog::{Catalog, Scene};
use laterna_core::command::{MeCommand, SceneId};
use laterna_core::me::{self, Cmd, MeConfig, MeSettings, MeSpec};
use laterna_core::output::{Output, OutputError};
use laterna_core::route::{Feed, Route, Sink};
use laterna_core::show::Show;
use laterna_core::show_config::Group;
use laterna_core::store::testing::MemoryStore;
use laterna_core::testing::{recorded, recording_outputs, TestLoader, RED};

fn main() -> Result<(), String> {
    // One group with one scene; its file names the test content that fills red.
    let groups = vec![Group { name: "led".into(), folder: "show/led".into(), restart: None }];
    let scenes = vec![Scene { id: "led/01-red".into(), name: "01-red".into(), group: 0, file: format!("show/led/01-red/{}", RED).into() }];
    let catalog = Catalog::fixed("show".into(), groups, scenes);
    // The show: its state kept in memory, scenes loaded by TestLoader (a real one loads patches and shaders).
    let show = Show::with(catalog, Box::new(MemoryStore::default()), Arc::new(TestLoader), false)?;

    // The outputs: here frames kept in memory; a real factory opens cards, Syphon servers, files.
    let outputs = |routes: &[Route]| -> Result<Vec<Box<dyn Output>>, OutputError> { recording_outputs(routes) };
    let route = Route { sink: Sink::Png("led-out".into(), (1..=50).collect()), me: "LED".into(), feed: Feed::Program, ftb: true, trim: 1.0, on: true };

    // An ME of 64x32 at 25 fps that drives the show clock.
    let gl = OffscreenGlContext::new(16, 16)?;
    let spec = MeSpec { name: "LED".into(), folder: None, config: MeConfig { width: Some(64), height: Some(32), ..Default::default() }, routes: vec![route], window: None };
    let settings = MeSettings { rate: 1.0, automix: false, fps: 25.0, vsync: false, show: show.for_me(), clock: Default::default(), master: true, reader: 0 };
    let led = me::start(spec, gl.share_group(), settings, Arc::new(outputs), Default::default(), false)?;

    // Cue the scene and cut it on air; a second later the output has had its frames.
    led.send(Cmd::Me(MeCommand::Cue(SceneId("led/01-red".into()))));
    std::thread::sleep(std::time::Duration::from_millis(300));
    led.send(Cmd::Me(MeCommand::Cut));
    std::thread::sleep(std::time::Duration::from_secs(1));
    println!("on air: {:?}, {} frames out", led.view.lock().unwrap().pgm, recorded("led-out").len());
    Ok(())
}
```

`testing` (always built) has the `TestLoader` contents (red, a control, a crash, a hang), a show of them and
recording outputs. Depends on `laterna-base-gl`, `laterna-base-media` (the outputs' test picture's pixel font),
`laterna-content`, `laterna-algo-frametime`, `laterna-algo-beat` (the tempo), serde, arc-swap, parking_lot,
thiserror and log (`me::say` logs each line).
