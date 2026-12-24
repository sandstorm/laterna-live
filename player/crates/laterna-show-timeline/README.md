# laterna-show-timeline

**Everything about a show's timelines: what one is, how it is changed, what it shows at a moment.**

Values in and out: no thread, no lock, no device, no file. Time comes in as an argument; where a timeline is kept is a port
(`TimelineStore`).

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

## Input

`TimelineEdit`s, from a page or a keyboard as JSON:

```rust
use laterna_show_timeline::{Timeline, TimelineEdit};

let put = r#"{"do": "putClip", "target": {"me": "STAGE"}, "clip": {"id": 1, "start": 0, "length": 8, "scene": "led/waves"}}"#;
let edit: TimelineEdit = serde_json::from_str(put).unwrap();
let timeline = Timeline::default().edited(vec![edit]).unwrap();
assert_eq!(timeline.tracks.len(), 1);
```

`TimelineCommand` is what a timeline is told while the show runs: play, stop, seek, edits.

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

`TimelineView` is a timeline as controllers see it, with where it is and whether it can be changed.

With the feature `ts` the types with JSON have TypeScript bindings (ts-rs). `testing::MemoryTimelines` keeps timelines in
memory, for tests of what uses them.
