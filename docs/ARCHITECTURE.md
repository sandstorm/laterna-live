# Architecture: towards deep modules

**Status: agreed by the owner on 2026-12-24 ("Konzept OK"), after two rounds of comments (marked "owner:"). Sections 2 and 3
describe what was true on that day; the rest is the target and the plan. Section 11 says what is decided and what is
open. Whoever does a step of section 10 marks it done there, with the date.**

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
  code runs. **Almost all of a feature in X and the rest in Y and Z is a smell:** whoever finds or is about to make one names
  the places and waits for the owner's judgement (owner, 2026-12-25).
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
  small interface (an adapter, a contributor, a test). Else it is a folder. **If the move makes the interface wider**
  (more is handed in, or exported) that is a red flag: count before and after, and the owner decides (2026-12-25).
- **R8. No layer that only passes on.** Where caller and callee have the same shape, one of them goes.
- **R9. The entry point is at the top; what stands on its own is in a subfolder.** `mod.rs` says in its head comment what the
  folder is for and exports what is public; nobody imports past it. **A subfolder only for something of its own behind a small
  interface** (owner 2026-12-25). Files that all work on one state (`impl Me`, `impl Desk`) stay side by side, however many:
  folders would only make their fields visible further, and splitting the state would scatter it.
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
player/crates/laterna-show-types/        what every concept names things by: no rules, no state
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
  depends on: laterna-show-types, laterna-source, serde

laterna-core        Command { …, Timeline(SceneId, laterna_show_timeline::TimelineCommand) }: the sum of the concepts' commands
laterna-switcher    self.timelines.command(&id, command, now)?;  playing.timelines.set(self.timelines.playing());
laterna-store-folder   implements laterna_show_timeline::TimelineStore
```

- A reader, a contributor or an agent who works on timelines reads one crate with one README.
- Cargo says what a timeline may know. It cannot reach the mixer or the routing by accident.
- The price: two more crates now, and a group `show` with perhaps six in the end (`-types`, `-timeline`, `-music`,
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

`laterna-switcher/src/me/` stays as it is, flat (owner 2026-12-25). It exports five names (`start`, `Cmd`, `MeHandle`, `MeReads`,
`MeSettings`), and its files work on the one `Me`. Looked at and left: folders; the scenes as a state of their own beside the
outputs (the ME's state in two places); the take's rules on `Program` (a take in two functions, one handing back what is still
to load). What minds its own business has a type of its own already: `Pacing`, `Health`, `Feeds`, `MultiviewTiles`, `Dsk`.

## 8. Names (F5, R6): proposal, nothing is renamed before the owner agrees

| Today | Means | Proposed |
| --- | --- | --- |
| `Surface` (`laterna-core`, `show/routing/surface.rs`) | a distributor in the routing: one feed to several outputs | stays `Surface` |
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
shows what it made better. The numbers before the work: `docs/agent-notes/arch-report-2026-12-24.md`.

## 10. The plan

Every step moves or renames and changes no behaviour. It is one commit (or a few), `cargo test --release` passes after it
with no warnings, and it goes to `main` on its own, so the owner can use the show from `main` at any time. Where a step
touches a type the page sees, `mise r ui:types` and `mise r ui:check` run too. The column "to try" says what the owner
checks on the hardware after it; nothing before step 4 can change what the show does.

A step that turns out to change behaviour, or that needs a rule of this document bent, stops and is asked about.

| Step | What | Finding | To try after it |
| --- | --- | --- | --- |
| 1 | The dependency test and the report | | |
| 2 | Value objects | F4 | |
| 3 | Names | F5 | the page loads, an output shows |
| 4 | The pilot: `laterna-show-types`, `laterna-show-timeline` | F1 | timelines: play, edit, lock on program, songs |
| 5 | Commands as the one way in | F3, F6 | controls, presets, colours, music |
| 6 | `Published` and readers | F2 | a whole show: MEs, sound, tracks |
| 7 | The other concepts | F1 | what the concept does |
| 8 | Folders and READMEs | F7, F8 | |
| 9 | The engine's parts as crates | | sound |

### Step 1: the dependency test and the report

- **1a (done 2026-12-24).** `player/tests/architecture.rs`: a crate depends only on groups above it; a module of the
  switcher uses only those before it; every module of the switcher has its place in the order.
- **1b (done 2026-12-24).** `tools/arch-report.ts` and the mise task `arch:report` (section 9): one line per crate and per folder with a
  `mod.rs`. Its first output, the numbers before the work, is `docs/agent-notes/arch-report-2026-12-24.md`.

### Step 2: value objects (7.1)

One commit per line; each changes signatures and their callers only.

- **2a (done 2026-12-24).** `laterna-core` `State` and `ShowState`: `id: &str` → `scene: &SceneId`, `me: &str` → `me: &MeName`,
  `bank: usize` → `BankId`, `selected() -> Option<SceneId>`. With them, because they
  hold the same ids: `Scene::id`, `PerFrame`, a source's name, the parameters of `Controls` and what an ME compares scenes by.
- **2b (done 2026-12-24).** `laterna-switcher` `Controls` (ten setters and the readers beside them), `SourceRegistry`, `Costs`.
- **2c (done 2026-12-24).** `me::Cmd` and `MeHandle`, `linked`, the snapshot's builders (`publish`).
- **2d (done 2026-12-24).** New value objects: `ShowSeconds` (the show clock's seconds; today `now: f64`), `ControlName`. They are made
  where the text or number enters (`command_json`, the clock) and unwrapped where it leaves.
- **Done when** the count of `id|scene|me: &str` in core and switcher (91 today) is only what stands at an edge, each
  with a reason. (2026-12-24: 15 left, all of them helpers of tests that take text for short.)

### Step 3: names (section 8) (done 2026-12-24)

One commit per row of the table, by search and replace: `OutSurface` → `PresentedWindow`; `SurfaceView` →
`ControllerView` (the page's generated types change with it: `ui:types`, `ui:check`, `ui:build`); "control surface" →
"controller" and `wiring/surfaces.rs` → `wiring/controllers.rs`; `laterna_switcher::Switcher` at the root;
`switcher/outputs.rs` → `output_commands.rs`, `wiring/outputs.rs` → `output_factory.rs`. The rows on timelines, music
and `…Reads` are done in the steps that move those types (4, 6, 7).

### Step 4: the pilot (section 6, way B)

The group `show` is new in the dependency test: below `core`, above `source`; adapters may depend on it.

- **4a. `laterna-show-types`.** (done 2026-12-24; with them `SoundOutputId`, which `ChannelOutputs` is made of, and
  `ShowSeconds` of step 2d) From `laterna-core`: `show/ids.rs`, `MeName` (out of `show/config.rs`), `show/hue.rs`,
  `show/color_wheel.rs`, `show/state/values.rs`, `animation.rs`, `Preset` (out of `scene_controls.rs`), `ChannelOutputs`
  (out of `sound_outputs.rs`), `linked_file`. Feature `ts` as core has it. `laterna-core` exports them under their old
  paths for this commit only.
- **4b.** (done 2026-12-24) The imports in every crate name `laterna_show_types`; core's old paths go. (Owner 2026-12-24: the control
  data `Values`, `Animation`, `Preset` lie here for now; whether "controls" becomes a concept of its own is decided in
  step 7.)
- **4c. `laterna-show-timeline`, the data.** (done 2026-12-24; `MemoryTimelines` went with its port, as `testing/`;
  `EditedView` stays in core with `ShowCommand::EditTimeline`) `laterna-core/src/show/timeline/` as `timeline/` and `edit/`; then
  `TimelineCommand` (`api/command/timeline.rs`), `TimelineView` (`api/timeline_view.rs`) and the port `TimelineStore`
  as `api/`. `laterna-core`'s `Command` and `Snapshot` name them; `laterna-store-folder` implements the port from there.
- **4d. The rules.** (done 2026-12-24; the singular is `PlayingTimeline`; `LiveTimelines` stays in the switcher until 6a, as
  what hands `PlayingTimelines` to the threads, with the show clock and the timelines that may play soon) `Transport` out of `laterna-switcher/src/playing/timelines.rs`; then `Timelines`
  (`switcher/timelines.rs`) with its tests as `running/`. Two things are cut first, each a commit of its own inside the
  switcher: `Timelines` returns what the readers get (`playing()`) and the command loop publishes it; the search for
  sound files (`song_finder`, a thread) is handed what to look for (`song_search()`, as today) and stays in the
  switcher. `LiveTimelines` becomes `PlayingTimelines`.
- **4e.** (done 2026-12-24) The crate's README in the algo crates' shape, with an example that runs as a doc test: a timeline, a `Play`,
  a refused edit on program.
- **Done when** "timeline" has scatter 1 in the report apart from the engine's readers, and the crate names no
  `std::thread`, no `Mutex`, no `laterna_base_gl` (rule 3 of the test, switched on for it).
- **After it the owner decides** whether the other concepts follow as crates (step 7) or as folders.

### Step 5: commands as the one way in (7.2)

- **5a.** (done 2026-12-24; what an ME that keeps its colours changes instead stays in the command loop: it depends on
  the active ME) `Controls::command(&SceneId, SceneCommand)`; its setters private; `Desk::values` goes.
- **5b.** (done 2026-12-24; `LiveMusic` becomes `PlayingMusic` with 6a) `Music::command` (today `MusicPlayer`), in the shape of `Timelines::command`.
- **5c.** (done 2026-12-24) `State::change` is private: each concept hands over its finished value (`set_controls`,
  `set_beat`, `set_sound_outputs`, `set_song_folders`, beside the setters there were). Commands of their own the
  concepts get in step 7, with their crates (owner 2026-12-24: "as long as the commands are tidy in the end"); one
  command type for all of `State` now would only pass on (R8).
- **5d.** (done 2026-12-24: `FolderStore::for_measuring`) The measuring run gets a state that keeps nothing; `start_measuring` and `stop_measuring` go.

### Step 6: `Published` and readers (section 5, 7.3)

- **6a.** (done 2026-12-24; in laterna-core beside `State`, which publishes `PerFrame` itself, so that no change can be
  forgotten)
  `Published<T>` and `Reader<T>`; `PlayingTimelines`, `PlayingMusic` and `PerFrame` go through
  them (three `ArcSwap`s by hand today).
- **6b.** (done 2026-12-24; `LiveTimelines` went with it: the clock, the timelines and those that are near are read by
  name) The sound first, as the smallest: `SoundReads` in place of `SoundParts`, no `Arc<State>` in it.
- **6c.** (done 2026-12-24; what was on an ME last it gets when it starts; the buttons and the audio gains are in
  `PerFrame`) The tracks (`TrackReads`), then the MEs (`MeReads`).
- **6d.** (done 2026-12-24) `Switcher::start(config, catalog, ports)`, the `Store` and the `SourceLoader` among the `Ports`;
  tests of the threads have a `TestShow`. `Controls` and `Music` hold the `State` with the loop until their concepts own
  their part of it (step 7); a new source reads its scene's values on the thread that asks for it. The command loop owns what changes (`Desk { controls, timelines, music, … }`); `Show` goes; the binary gets
  what it reads of it from the `Snapshot` or a reader.
- **Rule 3 of the test** then holds for `State` too: no `Mutex` in it.

### Step 7: the other concepts, one at a time

**Done, for each,** when it changes only by its own commands: its setters on `State` (step 5c) are gone, and in the end
`State` has none.

For each: what it uses and who uses it (the report), then a crate if that goes one way, else a folder in
`laterna-core`. In this order, the simplest first:

1. **music:** `Playlist`, `Music`, `PlayingMusic` (core `show/state/music.rs`, switcher `switcher/music.rs`, `playing/music.rs`).
   - **1a.** (done 2026-12-24) Cut free inside the switcher: `Music` owns its `Playlist` (`State` only keeps a copy of it,
     `keep_music`, as it does with the timelines' positions; `change_music` and `set_music_position` are gone), knows its
     files through the port `MusicFiles`, and the command loop publishes `playing()`.
   - **1b.** (done 2026-12-24) The crate `laterna-show-music`: `playlist/` (`Playlist`, `SoundOutputs`), `api/`
     (`MusicCommand`, `MusicView`, `MusicFiles`), `running/` (`Music`, `PlayingMusic`). `SongFolders` stays in core: the
     timelines use them as much. The outputs are set whole by a `SettingsCommand` (5):
     the player only reads them.
2. **mixing:** `MeOnAir`, automix, and from the switcher `me/transition.rs`, `me/dsk_state.rs`, `me/automix.rs`.
   - **2a.** (done 2026-12-25) `Palette` and `chance` in `laterna-show-types` (the controls and the animations use them as
     much); `State::set_on_air`, `set_brightness` and `set_palette` are gone: the command loop makes the finished `MeOnAir`,
     `State::keep_me` keeps it.
   - **2b.** (done 2026-12-25) The crate `laterna-show-mixing`: `api/` (`MeCommand`, `DskCommand`, what an ME shows of them), `settings/`
     (`TransitionRate`, `BarPosition`, `Brightness`, `Automix`), `on_air/` (`MeOnAir`), `running/` (`Transition`, `DskState`,
     `Automixer`). The ME's thread puts the three together: only it knows whether a scene is loaded. `MeView` stays in core:
     it has the ME's outputs and measurements too.
   - **2c.** (done 2026-12-25) The rest of automix too: `MeAutomix` says when and what (none of the last four, not while a
     timeline is on). It is an operator as the APC is one: the command loop (`switcher/automix.rs`) shows it the ME's view and
     sends its commands. The ME does not know it (owner). Its takes come up to a round of the loop (30 ms) and a frame later.
3. **controls:** `SceneControls`, `SceneLook`, buttons, palette, and the switcher's `controls/`.
   - (decided 2026-12-25) **No crate.** `Controls::command(scene, command)` is narrow and gets the rest itself; as a crate it would
     be handed the old controls, the parameters, the faders' colours, the palette and a random number, and give back a list of
     effects (R7). `controls/` stays in the switcher, "keep colours" with it. Done: what a scene's colours are now is one
     function (`colors_now`) for the picture and the display.
4. **routing** (done 2026-12-25: a folder, `show/routing/`, as `laterna-core` needs all of it; `config` is built on it and it no longer on `config`): `route`, `surface`, `output_window`, `restart`, with `config` and `settings` (they use each other: one
   crate or a folder).

5. **the state itself** (done 2026-12-25: no crate, it stays in `laterna-core` as every part of the show reads it): `State` has no setters.
   What an operator sets of the show (arrangement, looks, SEL, sound outputs, linked song folders) is one `SettingsCommand`,
   `State::command`. What another concept changes by commands of its own it only keeps: `keep_controls`, `keep_beat`,
   `keep_timeline_positions`, beside `keep_me` and `keep_music`. The bank an ME shows is not kept: it went to `OperatorSettings`.
   (owner 2026-12-25) After a `SettingsCommand` the command loop still tells the running sources of a look and looks for the
   songs of a folder: `State` would have to know both.

**Smells found beside the concepts** (owner 2026-12-25: change them), each a commit of its own:

- (done 2026-12-25) A new timeline is answered (`Answers::timeline`, POST /api/timelines), as a new folder of scenes is. The page
  looked for the error in the log.
- (done 2026-12-25) DeckLink devices are data (`devices()`: `Device`, `Mode`, `Pixels`), the text of `laterna devices` is made from
  them. Setup, the wizard and the shell completion each took the printed text apart.
- (done 2026-12-25) The DeckLink wizard asks in laterna-core's types (`WizardQuestion`, `WizardAnswer`), not in JSON.
- (done 2026-12-25) Nothing is decided by the text of an error: a DeckLink output that is taken says so (`in_use`, from the shim), and
  a command's family is found by serde's list of its names (`names` in `command_json`).
- (done 2026-12-25) How a source renders is one value, `SourceSettings`: the handle sets it, its thread takes it over whole. It was
  copied field by field from `SourceState` to `Renderer`.
- (done 2026-12-25) An ME's `warnings()` only reads; `note_troubled_scenes` logs and notes. What the operator set
  (`OperatorSettings`) is apart from what the show's other parts said (`Reported`).
- (done 2026-12-25) What a new routing restarts is decided by the server alone (`Drastic`, `Restart`); the page asks (`check`). It
  had the rule a second time (`drastic.ts`), and took each change apart into what is live and what waits.
- (done 2026-12-25) What an ME may be (how many, name, size, DSKs, frame rate) is checked in one place, `me_edit::check`, before
  anything is saved; its measures are `PictureSide` and `DskCount`. The page had the limits a second time (`meError`) and now
  shows the server's answer; show.json's writer had them as JSON.
- (done 2026-12-25) A routing request and its answer are enums: `RouteRequest` (`Adjust`, `Check`, `Apply`, `ApplyWithRestart`, of a
  `NewRouting`) and `RouteAnswer`. They were structs of three and five flags. Their JSON is that of the Web UI too: its
  `RoutingRequest` and `RoutingReply` only passed them on and are gone.
- (done 2026-12-25) A DeckLink output is a `DeckLinkSpec` (device, mode, `DeckLinkSignal`, psf) of `show/routing/`, not a text. It was
  taken apart in the adapter, twice in the wizard's run and in `Route`, which read ":1080p50" as another device than the adapter.
- (done 2026-12-25) `Route::trim` is a `Brightness`, `Route::open` an `Open`, `Surface::name` a `SurfaceName`; an ME's output
  `FadesWithFtb`, a Syphon output has a `SyphonName`, a `DeckLinkSpec` its `DeckLinkDevice`, `DeckLinkMode` and `Psf`.

### Step 8: folders and READMEs (7.5)

`laterna-switcher/src/me/` and `switcher/` stay flat (2026-12-25, R9): the files of the one work on `Me`, nine of the other on `Desk`,
and `switcher/` has its `setup/` and `measure/` in folders. Per crate one commit, where R9 asks for a folder: `laterna-control-web`, `laterna-control-editor`, `laterna-base-gl`, `laterna-source-isf`. Rule 4
of the test (nobody imports past a `mod.rs`) is switched on per crate. The five READMEs without one get an example.

- (done 2026-12-25) Rule 4 is in the test (`nobody_imports_past_a_folders_entry`), for all crates at once: a `mod.rs` that makes a file
  `pub mod` opens a way past itself. Left out: folders that only put parts side by side (`api/`, `show/`, `process/`, `wiring/`) and
  the ops. The eight files it found are private now; `hue` became a part of `laterna-show-types` of its own.
- (done 2026-12-25) `show/routing/` is reached at the folder: its files are private, `mod.rs` exports what is public. Its three `check`
  are `check_mes`, `check_routes` and `check_surfaces`.
- (done 2026-12-25) `laterna-control-web`, `-control-editor`, `-base-gl` and `-source-isf` looked at: no folder more is needed (R9).
  Base64 in `-control-editor` is the crate `base64`, not its own code.

### Step 9: the engine's parts as crates (7.4)

(owner 2026-12-25) **No crates: `playing` and `sound` stay in `laterna-switcher`**, and with them `source` and `outputs`, which
are tied closer to the rest. Their uses go one way (the order test holds that), but nothing would get simpler:

- The sound's way in is narrow as it is: `start`, `SoundReads`, `SoundStatus`.
- The interface would get wider (R7): `Loader`, `ShowTime` and more are `pub(crate)` today.
- One crate asks for the next: `sound` uses `playing`, `playing` the show's clock. The sound's tests use the switcher's test show.

**The dependency test's rules still to switch on:** 3 (rules are pure: no `std::thread`, no `Mutex`, no
`laterna_base_gl` in the concept crates, but for their `testing/`) with step 4, done; 4 (nobody imports past a `mod.rs`) with step 8, done.

## 11. Decided, and still open

Decided by the owner on 2026-12-24:

- The concept of this document.
- Way B with the timeline as the pilot; the value objects' crate is `laterna-show-types`, with the control data
  (`Values`, `Animation`, `Preset`) in it for now.
- `laterna-core` keeps its name and what it is: `Command`, `Snapshot`, `SwitcherHandle`, the ports, and what of the show
  is not a crate of its own yet. No start and end of the show in it.
- A dependency test, no sizes. Names may change, by the table of section 8.
- After the pilot: the other concepts become crates too, each looked at on its own in step 7.

Open:

- Whether "controls" is a concept of its own (step 7).
- **Where to go for a contribution.** Until decided, the three places meant for it get a short guide each in their
  README: a controller (`laterna-control-speed-editor` is the smallest), an output (`laterna-io-syphon`), a source
  (`laterna-source-shadertoy`).
- **`CLAUDE.md`:** its long paragraph on every crate goes when step 8 is done; it then points here, and each crate's
  README and `lib.rs` say what is inside.
