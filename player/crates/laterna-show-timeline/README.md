# laterna-show-timeline

**Everything about a show's timelines: what one is, how it is changed, what it shows at a moment, and who may do what
while the show runs.**

Values in and out: no thread, no lock, no device, no file. The show clock's seconds come in as an argument; where a
timeline is kept is a port (`TimelineStore`).

## Timelines, briefly

A live show with a band has moments that belong together: at the second chorus the wall turns red, and the singer's name
comes up. A **timeline** writes them down once, along the songs:

```text
 seconds     0        8       16       24       32
 song        ┃ ready.wav, 120 beats a minute ············ ┃
 STAGE       ┃ waves          ▞ embers               ┃          an ME's program
 STAGE DSK 1       ┃ title ┃                                    a key over it
                              ▲ the playhead: what is shown now
```

A **clip** says which scene is shown from when to when; the clips of one ME (or of one of its downstream keys, the pictures
laid over the program) are a **track**. A clip follows one of the timeline's own **presets** of its scene, except for what
it sets itself: values, and **keyframes** that move them. Two clips one after the other can **dissolve** into each other.
A song's **beat grid** says where its beats are, so that scenes move with them.

## Core Idea

A timeline is a plain value. What is shown is worked out from it and a moment, never remembered:

```text
 Timeline ── track(target) ──► Track ── at(seconds) ──► Shown: the clips there, how far one has dissolved into the next
    │                                        └── look(clip, controls, seconds) ──► the values its scene is set to
    └── edited([TimelineEdit]) ──► the next Timeline, or why not (all of the edits, or none)
```

Several people edit one timeline at once: each sends only the clips it changed, as they are afterwards.

While the show runs, `Timelines` holds the one valid version of each and decides what is allowed:

```text
 command(scene, TimelineCommand, now) ──► Timelines ──► views(now): TimelineView        for the pages and controllers
 set_on_air(which are on program)     ──►     │    ──► playing(): PlayingTimelines     for those that show and play them
 settle(now)                          ──►     │    ──► positions(now)                  kept, to stand there next time
                                              └──► TimelineStore::save(file, timeline)
```

- A timeline plays with the show clock, on program or not; a cut neither starts nor stops it.
- **On program it is locked:** edits are refused until somebody unlocks it; when it leaves, that is forgotten.
- Two songs at once are never meant: a timeline that plays songs fades out the others.

## Input

`TimelineEdit`s, from a page or a keyboard as JSON:

```rust
use laterna_show_timeline::{Timeline, TimelineEdit};

let put = r#"{"do": "putClip", "target": {"me": "STAGE"}, "clip": {"id": 1, "start": 0, "length": 8, "scene": "led/waves"}}"#;
let edit: TimelineEdit = serde_json::from_str(put).unwrap();
let timeline = Timeline::default().edited(vec![edit]).unwrap();
assert_eq!(timeline.tracks.len(), 1);
```

`TimelineCommand`s, while the show runs: play, stop, fade out, seek, lock, and the edits. As JSON
`{"do": "play"}`, `{"do": "seek", "at": 60.5}`, `{"do": "edit", "edits": […]}`.

## Output

What a track shows at a moment, and the timeline as the file has it:

```rust
use laterna_show_timeline::{Timeline, TimelineEdit, TrackTarget};

# let put = r#"{"do": "putClip", "target": {"me": "STAGE"}, "clip": {"id": 1, "start": 0, "length": 8, "scene": "led/waves"}}"#;
# let timeline = Timeline::default().edited(vec![serde_json::from_str::<TimelineEdit>(put).unwrap()]).unwrap();
let stage = TrackTarget { me: "STAGE".into(), dsk: None };
let track = timeline.track(&stage).unwrap();
assert_eq!(track.at(4.0).unwrap().clip.scene, "led/waves");
assert!(track.at(9.0).is_none()); // after its last clip: nothing

assert_eq!(Timeline::from_json(&timeline.to_json()), Ok(timeline));
```

While the show runs: `TimelineView`, a timeline as controllers see it (where it is, whether it can be changed), and
`PlayingTimelines`, what the engine reads in every frame.

With the feature `ts` the types with JSON have TypeScript bindings (ts-rs).

## Example

A timeline that plays, goes on program, and refuses an edit there:

```rust
use std::collections::BTreeMap;
use std::sync::Arc;

use laterna_show_timeline::testing::MemoryTimelines;
use laterna_show_timeline::{TimelineCommand, Timelines};
use laterna_show_types::ids::SceneId;
use laterna_show_types::time::ShowSeconds;

fn command(json: &str) -> TimelineCommand {
    serde_json::from_str(json).unwrap()
}

// The show's one timeline; MemoryTimelines takes the place of the files.
let evening = SceneId("video/evening".into());
let store = Arc::new(MemoryTimelines::default());
let mut timelines = Timelines::new(store.clone());
timelines.set_scenes([(evening.clone(), "evening/timeline.json".into())].into_iter(), &BTreeMap::new());

// A clip is put on it, and kept.
let put = r#"{"do": "edit", "edits": [{"do": "putClip", "target": {"me": "STAGE"}, "clip": {"id": 1, "start": 0, "length": 8, "scene": "led/waves"}}]}"#;
timelines.command(&evening, command(put), ShowSeconds(0.0)).unwrap();
assert_eq!(store.saved("evening/timeline.json").unwrap().tracks.len(), 1);

// Play at second 100 of the show clock: 7.5 seconds later it is at 7.5.
timelines.command(&evening, TimelineCommand::Play, ShowSeconds(100.0)).unwrap();
assert_eq!(timelines.views(ShowSeconds(107.5))[0].position, 7.5);

// On program it is locked: the edit is refused, and the timeline plays on as it was.
timelines.set_on_air(|scene| *scene == evening);
let remove = r#"{"do": "edit", "edits": [{"do": "removeClip", "id": 1}]}"#;
let refused = timelines.command(&evening, command(remove), ShowSeconds(108.0));
assert_eq!(refused, Err("it is on air and locked".into()));
assert_eq!(timelines.views(ShowSeconds(108.0))[0].timeline.tracks[0].clips.len(), 1);

// Unlocked, the same edit goes on air at once.
timelines.command(&evening, TimelineCommand::Lock { locked: false }, ShowSeconds(109.0)).unwrap();
timelines.command(&evening, command(remove), ShowSeconds(109.0)).unwrap();
```

`testing::MemoryTimelines` keeps timelines in memory, for tests of what uses them.
