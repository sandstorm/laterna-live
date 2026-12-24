# laterna-control-renders

**The pictures and measurements a show makes of its own scenes, beside playing them.**

A scene is rendered by `laterna-render` in a process of its own, at low priority: one that crashes or hangs cannot
touch the show. This crate starts those processes, reads their frames and writes what comes of them.

## Input

- the show's folder, and the names and sizes of its MEs (a scene is rendered at the size of the ME called like its
  group's folder, else the largest);
- a `SwitcherHandle`: the scenes and what the show is doing come from its `Snapshot`;
- `laterna-render` beside the running executable.

## Output

- `Thumbnails`: `<scene>/thumbnail.png` for every scene that has none, one after the other, only while the show has run
  undisturbed for some seconds. A scene that stays black gets `.thumbnail.none` and is not tried again until it changes.
- `Renders` (laterna-core's `RenderJobs`, started from Setup → Show), one at a time, as fast as it goes:
  - `new_thumbnails`: every scene's thumbnail anew;
  - `measure_audio(song)`: every scene that hears sound renders the same 4 s at eight levels of its "audio" fader, hearing
    a stretch of `song`. What differs from the silent run is what the sound does. The result is each scene's reaction and
    the gain that brings it to the median of the others.

  How far a render is goes to the show as `InternalCommand::RenderJob`; the page reads it in `Snapshot::render_job`.

## Example

```rust
use laterna_control_renders::{Renders, Thumbnails};

let sizes = vec![(MeName::from("LED"), (768, 256))];
let thumbnails = Thumbnails::start(root.clone(), sizes.clone(), switcher.handle());   // stops when dropped
let (renders, stop) = Renders::new(root, sizes, switcher.handle());                   // `stop` ends a running render when dropped
web_config.renders = Some(Box::new(renders));
```
