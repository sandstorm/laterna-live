# laterna-switcher

**Plays a laterna-core show: loads its scenes, mixes and keys them per ME, and sends the feeds to the outputs.**

The engine: threads, GL contexts in one share group, the show clock. It knows the show only as laterna-core's data,
is operated only by `Command`s and seen only as `Snapshot`s, and reaches the outside world only through laterna-core's
ports (`SourceLoader`, `OutputFactory`, `Store`, `ConfigStore`, `Windows`).

## A switcher, briefly

A scene renders on a thread of its own once something cues it: loading a heavy patch or a slow frame stalls only that
thread. An ME is a thread too: every tick of the show clock it takes the newest frame of each source it shows,
mixes program and preview (AUTO), lays the keys over them, composes each output's feed and presents it. The master
ME (the one with a DeckLink card) or an internal clock thread advances the clock; the others follow its ticks. A tick
is a frame number at a `FrameRate`; a scene's time in seconds is computed from it once per frame.

```
 Tick { n: 1500, at: FrameTime(1500, 50/1) }      → the scene's time: 30.0 s
 MeView { program: Some(OnProgram { scene: "led/01-waves", .. }), preview: Some(OnPreview { scene: "led/02-dots", held: false, .. }),
         transition_position: None, fade_to_black: FadeToBlack { level: 0.0, .. }, .. }
```

## Core Idea

```
 SwitcherHandle::send(Command) ──► "switcher" thread (switcher::desk): carries out every command, keeps the state,
                            publishes the Snapshot after each batch, at least every 30 ms ──► SwitcherHandle::snapshot()
                               │ me::Cmd per ME            routing, retry, setup: threads of their own (they wait for every
                               │                           ME); their answers go into the next Snapshot (`answers`)
                               ▼
 clock: ClockThread or the master ME ── Tick ──► "ME <name>" thread per ME (me::frame_loop), per tick:
     pace ─► commands ─► program (PGM/PVW, AUTO/CUT/FTB) ─► keys ─► compose feeds (Mixer) ─► Output::present
     ─► the program and preview into Frames (a ring of tiles) ─► MeView published
                               ▲ FrameRing (GPU fences, no CPU waits)
 "source" thread per running scene (source::SourceThread): SourceLoader::load ─► Source::frame per tick
                               (shared between MEs of one size: source::registry)
 watchdog thread: says when an ME, the switcher thread or the window side stops getting through frames

 render::Multiview::draw(ctx, &Snapshot) ── the MEs' Frames as one picture, on whatever thread shows it
```

What fails takes only itself down: a scene's panic stays in its source (its last frame stays on air), an output's
`OutputError` says retry, reopen or give up while the ME goes on, a crash in an ME's frame costs that frame.

## A timeline's songs

```
 sound files ─► show::songs (loader thread) ─► samples of the songs played soon ─► sound::player ─► Speaker (a device's queue)
 beside it         │                                                                   ▲
                   └─► levels, hits (whole song) ─► Songs::now(position) ─► clips      └ the show clock leads: ± 0.2 % speed
```

`sound::start(&show, speakers)` reads and plays them until its guard is dropped. A timeline is heard once, on however many MEs
it is, from Play to Stop: a cut stops nothing. Clips under a song follow its beat, levels and hits at the timeline's position, so
they look the same every time, also while the position is dragged. All sound goes to one device, with as many channels as its
outputs name (`SoundOutputs` in the show's state); a missing device or channel is a warning in the snapshot.

## Input

A `Show` (the catalog, the state through a `Store`, a `SourceLoader`), a `Config` (the MEs, the clock, the frame rate)
and the `Ports`:

```rust
let show = Show::with(catalog, Box::new(store), Arc::new(loader), false)?;
let ports = Ports { outputs: Arc::new(open_outputs), config: Some(config_store), windows: Arc::new(NoWindows), wizard: None, log: |_| vec![], gl: gl.share_group() };
let switcher = Switcher::start(config, show, ports)?;   // returns once the first snapshot is published
switcher.handle().send(Command::Me(MeId(0), MeCommand::Cut));
```

## Output

Every frame each routed `Output` gets `present(gl, fbo, index)` with its feed in `fbo` (GL rows bottom-up). Besides
the `Snapshot`, the window side asks:

```rust
switcher.mes();       // per ME: its Frames (for the multiview), its output window as configured, its frame rate
switcher.rebuilt();   // MEs started again in place with new settings: new Frames, the output window handed again
switcher.ending();    // Some(Restart) once another number of MEs is saved, Some(Measured) after a measuring run
```

## Example: one ME plays a scene into an output

```rust
use std::sync::Arc;
use laterna_base_gl::OffscreenGlContext;
use laterna_core::api::command::{Command, MeCommand, MeId, SceneId};
use laterna_core::ports::NoWindows;
use laterna_core::show::catalog::{Catalog, Scene};
use laterna_core::show::config::{Group, MeConfig, MeSpec};
use laterna_core::show::route::{Feed, Route, Sink};
use laterna_core::show::settings::{AlwaysOnTop, EditorReload, Startup, TransitionRate, WindowMode};
use laterna_core::testing::MemoryStore;
use laterna_core::FrameRate;
use laterna_switcher::show::Show;
use laterna_switcher::switcher::{Config, Ports, Switcher};
use laterna_switcher::testing::{recorded, recording_outputs, TestLoader, RED};

fn main() -> Result<(), String> {
    // One group with one scene; its file names the test source that fills red.
    let groups = vec![Group { name: "led".into(), folder: "show/led".into(), auto_restart: None }];
    let scenes = vec![Scene { id: "led/01-red".into(), name: "01-red".into(), group: 0, file: format!("show/led/01-red/{}", RED).into() }];
    let catalog = Catalog::fixed("show".into(), groups, scenes);
    // The show: its state kept in memory, scenes loaded by TestLoader (a real one loads patches and shaders).
    let show = Show::with(catalog, Box::new(MemoryStore::default()), Arc::new(TestLoader), false)?;

    // An ME of 64x32 at 25 fps; its program goes to an output that keeps its frames in memory
    // (a recording output takes the place of a Syphon server here).
    let route = Route { sink: Sink::Syphon("led-out".into()), me: "LED".into(), feed: Feed::Program, ftb: true, trim: 1.0, open: true };
    let led = MeSpec { name: "LED".into(), config: MeConfig { width: Some(64), height: Some(32), ..Default::default() }, routes: vec![route], window: None };
    let config = Config {
        mes: vec![led],
        reference: None,
        frame_rate: FrameRate::per_second(25),
        vsync: false,
        transition_rate: TransitionRate::default(),
        automix: None,
        startup: Startup::Fresh,
        editor_reload: EditorReload::PreviewOnly,
        multiview: None,
        always_on_top: AlwaysOnTop(false),
        window_mode: WindowMode::Headless,
        measure: None,
    };
    // The MEs share their frames with this context (a multiview would draw in it).
    let gl = OffscreenGlContext::new(16, 16)?;
    let ports = Ports { outputs: Arc::new(recording_outputs), config: None, windows: Arc::new(NoWindows), wizard: None, log: |_| vec![], gl: gl.share_group() };
    let switcher = Switcher::start(config, show, ports)?;

    // Cue the scene and cut it on air; a second later the output has had its frames.
    let handle = switcher.handle();
    handle.send(Command::Me(MeId(0), MeCommand::Cue { scene: SceneId("led/01-red".into()) }));
    std::thread::sleep(std::time::Duration::from_millis(300));
    handle.send(Command::Me(MeId(0), MeCommand::Cut));
    std::thread::sleep(std::time::Duration::from_secs(1));
    println!("on air: {:?}, {} frames out", handle.snapshot().mes[0].view.program, recorded("led-out").len());
    Ok(()) // dropping the switcher closes the outputs and keeps the state
}
```

`testing` (always built) has the `TestLoader` sources (red, a control, a crash, a hang), a show of them and recording
outputs. Depends on laterna-core, `laterna-base-gl`, `laterna-base-media` (the pixel font of the test picture and the
multiview), `laterna-source`, `laterna-algo-frametime`, `laterna-algo-audio-beat`, arc-swap, parking_lot, libc (a
source thread's CPU time), serde_json and log.
