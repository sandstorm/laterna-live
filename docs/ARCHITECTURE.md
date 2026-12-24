# Architecture: towards deep modules

**Status: proposal of 2026-12-24, under review by the owner. Sections 1 to 3 describe what is true today. Sections 4 to 9
are the target and the way there; they become binding when the owner has decided the open points in section 10.**

This document says how the Rust code in `player/` is cut into modules, why, and what changes next. It follows John
Ousterhout's *A Philosophy of Software Design*: a module is **deep** when its interface is small compared to what it does
for its caller.

## 1. What we want (owner, 2026-12-24)

1. **The owner can understand it.** One place says how a thing behaves. Not three files in two crates.
2. **Others can contribute** (the project becomes open source) without knowing all of it.
3. **Agents change it safely:** little context to load, and the compiler says when a boundary is crossed.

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

| # | Finding | Where |
| --- | --- | --- |
| F1 | **One concept lies in several places.** The cut between core and switcher is "has threads" against "has none", so a concept's data is in core and its rules are in the switcher. | Timeline: `laterna-core/src/show/timeline/`, `laterna-switcher/src/switcher/timelines.rs` (551 lines), `laterna-switcher/src/playing/timelines.rs`. Music: `show/state/music.rs`, `switcher/music.rs`, `playing/music.rs`. An ME: `me/transition.rs`, `me/dsk_state.rs`, `me/automix.rs`. |
| F2 | **`Show` is a bag.** Eleven public `Arc` fields; `switcher/` alone reaches into it 97 times. It hides nothing. | `laterna-switcher/src/show/show.rs` |
| F3 | **Two ways to change the state.** A general `change(closure)` beside about twenty named setters. | `laterna-core/src/show/state/live.rs` |
| F4 | **Ids as text.** 91 signatures take `id: &str` or `me: &str`, 99 take `SceneId` or `MeName`. | both crates |
| F5 | **One word, several meanings.** "Surface" is a distributor in the routing, a window's GL surface, and a hardware controller. `show`, `timelines`, `music` and `outputs` name several modules each. | section 7 |
| F6 | **A layer that only passes on.** Every `SceneCommand` variant is mapped to one method of `Controls` by the command loop. | `switcher/commands.rs`, `values` |

What is already deep, and the pattern to repeat:

- `SwitcherHandle` (`laterna-core/src/api/handle.rs`): two methods, `send` and `snapshot`. The channel and the swapped
  snapshot are hidden completely.
- `sound/` in the switcher: 2,200 lines behind `start(SoundParts, speakers)`.
- `MeParts`, `SoundParts`, `TrackParts`, `Playing`: a part of the engine gets what it needs of the show, not the show.
- `me/transition.rs` and `me/dsk_state.rs`: rules without a single import of ours, tested without GL.

## 4. The rules

- **R1. A concept lies in one place:** its data, its rules, its tests. We cut by concept (timeline, music, mixing,
  routing, colour, controls), not by "data here, rules there" and not by when the code runs.
- **R2. Rules know no thread, no GL and no device.** They take the show clock's seconds as an argument and return what is
  to happen. The engine supplies time, threads, GL and devices, and nothing else.
- **R3. A part of the engine gets its parts, not the whole show:** a struct named `<Part>Parts`, built in one place.
- **R4. One way to change a thing.** A module offers named operations; the general way in is private.
- **R5. What a thing is named by is a type:** `SceneId`, `MeName`, `MeId`, `DskId`. Text only at the edges (JSON, files, the log).
- **R6. One word, one meaning,** in every layer (section 7).
- **R7. A boundary is a crate where it carries:** the dependency goes one way, and somebody outside benefits from the
  small interface (an adapter, a contributor, a test). Else it is a folder whose `mod.rs` says what is public.
- **R8. No layer that only passes on.** Where caller and callee have the same shape, one of them goes.

## 5. Where the rules of the show go: three ways, on one real example

This is the open decision (section 10, D1). The example is the rule "a timeline on program cannot be edited".

Today the rule is in the switcher, `laterna-switcher/src/switcher/timelines.rs`:

```rust
use laterna_core::api::command::TimelineCommand;
use laterna_core::ports::TimelineStore;
use laterna_core::show::timeline::{Timeline, TimelineEdit};
use crate::playing::timelines::{LiveTimeline, LiveTimelines, Transport};

pub(super) struct Timelines { store: Arc<dyn TimelineStore>, timelines: BTreeMap<SceneId, Running>, live: Arc<LiveTimelines>, new_songs: bool }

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

It has no thread and no GL. Its test (`on_air_it_is_locked`) runs with a store in memory. Where a timeline is on the show
clock (`Transport`: `Stopped(seconds)`, `Playing { start, from, ends }`) lies in a third file, `playing/timelines.rs`.
To learn how a timeline behaves, a reader opens `laterna-core/src/show/timeline/` (seven files), then these two.

### Way A: the rules move to their concept in `laterna-core`

```
laterna-core/src/show/timeline/
  timeline.rs  track.rs  clip.rs  song.rs  keyframes.rs  beat_grid.rs  edit.rs     (today)
  transport.rs       Transport: where a timeline is on the show clock              (from switcher/playing/timelines.rs)
  timelines.rs       Timelines: the valid version of each, play, lock, refusals    (from switcher/switcher/timelines.rs)
laterna-switcher/src/playing/timelines.rs
                     LiveTimelines only: the copy the sources read in every frame, swapped by the command loop
```

The switcher's command loop keeps one line of it:

```rust
// laterna-switcher/src/switcher/commands.rs, unchanged in shape
let _ = self.timelines.command(&id, command, self.clock.clock().seconds());
```

- A reader finds data and rules in one folder. `laterna-core` then means "the show and how it behaves".
- Every adapter can use the rules: the page could ask `timeline.locked()` in place of repeating the rule.
- `laterna-core` grows from 9,000 to about 10,600 lines when timelines, the music player, `transition`, `dsk_state` and
  automix have moved.
- `Timelines` publishes to `LiveTimelines` today. In core it returns what changed, and the switcher publishes it (R2).

### Way B: a crate per concept, below `laterna-core`

```
player/crates/laterna-show-timeline/
  Cargo.toml         depends on: laterna-source (ParamValue), serde. Nothing else of ours.
  src/lib.rs         pub use: Timeline, TimelineEdit, TimelineCommand, TimelineView, Timelines, Transport
  src/…              the nine files of way A
laterna-core/src/api/command/mod.rs
  pub enum Command { …, Timeline(SceneId, laterna_show_timeline::TimelineCommand), … }
```

The crate owns everything about timelines: what one is, how it is edited, its commands, its view in the snapshot, its
rules. `laterna-core` composes: `Command` is the sum of the concepts' commands, `Snapshot` the sum of their views.

- The interface is what `lib.rs` exports, and Cargo enforces it. A contributor to timelines reads one crate.
- It carries only if the concept depends on little. Today `show/timeline/` uses `show::state` (animations),
  `show::color_wheel`, `show::config` and `show::ids`, so those have to be below it first: `ids` and colour as crates of
  their own. That is the work of stage 2 (section 8), and for some concepts it may not carry.
- More names: a group `show` with perhaps five crates (`-show-ids`, `-show-color`, `-show-timeline`, `-show-routing`, `-show-mixing`).

### Way C: the rules stay in the switcher, gathered

```
laterna-switcher/src/rules/
  timelines.rs  music.rs  transition.rs  dsk_state.rs  automix.rs  operator.rs
```

- The smallest change. `rules/` is first in the switcher's order and uses nothing of the engine.
- A concept still lies in two crates (F1 stays), and no adapter can use the rules.

### Recommendation

**A now, B where it carries.** Way A is stage 1: it puts each concept in one folder and shows, per concept, what it
really depends on. Way B is then a small step for the concepts whose dependencies go one way. Way C keeps the finding.

## 6. Concrete changes, with today's code

### 6.1 Ids as types (F4, R5)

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

```rust
show.state.set_look(&scene, look);
```

The same for `Controls` in the switcher (`set_param(&self, id: &str, name: &str, value)`, ten setters) and for
`Cmd::Saved { scene: String, … }` in `me/handle.rs`. A control's name stays text: it comes from the source.

### 6.2 One way to change the state (F3, R4)

Today the command loop uses both ways side by side (`switcher/commands.rs`):

```rust
ShowCommand::SetArrangement { arrangement } => show.state.set_arrangement(arrangement),
ShowCommand::SetSoundOutputs { outputs } => show.state.change(|state| state.clone().with_sound(outputs)),
```

After: `State::change` is private to `state/`, and the second line reads like the first.

```rust
ShowCommand::SetSoundOutputs { outputs } => show.state.set_sound_outputs(outputs),
```

The switcher calls `state.change(` 14 times today; each becomes a named operation of `State`. `State::start_measuring`
(a flag for one caller, the measuring run) goes: the measuring run gets a `State` that keeps nothing.

### 6.3 Parts in place of the bag (F2, R3)

Today, `laterna-switcher/src/show/show.rs` and its user, the command loop's `Desk`:

```rust
pub struct Show {
    pub catalog: Arc<Catalog>, pub state: Arc<State>, pub sources: Arc<SourceRegistry>, pub costs: Arc<Costs>,
    pub controls: Arc<Controls>, pub beat: Arc<Beat>, pub timelines: Arc<LiveTimelines>, pub music: Arc<LiveMusic>,
    pub songs: Arc<Songs>, pub sound: Arc<SoundStatus>, …
}

pub(super) struct Desk { pub(super) show: Show, … 19 more fields }
```

`Desk` reaches into `show.state` 39 times, `show.catalog` 12 times, `show.songs` 11 times. The MEs, the sound and the
tracks already get less: `MeParts`, `SoundParts`, `TrackParts`. After: `Show` is what starts the parts and hands each
its own; its fields are private.

```rust
pub struct Show { /* private */ }
impl Show {
    pub fn for_me(&self) -> MeParts
    pub fn for_sound(&self) -> SoundParts
    pub fn for_desk(&self) -> DeskParts      // new: what the command loop changes
    pub fn playing(&self) -> Playing
}
```

The binary reads `show.state` and `show.catalog` today (`player/src/shell/`, `wiring/`); it gets the accessors it
needs.

### 6.4 No layer that only passes on (F6, R8)

Today, `switcher/commands.rs`:

```rust
match command {
    SceneCommand::SetValue { name, value } => controls.set_param(id, &name, value),
    SceneCommand::Hue { name, pos } => controls.set_hue(id, &name, pos),
    SceneCommand::SetAnimation { name, animation } => controls.set_animation(id, &name, animation),
    … seven more, one method each
}
```

After: `Controls` takes the command. Its ten setters become private, and the command loop has one line.

```rust
controls.command(&scene, command);
```

### 6.5 The engine in crates (R7, stage 2)

The sound is the first candidate, because its interface is already small:

```rust
// laterna-switcher/src/sound/mod.rs, today
pub struct SoundParts { pub state: Arc<State>, pub playing: Playing, pub sound: Arc<SoundStatus> }
pub fn start(show: SoundParts, speakers: Arc<dyn Speakers>) -> SoundThreads
```

```toml
# player/crates/laterna-engine-sound/Cargo.toml, after
[dependencies]
laterna-core = { path = "../laterna-core" }
laterna-engine-playing = { path = "../laterna-engine-playing" }   # the beat, the timelines and the music as they play
laterna-base-media = { path = "../laterna-base-media", default-features = false }
```

Candidates, in the order of the switcher's modules: `playing` (1,600 lines), `sound` with the songs' loader (2,200),
`source` (2,000: a scene on its own thread), `outputs` (1,500). `me`, `multiview` and the command loop stay
`laterna-switcher`. Each is cut only when its uses of the others are few and one way; `source` uses `render::mixer`
today, which has to be decided first.

## 7. Names (F5, R6): proposal, nothing is renamed before the owner agrees

| Today | Means | Proposed |
| --- | --- | --- |
| `Surface` (`laterna-core`, `show/surface.rs`) | a distributor in the routing: one feed to several outputs | stays `Surface` |
| `OutSurface` (`laterna-switcher`, `outputs/surface.rs`) | a window of the show that a thread presents to | `PresentedWindow` |
| `SurfaceView` (`laterna-core`, `api/command/surface.rs`) | what a hardware controller shows of itself | `ControllerView` |
| "control surface" in comments; `player/src/wiring/surfaces.rs` | what operates the show: page, APC, Speed Editor | "controller"; `wiring/controllers.rs` |
| `laterna_switcher::show::Show` beside `laterna_core::show` | the show's parts while it runs | `RunningShow`, module `running_show` |
| `laterna_switcher::switcher::Switcher` | the engine as the binary holds it | `laterna_switcher::Switcher` (exported at the root) |
| `switcher/outputs.rs` beside `outputs/` (switcher), `wiring/outputs.rs` (binary) | the command loop's output commands; the `OutputFactory` | `switcher/output_commands.rs`; `wiring/output_factory.rs` |
| `Timelines`, `LiveTimelines`, `timeline::Timeline` | the rules; the copy read per frame; one timeline | names stay; they lie together after section 5 |
| `MusicPlayer`, `LiveMusic`, `state::Music` | the rules; the copy read per frame; the playlist kept | names stay; they lie together after section 5 |
| `id: &str`, `me: &str` | a scene, an ME | `scene: &SceneId`, `me: &MeName` (6.1) |

## 8. The way there

Every step moves or renames and changes no behaviour, `cargo test --release` passes after it with no warnings, and it
goes to `main` on its own.

**Stage 1: deep inside the crates we have.**

| Step | What | Finding |
| --- | --- | --- |
| 1.1 | Ids as types in `State`, `Controls`, `Cmd` (6.1) | F4 |
| 1.2 | `State`: named operations only, `change` private, no `start_measuring` (6.2) | F3 |
| 1.3 | `Controls::command` (6.4) | F6 |
| 1.4 | `Show` with private fields, `DeskParts` (6.3) | F2 |
| 1.5 | The names of section 7 that the owner agreed to | F5 |
| 1.6 | The rules to their concept, way A: timelines with `Transport`; then the music player; then `transition`, `dsk_state`, automix | F1 |
| 1.7 | The dependency test (section 9) | |

**Stage 2: crates where it carries.** After stage 1 each concept's real dependencies are visible. Then, one at a time:
the engine's parts (6.5), and the concepts of core as crates (way B) where their dependencies go one way. In
`laterna-core`, `config`, `route` and `surface` use each other today, and so do `state` with `banks` and `palette`: these
are one crate each or stay folders. This document is updated with the list when it is known.

## 9. The dependency test

One test in `player/` (`tests/architecture.rs`), no sizes. It reads the `Cargo.toml` files and the `use` lines and checks:

1. **Groups:** a crate depends only on groups above it (section 2); `control`, `io` and `store` crates never on
   `laterna-switcher` or on another crate of their group.
2. **The switcher's order:** a module uses only modules before it (test code aside).
3. **Rules are pure:** the files that hold rules name no `std::thread`, no `laterna_base_gl`, no `laterna_base_media`.

An exception is a line in a list in the test, with what ends it. The lists only shrink.

## 10. For the owner to decide

- **D1. Where the rules of the show go:** way A now and B where it carries (recommended), B at once, or C (section 5).
- **D2. The names** of section 7: which of them, and whether `PresentedWindow`, `ControllerView` and `RunningShow` are the words.
- **D3. `State` and `PerFrame`** are used only by the switcher but lie in `laterna-core`. With way A they stay ("how the
  show behaves"). With way C they would belong in the switcher.
- **D4. Where to go for a contribution.** Not decided. Until it is, the three places meant for it get a short guide each
  in their README: a controller (`laterna-control-speed-editor` is the smallest), an output (`laterna-io-syphon`), a
  source (`laterna-source-shadertoy`).
- **D5. `CLAUDE.md`:** its long paragraph on every crate goes when this document is agreed; it then points here, and each
  crate's `lib.rs` and README say what is inside.
