# laterna-switcher

**Plays a laterna-core show: loads its scenes, mixes and keys them per ME, and sends the feeds to the outputs.**

The engine: threads, GL contexts in one share group, the show clock. It knows the show only as laterna-core's data,
is operated only by `Command`s and seen only as `Snapshot`s, and reaches the outside world only through laterna-core's
ports (`SourceLoader`, `OutputFactory`, `Store`, `ConfigStore`, `Windows`).

## A switcher, briefly

A scene renders on a thread of its own once something cues it: loading a heavy patch or a slow frame stalls only that
thread. An ME is a thread too: every tick of the show clock it takes the newest frame of each source it shows,
mixes program and preview (AUTO), lays the keys over them, composes each output's feed and presents it. The multiview is drawn by a thread of its own and sent
to its outputs the same way. The master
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
 "multiview" thread, per tick: render::multiview (the MEs' Frames and the Snapshot as one picture) ─► its Outputs
 "source" thread per running scene (source::SourceThread): SourceLoader::load ─► Source::frame per tick
                               (shared between MEs of one size: source::registry)
 watchdog thread: says when an ME, the switcher thread or the window side stops getting through frames

 outputs::Outputs, in every presenting thread (the MEs', the multiview's): DeckLink, Syphon and any number of windows.
     A window is made by the window system's thread (Windows port) and handed over as a PresentedWindow. One window may pace an ME
     (vsync), the others never make it wait. Before a display's mode changes, every presenting thread lets go of its windows.
```

A new routing (`Command::Outputs`) is made while the show runs, unless it is drastic (`laterna_core`'s `Drastic`: the frame
rate, a DeckLink output, a full screen window's display, the MEs): then the answer is `NeedsRestart`, or with `ApplyWithRestart` it is saved as one, and the switcher ends with
`Ending::Restart` for the process to start again. `RouteRequest::Check` only asks which it would be (`Restart`). If only one ME's settings differ, that ME starts again in place instead and the
others go on; if it does not start, all is as before.

What fails takes only itself down: a scene's panic stays in its source (its last frame stays on air), an output's
`OutputError` says retry, reopen or give up while the ME goes on, a crash in an ME's frame costs that frame.

## A timeline's songs

```
 sound files ─► playing::songs (loader thread) ─► samples of the songs played soon ─► sound::player ─► Speaker (a device's queue)
 beside it         │                                                                   ▲
                   └─► levels, hits (whole song) ─► Songs::now(position) ─► clips      └ the show clock leads: ± 0.2 % speed
```

`sound::start(switcher.sound_reads(), speakers)` reads and plays them until its guard is dropped. A timeline is heard once, on however many MEs
it is, from Play to Stop: a cut stops nothing. Clips under a song follow its beat, levels and hits at the timeline's position, so
they look the same every time, also while the position is dragged. All the show's sound goes to one device, with as many channels as its
outputs name (`SoundOutputs` in the show's state); a missing device or channel is a warning in the snapshot.

**The monitor**: outputs with the role Monitor never carry the show. They carry the timeline open in an editor (`SoundStatus::edited`, or
the one scrubbed last), while it plays and while its playhead is moved by hand (`TimelineCommand::Scrub`, about every 20 ms from the
page): `sound::scrub` follows the playhead like tape (slow is pitched down, a step plays a 60 ms snippet, standing it fades out),
`sound::tape` reads the songs there. They may be on a device of their own: then two are open.

**The music player** (laterna-show-music's `Music`, one per show; its `Playlist` is kept with the show's state) uses the same loader and the same
`sound::player`: its `PlayingMusic` says which songs are heard when and how loud (a crossfade: two of them), the current and the next song are
kept decoded. While it plays, `Beat` takes tempo and levels from the song. The desk keeps it to one music at a time.

## Input

A `Catalog` (the show's scenes), a `Config` (the MEs, the clock, the frame rate) and the `Ports` (the state's `Store`, the
`SourceLoader`, the outputs, …):

```rust
let ports = Ports { store: Arc::new(store), sources: Arc::new(loader), outputs: Arc::new(open_outputs), config: Some(config_store), timelines, windows: Arc::new(NoWindows), wizard: None, log: |_| vec![], gl: gl.share_group() };
let switcher = Switcher::start(config, Arc::new(catalog), ports)?;   // returns once the first snapshot is published
switcher.handle().send(Command::Me(MeId(0), MeCommand::Cut));
```

## Output

Every frame each routed `Output` gets `present(gl, &picture, index)`: its feed or the multiview, which it scales to its own
size (`Gl::show_picture`). Besides the `Snapshot`, the window side has:

```rust
switcher.present_window(id, surface);  // a window is there: the thread whose picture it shows presents to it
switcher.release_windows(&ids);        // let go of them (true once every thread did), before a display's mode changes
switcher.capture_multiview();          // the next multiview picture as pixels
switcher.ending();                     // Some(Restart) once what needs a new start is saved, Some(Measured) after a measuring run
```

## Example: one ME plays a scene into an output

```rust
use std::sync::Arc;
use laterna_base_gl::OffscreenGlContext;
use laterna_core::api::command::Command;
use laterna_show_mixing::{MeCommand, TransitionRate};
use laterna_core::ports::NoWindows;
use laterna_core::show::catalog::{Catalog, Scene};
use laterna_core::show::config::{Group, MeConfig, MeSpec};
use laterna_show_types::ids::{MeId, SceneId};
use laterna_core::show::routing::route::{Route, Sink};
use laterna_core::show::settings::{AutoRestart, EditorReload, Startup, WindowMode};
use laterna_show_timeline::testing::MemoryTimelines;
use laterna_core::testing::MemoryStore;
use laterna_core::FrameRate;
use laterna_switcher::switcher::{Config, Ports};
use laterna_switcher::testing::{recorded, recording_outputs, TestLoader, RED};
use laterna_switcher::Switcher;

fn main() -> Result<(), String> {
    // One group with one scene; its file names the test source that fills red.
    let groups = vec![Group { name: "led".into(), folder: "show/led".into(), auto_restart: None }];
    let scenes = vec![Scene { id: "led/01-red".into(), name: "01-red".into(), group: 0, file: format!("show/led/01-red/{}", RED).into() }];
    let catalog = Catalog::fixed("show".into(), groups, scenes);

    // An ME of 64x32 at 25 fps; its program goes to an output that keeps its frames in memory
    // (a recording output takes the place of a Syphon server here).
    let route = Route::program(Sink::Syphon("led-out".into()), &"LED".into());
    let led = MeSpec { name: "LED".into(), config: MeConfig { width: Some(64), height: Some(32), ..Default::default() }, routes: vec![route] };
    let config = Config {
        mes: vec![led],
        reference: None,
        frame_rate: FrameRate::per_second(25),
        vsync: false,
        transition_rate: TransitionRate::default(),
        automix: None,
        startup: Startup::Fresh,
        editor_reload: EditorReload::PreviewOnly,
        multiview: vec![],
        surfaces: vec![],
        auto_restart_all: AutoRestart(false),
        window_mode: WindowMode::Headless,
        measure: None,
    };
    // Every thread's context is made in the share group of this one.
    let gl = OffscreenGlContext::new(16, 16)?;
    // The state is kept in memory, the scenes are loaded by TestLoader (a real one loads patches and shaders).
    let ports = Ports { store: Arc::new(MemoryStore::default()), sources: Arc::new(TestLoader), outputs: Arc::new(recording_outputs), config: None, timelines: Arc::new(MemoryTimelines::default()), windows: Arc::new(NoWindows), wizard: None, log: |_| vec![], gl: gl.share_group() };
    let switcher = Switcher::start(config, Arc::new(catalog), ports)?;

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
