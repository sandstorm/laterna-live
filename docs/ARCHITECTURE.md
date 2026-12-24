# Architecture: towards deep modules

**Status: proposal, second version of 2026-12-24. The owner's comments on the first version are worked in (marked
"owner:"). Sections 2 and 3 describe what is true today. The rest is the target and the way there; it becomes binding when
the owner has decided the open points in section 11.**

This document says how the Rust code in `player/` is cut into modules, why, and what changes next. It follows John
Ousterhout's *A Philosophy of Software Design* (APoSD): a module is **deep** when its interface is small compared to what
it does for its caller.

## 1. What we want (owner, 2026-12-24)

1. **The owner can understand it.** One place says how a thing behaves. Not three files in two crates.
2. **Others can contribute** (the project becomes open source) without knowing all of it.
3. **Agents change it safely:** little context to load, and the compiler says when a boundary is crossed.

What that means for the code (owner):

- **Deep modules.**
- **Cohesive modules:** what is in a module belongs together. Section 9 says how we measure it.
- **Every crate has a proper README,** as the algo crates have now.
- **Useful substructures inside a crate:** the entry point is at the top, what is nested is in subfolders. Not many files
  side by side.
- **Value objects** for what a thing is named by and measured in. **One word per concept,** so that nothing is mapped.

Building faster is not a goal. There are no hard size limits and no tests for sizes ("smaller is good" is a direction,
not a rule). The unit with a small interface is a **crate where it carries**, else a folder.

## 2. The crates today

A crate depends only on groups above it in this table. Cargo enforces that.

| Group | Crates | What it is |
| --- | --- | --- |
| algo | `-algo-frametime`, `-keyframes`, `-camera`, `-audio-beat`, `-audio-levels`, `-audio-spectrum` | Pure maths. No crate of ours below. |
| base | `-base-gl`, `-base-media` | What any audio and video program needs: GL contexts, images, sound, video. |
| source | `laterna-source`, `-source-cables`, `-source-isf`, `-source-shadertoy` | The `Source` trait and the kinds of scenes. |
| core | `laterna-core` (9,000 lines) | The show as data, `Command` in, `Snapshot` out, the ports. No threads, no GL. |
| core | `laterna-switcher` (19,500 lines) | The engine: threads, GL, sound devices. Plays a show. |
| store, io, control | `-store-folder`; `-io-decklink`, `-io-syphon`; `-control-web`, `-apc`, `-speed-editor`, `-editor`, `-renders` | Adapters. They know `laterna-core`, never the switcher, never each other. |
| binary | `laterna` (`player/src`), `laterna-render` (`player/dev`) | Wiring and the main thread. |

Inside `laterna-switcher` the modules have an order without circles (in its `lib.rs`):
`clock`, `timing`, `frames` < `playing` < `render` < `source` < `sound` < `show` < `outputs` < `me` < `multiview` < `switcher`.

## 3. What is not deep yet

Found on 2026-12-24 by reading the interfaces, the module heads and the imports of both crates.

| # | Finding | Where | Owner |
| --- | --- | --- | --- |
| F1 | **One concept lies in several places.** The cut between core and switcher is "has threads" against "has none", so a concept's data is in core and its rules are in the switcher. | Timeline: `laterna-core/src/show/timeline/`, `laterna-switcher/src/switcher/timelines.rs` (551 lines), `laterna-switcher/src/playing/timelines.rs`. Music: `show/state/music.rs`, `switcher/music.rs`, `playing/music.rs`. An ME: `me/transition.rs`, `me/dsk_state.rs`, `me/automix.rs`. | "not sure this cut is a good idea" → sections 5 and 6 |
| F2 | **`Show` is a bag.** Eleven public `Arc` fields; `switcher/` alone reaches into it 97 times. It hides nothing. | `laterna-switcher/src/show/show.rs` | "this is bad" → 7.3 |
| F3 | **Two ways to change the state.** A general `change(closure)` beside about twenty named setters. | `laterna-core/src/show/state/live.rs` | "a single way; maybe based on commands (CQRS)" → R4, 7.2 |
| F4 | **Ids as text.** 91 signatures take `id: &str` or `me: &str`, 99 take `SceneId` or `MeName`. | both crates | "value objects!" → R5, 7.1 |
| F5 | **One word, several meanings.** "Surface" is a distributor in the routing, a window's GL surface, and a hardware controller. `show`, `timelines`, `music` and `outputs` name several modules each. | section 8 | "a single word per concept, less mapping" → R6 |
| F6 | **A layer that only passes on.** Every `SceneCommand` variant is mapped to one method of `Controls` by the command loop. | `switcher/commands.rs`, `values` | "bad" → 7.2 |
| F7 | **Many files side by side.** A reader does not see which file is the way in. | `me/` 25 files, `switcher/` 22, core `show/` 18, `show/state/` 16, `-control-web/src` 16, `-control-editor/src` 14 | new, from the owner's rule → R9, 7.5 |
| F8 | **READMEs.** All 22 crates have one with Core Idea, Input and Output. Five have no part headed as an example. | `-algo-audio-beat`, `-algo-audio-levels`, `-control-speed-editor`, `-io-decklink`, `-io-syphon` | new → R10 |

What is already deep, and the pattern to repeat:

- `SwitcherHandle` (`laterna-core/src/api/handle.rs`): two methods, `send` and `snapshot`. The channel and the swapped
  snapshot are hidden completely.
- `sound/` in the switcher: 2,200 lines behind one `start`.
- `me/transition.rs` and `me/dsk_state.rs`: rules without a single import of ours, tested without GL.

## 4. The rules

- **R1. A concept lies in one place:** its value objects, its data, its commands, its rules, its view, its tests. We cut
  by concept (timeline, music, mixing, routing, colour, controls), not by "data here, rules there" and not by when the
  code runs.
- **R2. One thread changes the show; the others read what it published** (section 5). Rules take the show clock's
  seconds as an argument, have no lock, start no thread and know no GL and no device.
- **R3. A thread gets readers of what it reads,** never the thing that can be changed (7.3). This replaces the first
  version's "parts".
- **R4. One way to change a thing: its commands.** A concept takes its commands in one function and gives its view;
  setters are private (7.2).
- **R5. Value objects:** what a thing is named by or measured in is a type (`SceneId`, `MeName`, `DskId`, `BankId`,
  `Brightness`). Text and bare numbers only at the edges (JSON, files, the log). They lie in a folder `values/` of their
  concept; those every concept uses in one place (7.5).
- **R6. One word, one meaning,** in every layer, from the JSON to the page. Nothing is mapped from one name to another
  (section 8).
- **R7. A boundary is a crate where it carries:** the dependency goes one way, and somebody outside benefits from the
  small interface (an adapter, a contributor, a test). Else it is a folder.
- **R8. No layer that only passes on.** Where caller and callee have the same shape, one of them goes.
- **R9. The entry point is at the top, the rest in subfolders.** A crate's `src/` holds `lib.rs` and folders; a folder
  holds its `mod.rs`, at most a few files that are its interface, and folders. `mod.rs` says in its head comment what the
  folder is for and exports what is public; nobody imports past it.
- **R10. Every crate has a README** in the algo crates' shape: the field in brief, Core Idea, Input, Output, an example
  that runs. A folder that is a module of its own says the same in the head of its `mod.rs`.

## 5. Do the rules need threads? (owner: "not sure; do we need thread support in some places or not?")

Looked at on 2026-12-24: who writes and who reads the show's state.

- **Writers: one.** Every call that changes `laterna_core::show::state::State` comes from the command loop's thread
  (`switcher/commands.rs`, `switcher/desk.rs`, `switcher/music.rs`, and `show/controls/`, which only the loop calls).
  No ME, no sound thread and no adapter writes it. Adapters send a `Command`.
- **Readers: several threads.** The MEs and the source threads read `State::per_frame()` in every frame; the sound reads
  the sound outputs and the music; the tracks read `LiveTimelines`.
- **What the state does for them today:** `State` holds a `Mutex<Arc<ShowState>>` and an `ArcSwap<PerFrame>`; the
  timelines and the music are published by hand into `LiveTimelines` and `LiveMusic` (two more `ArcSwap`s).

So thread support is needed in exactly one kind of place: **handing a finished value from the one writer to the
readers.** The rules themselves need none. After:

```rust
// the one writer: plain data, no lock (in the concept's crate or folder)
pub struct Timelines { … }
impl Timelines {
    pub fn command(&mut self, scene: &SceneId, command: TimelineCommand, now: ShowSeconds) -> Result<(), Refusal>
    pub fn playing(&self) -> Arc<PlayingTimelines>      // what the readers get: built whole, never changed
}

// the engine: one small type for every hand-over, in place of State's Mutex and three ArcSwaps written by hand
pub struct Published<T>(Arc<ArcSwap<T>>);
impl<T> Published<T> {
    pub fn set(&self, value: Arc<T>)        // the command loop, after a command
    pub fn reader(&self) -> Reader<T>       // handed to a thread when it starts
}
impl<T> Reader<T> { pub fn get(&self) -> Arc<T> }   // never waits
```

What cannot be so simple, and stays in the engine with its threads: the sound files read from disk (`playing/songs/`),
the beat heard from the sound input (`playing/beat/`), a scene on its own thread (`source/`).

## 6. Where a concept lives: checked on the timeline

The rule "a timeline on program cannot be edited" is in the switcher today, `switcher/timelines.rs`:

```rust
impl Running {
    fn locked(&self) -> bool {
        self.on_air && !self.unlocked
    }
}

impl Timelines {
    /// Carries out `command` on the timeline `scene`; `now`: the show clock's seconds.
    pub(super) fn command(&mut self, scene: &SceneId, command: TimelineCommand, now: f64) -> Result<(), String> { … }
}
```

Where a timeline is on the show clock (`Transport`) lies in `playing/timelines.rs`, what a timeline is in
`laterna-core/src/show/timeline/` (seven files), its commands in `laterna-core/src/api/command/timeline.rs`, its view in
`api/timeline_view.rs`, its store port in `ports/`. Six places for one concept.

### Way B: a crate for the concept (owner: "makes sense if this works properly")

Checked: what the timeline's code uses of the rest of `laterna-core` today.

| It uses | From | That in turn uses |
| --- | --- | --- |
| `SceneId`, `PresetSlot`, `DskId` | `show/ids.rs` | nothing |
| `MeName` | `show/config.rs` | only the name is needed |
| `Harmony` | `show/color_wheel.rs` | `show/hue.rs`, `laterna-source` |
| `Values`, `Animations`, `Preset`, `PRESETS` | `show/state/values.rs`, `animation.rs`, `scene_controls.rs` | each other, `color_wheel`, `ids`, `laterna-source` |
| `ChannelOutputs` | `show/state/sound_outputs.rs` | nothing |
| `linked_file` | `show/state/song_folders.rs` | nothing |

Nothing of it uses the timeline back. **So it works,** with one crate of value objects below it:

```
player/crates/laterna-show-values/        what every concept names things by: no rules, no state
  src/lib.rs
  src/ids/          SceneId, MeId, MeName, DskId, BankId, PresetSlot
  src/colour/       Hue, Harmony (hue.rs, color_wheel.rs of today)
  src/controls/     Values, Animation, Preset
  src/sound/        ChannelOutputs, the names of linked sound files
  depends on: laterna-source (ParamValue), serde

player/crates/laterna-show-timeline/      everything about timelines
  README.md         timelines in brief, Core Idea, Input (TimelineCommand), Output (TimelineView, PlayingTimelines), an example
  src/lib.rs        pub use: Timeline, TimelineEdit, TimelineCommand, TimelineView, Timelines, TimelineStore, PlayingTimelines
  src/timeline/     timeline.rs track.rs clip.rs song.rs keyframes.rs beat_grid.rs     (core: show/timeline/)
  src/edit/         TimelineEdit and what refuses one                                  (core: show/timeline/edit.rs)
  src/running/      Timelines, Transport, the lock, the refusals                       (switcher: switcher/timelines.rs, playing/timelines.rs)
  src/api/          TimelineCommand, TimelineView, TimelineStore                       (core: api/command/timeline.rs, api/timeline_view.rs, ports/)
  depends on: laterna-show-values, laterna-source, serde

laterna-core        Command { …, Timeline(SceneId, laterna_show_timeline::TimelineCommand) }: the sum of the concepts' commands
laterna-switcher    self.timelines.command(&id, command, now)?;  playing.timelines.set(self.timelines.playing());
laterna-store-folder   implements laterna_show_timeline::TimelineStore
```

- A reader, a contributor or an agent who works on timelines reads one crate with one README.
- Cargo says what a timeline may know. It cannot reach the mixer or the routing by accident.
- The price: two more crates now, and a group `show` with perhaps six in the end (`-values`, `-timeline`, `-music`,
  `-mixing`, `-routing`, `-controls`). `laterna-core` becomes what composes them: `Command`, `Snapshot`, `SwitcherHandle`,
  the ports that belong to no single concept.
- Not checked by building it: the table above is from the `use` lines. `Timelines` also looks for sound files through
  `switcher/song_finder.rs`, which runs a thread; that part stays in the engine and is handed what to look for.

### Way A: the same folders inside `laterna-core`

The tree above as `laterna-core/src/timeline/` and `laterna-core/src/values/`. One crate less to name; the boundary is a
`mod.rs` and this document instead of Cargo.

### Way C: the rules stay in the switcher, gathered in `laterna-switcher/src/rules/`

The smallest change. A concept still lies in two crates.

### Recommendation (changed after the owner's comments and the check)

**Way B, with the timeline as the pilot.** Its dependencies go one way, and the first version's worry (that it might
not carry) is checked. After the pilot we know what a concept crate costs and decide for music, mixing, routing and
controls one at a time. A concept whose dependencies do not go one way stays a folder (way A): in `laterna-core`,
`config`, `route` and `surface` use each other today, and so do `state`, `banks` and `palette`.

## 7. Concrete changes, with today's code

### 7.1 Value objects (F4, R5)

Today, `laterna-core/src/show/state/live.rs`:

```rust
pub fn set_look(&self, id: &str, look: SceneLook)
pub fn set_bank(&self, me: &str, bank: usize)
pub fn set_palette(&self, me: &str, palette: Option<Palette>)
pub fn set_selected(&self, id: Option<SceneId>)          // the only one with a type
```

and at the caller, `laterna-switcher/src/switcher/commands.rs`:

```rust
show.state.set_look(scene.as_str(), look);
return self.show.state.set_palette(me.as_str(), Some(palette));
```

Both arguments are text: swapping an ME's name and a scene's id compiles. After:

```rust
pub fn set_look(&self, scene: &SceneId, look: SceneLook)
pub fn set_bank(&self, me: &MeName, bank: BankId)
pub fn set_palette(&self, me: &MeName, palette: Option<Palette>)
```

The same for `Controls` in the switcher (`set_param(&self, id: &str, name: &str, value)`, ten setters), for
`Cmd::Saved { scene: String, … }` in `me/handle.rs`, and for bare numbers that mean something: the show clock's seconds
(`now: f64` → `ShowSeconds`), a preset's slot (`slot: usize` → `PresetSlot`, which exists). A control's name becomes
`ControlName`.

### 7.2 One way to change a thing: its commands (F3, F6, R4, R8; owner: "maybe CQRS")

The show is CQRS in its outer shape already: `Command` in, `Snapshot` out, `SwitcherHandle` has nothing else. Inside it
is not. Today the command loop translates each command into a setter, and uses two kinds of setter side by side
(`switcher/commands.rs`):

```rust
match command {
    SceneCommand::SetValue { name, value } => controls.set_param(id, &name, value),
    SceneCommand::Hue { name, pos } => controls.set_hue(id, &name, pos),
    SceneCommand::SetAnimation { name, animation } => controls.set_animation(id, &name, animation),
    … seven more, one method each
}
…
ShowCommand::SetArrangement { arrangement } => show.state.set_arrangement(arrangement),
ShowCommand::SetSoundOutputs { outputs } => show.state.change(|state| state.clone().with_sound(outputs)),
```

After: every concept has the same two sides, and the command loop only routes.

```rust
// the write side: the only way to change it
impl Controls  { pub fn command(&mut self, scene: &SceneId, command: SceneCommand) -> Result<(), Refusal> }
impl Timelines { pub fn command(&mut self, scene: &SceneId, command: TimelineCommand, now: ShowSeconds) -> Result<(), Refusal> }
impl Music     { pub fn command(&mut self, command: MusicCommand, now: ShowSeconds) -> Result<(), Refusal> }

// the read side: what the snapshot and the reading threads get
impl Timelines { pub fn view(&self, now: ShowSeconds) -> Vec<TimelineView>;  pub fn playing(&self) -> Arc<PlayingTimelines> }
```

```rust
// laterna-switcher, the command loop
match command {
    Command::Scene(scene, command) => self.controls.command(&scene, command),
    Command::Timeline(scene, command) => self.timelines.command(&scene, command, now),
    Command::Music(command) => self.music.command(command, now),
    …
}
```

`State::change`, the twenty setters and `State::start_measuring` go. `Timelines::command` exists in this shape today;
it is the model. What we do **not** take from CQRS: no event log, no separate read database. The state is small and is
kept whole in `state.json`.

### 7.3 Readers in place of the bag (F2, R3; owner: "not sure about parts, investigate")

Investigated. The three `…Parts` of today are smaller bags, not interfaces:

```rust
pub struct MeParts    { pub catalog: Arc<Catalog>, pub state: Arc<State>, pub sources: Arc<SourceRegistry>, pub costs: Arc<Costs>, pub beat: Arc<Beat>, pub timelines: Arc<LiveTimelines> }
pub struct TrackParts { pub catalog: Arc<Catalog>, pub state: Arc<State>, pub beat: Arc<Beat>, pub timelines: Arc<LiveTimelines>, pub songs: Arc<Songs>, pub loader: Arc<dyn SourceLoader> }
pub struct SoundParts { pub state: Arc<State>, pub playing: Playing, pub sound: Arc<SoundStatus> }
```

Each carries the whole `Arc<State>`: an ME's thread could call every setter of the show, and only reading the ME's code
shows that it does not. "Parts" names how the struct is made, not what it is for. So the first version's rule is
withdrawn. With one writer (section 5) the bag dissolves by itself:

```rust
// the command loop owns what changes; nobody else can reach it
struct Desk { controls: Controls, timelines: Timelines, music: Music, mixing: Vec<MeMixing>, … }

// a thread is started with readers of what it reads, by name
me::start(MeReads { per_frame: Reader<PerFrame>, timelines: Reader<PlayingTimelines>, beat: Reader<BeatNow>, … }, …)
sound::start(SoundReads { outputs: Reader<SoundOutputs>, music: Reader<PlayingMusic>, timelines: Reader<PlayingTimelines> }, speakers)
```

`Show` in the switcher goes; what is left of it is the function that builds the `Desk` and the readers.

### 7.4 The engine in crates (R7)

The sound is the first candidate, because its interface is already small (`start(…, speakers) -> SoundThreads`).
Candidates in the order of the switcher's modules: `playing` (1,600 lines), `sound` with the songs' loader (2,200),
`source` (2,000: a scene on its own thread), `outputs` (1,500). `me`, `multiview` and the command loop stay
`laterna-switcher`. Each is cut only when its uses of the others are few and one way; `source` uses `render::mixer`
today, which has to be decided first.

### 7.5 Folders: the entry point at the top (F7, R9)

`laterna-core/src/show/` today, 18 files and 2 folders side by side:

```
automix.rs banks.rs brightness.rs catalog.rs color_wheel.rs config.rs costs.rs hue.rs ids.rs output_window.rs
palette.rs restart.rs route.rs section.rs settings.rs surface.rs transition_bar.rs mod.rs   state/ (16 files)   timeline/
```

After (with way B the first two lines are crates of their own):

```
values/        ids/  colour/ (hue, color_wheel, palette)  brightness.rs  section.rs  transition_bar.rs
timeline/      …
routing/       mod.rs   route.rs  surface.rs  output_window.rs  restart.rs (Drastic)
installation/  mod.rs   config.rs  settings.rs  catalog.rs  banks.rs
mixing/        mod.rs   on_air.rs  automix.rs  (and from the switcher: transition, dsk_state)
controls/      mod.rs   scene_controls.rs  scene_look.rs  animation.rs  values.rs  buttons.rs
music/         mod.rs   music.rs  song_folders.rs  sound_outputs.rs
state/         mod.rs   show_state.rs  per_frame.rs  lenient.rs  (the whole, kept in state.json)
```

`laterna-switcher/src/me/` today has 25 files. After: `mod.rs` (start an ME), `frame_loop.rs` (its loop, the way in),
and folders `program/` (program, transition, loading, act), `keys/` (dsks, dsk_state, timeline_keys), `picture/`
(feeds, compose, multiview_tiles, present), `pace/` (pacing, health, drop_cause, warnings), `automix/`. The exact
grouping is made when the step is done, by what uses what.

## 8. Names (F5, R6): proposal, nothing is renamed before the owner agrees

| Today | Means | Proposed |
| --- | --- | --- |
| `Surface` (`laterna-core`, `show/surface.rs`) | a distributor in the routing: one feed to several outputs | stays `Surface` |
| `OutSurface` (`laterna-switcher`, `outputs/surface.rs`) | a window of the show that a thread presents to | `PresentedWindow` |
| `SurfaceView` (`laterna-core`, `api/command/surface.rs`) | what a hardware controller shows of itself | `ControllerView` |
| "control surface" in comments; `player/src/wiring/surfaces.rs` | what operates the show: page, APC, Speed Editor | "controller"; `wiring/controllers.rs` |
| `laterna_switcher::show::Show` beside `laterna_core::show` | the show's parts while it runs | goes (7.3) |
| `laterna_switcher::switcher::Switcher` | the engine as the binary holds it | `laterna_switcher::Switcher` (exported at the root) |
| `switcher/outputs.rs` beside `outputs/` (switcher), `wiring/outputs.rs` (binary) | the command loop's output commands; the `OutputFactory` | `switcher/output_commands.rs`; `wiring/output_factory.rs` |
| `timeline::Timeline`, `switcher::Timelines`, `playing::LiveTimelines` | one timeline; all of them with their rules; what the readers get | `Timeline`, `Timelines`, `PlayingTimelines`, in one crate |
| `state::Music`, `switcher::MusicPlayer`, `playing::LiveMusic` | the playlist kept; its rules; what the readers get | `Playlist`, `Music`, `PlayingMusic`, in one place |
| `MeParts`, `SoundParts`, `TrackParts` | what a thread gets | `MeReads`, `SoundReads`, `TrackReads` (7.3) |
| `id: &str`, `me: &str`, `now: f64` | a scene, an ME, the show clock's seconds | `scene: &SceneId`, `me: &MeName`, `now: ShowSeconds` (7.1) |

## 9. Measuring cohesion (owner: "can we somehow measure this?")

Yes, roughly, from the `use` lines and the `pub` words. A report, not a test: `mise r arch:report` (a TypeScript tool,
no packages) prints one line per crate and per folder that is a module:

| Number | What it says | Good is |
| --- | --- | --- |
| **inside share:** of all names the folder's files use from our code, the share that lies in the folder itself | cohesion: the files work with each other | high |
| **surface:** public items of all items, and how many of the public ones somebody outside really uses | depth: little shown, and what is shown is needed | low, and all used |
| **fan-out / fan-in:** modules it uses, modules that use it | coupling, and who breaks when it changes | few out |
| **scatter of a concept:** for a word (Timeline, Music, Route), the folders with a type or file of that name | R1: a concept in one place | 1 |
| **files side by side** per folder | R9 | few |

The numbers have no limits. The report is run before and after a step and both go into the commit message, so a step
shows what it made better. The tool does not exist yet (step 1).

## 10. The way there

Every step moves or renames and changes no behaviour, `cargo test --release` passes after it with no warnings, and it
goes to `main` on its own.

| Step | What | Finding |
| --- | --- | --- |
| 1 | The report of section 9, and the dependency test below | |
| 2 | Value objects everywhere in `State`, `Controls`, `Cmd` (7.1) | F4 |
| 3 | The names of section 8 that the owner agreed to | F5 |
| 4 | **The pilot:** `laterna-show-values` and `laterna-show-timeline` (section 6, way B), with README | F1 |
| 5 | Commands as the one way in: `Controls::command`, `Music::command`; `State`'s setters go (7.2) | F3, F6 |
| 6 | `Published` and readers; `Show` and the `…Parts` go (section 5, 7.3) | F2 |
| 7 | The other concepts, one at a time, as a crate or a folder: music, mixing (with `transition`, `dsk_state`, automix), controls, routing | F1 |
| 8 | Folders with the entry point at the top in every crate (7.5); the five READMEs get their example | F7, F8 |
| 9 | The engine's parts as crates where it carries (7.4) | |

**The dependency test** (owner 2026-12-24: yes; no sizes): one test in `player/` (`tests/architecture.rs`) reads the
`Cargo.toml` files and the `use` lines and checks:

1. **Groups:** a crate depends only on groups above it (section 2); `control`, `io` and `store` crates never on
   `laterna-switcher` or on another crate of their group.
2. **The switcher's order:** a module uses only modules before it (test code aside).
3. **Rules are pure:** the crates and folders that hold rules name no `std::thread`, no `Mutex`, no `laterna_base_gl`.
4. **Nobody imports past a `mod.rs`** of another crate's folder that exports what is public (R9).

An exception is a line in a list in the test, with what ends it. The lists only shrink.

## 11. For the owner to decide

- **D1. The pilot:** `laterna-show-values` and `laterna-show-timeline` as crates (way B, recommended), or the same as
  folders in `laterna-core` (way A).
- **D2. The names** of section 8, above all `PresentedWindow`, `ControllerView`, `PlayingTimelines`, `Playlist`,
  `…Reads`, `ShowSeconds`; and the group's name `show` for the concept crates.
- **D3. Commands as the one way in** (7.2), without an event log: is that what "CQRS" was meant to be?
- **D4. One writer** (section 5) as a rule: no thread but the command loop ever changes the show.
- **D5. Where to go for a contribution.** Not decided. Until it is, the three places meant for it get a short guide each
  in their README: a controller (`laterna-control-speed-editor` is the smallest), an output (`laterna-io-syphon`), a
  source (`laterna-source-shadertoy`).
- **D6. `CLAUDE.md`:** its long paragraph on every crate goes when this document is agreed; it then points here, and each
  crate's README and `lib.rs` say what is inside.
