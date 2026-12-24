# laterna-store-folder

**A show as a folder on disk: show.json, the scenes in the group folders, the state between runs.**

An adapter: it implements laterna-core's `Store` and `ConfigStore` ports and depends on `laterna-core` only (and
`tempfile`, `log`).

## Core Idea

```
 <show>/show.json ──► ShowJson::read ────► ShowConfig { mes, groups, fps, clock }
                                                        │ groups
                                                        ▼
 <show>/<group>/<scene>/ ──► scan(root, groups, source_file) ──► Vec<Scene>   sorted by name, group by group

 <show>/state.json ──► FolderStore::load() ──► ShowState   (none: the defaults; a file that is no JSON object is
                                                          kept as <name>.broken; a layout.json is not read, the
                                                          log says so)

 (FolderStore::for_measuring: read without what was on the MEs, never written)
 FolderStore::save(&state) ──► the store's thread ──► write_json(state.json)
   returns at once              2 s after the last change,      a new file renamed over the old one:
                                at most 2 s after the first     old or new, never half
 flush() / drop: writes what is left

 MEs, groups, routes, rate ──► ShowJson::add_group / save_routes / save_for_restart ──► show.json   (the rest of the file stays;
                      ShowJson::take_back: the show.json from before again)
```

## Input

- **The show's folder** (`root`): `show.json`, the group folders, `state.json`.
- **What a scene is**: `scan` takes a `source_file(dir) -> Option<PathBuf>`; the caller decides which files
  count (e.g. patch.json, image.glsl, *.fs).
- **The state** to keep: `save(&state)` from any thread, as often as it changes.

## Output

- **`ShowConfig`** from `ShowJson::new(dir).read()`: every mistake named, with the file.
- **What there is to choose**: `shows_beside(root)`, `folders_with_scenes(root, source_file)`; only folders that hold a show or
  scenes are named. `ShowJson::startable()`: whether a show would start.
- **`Vec<Scene>`** from `scan`: id = the folder relative to `root`, '/'-separated.
- **A timeline's songs**: `FolderTimelines::songs(file)`, the sound files beside its `timeline.json`.
- **Linked music**: `sound_files(folder)`, the sound files in a folder and the folders in it; `FolderTimelines::linked_song`, one of them, never
  outside the folder.
- **`ShowState`** from `load()`: state.json, else the defaults (every scene a background).
- **Files**: `<show>/state.json` (pretty JSON, version 4; a file of another version is kept as `state.json.broken`); `show.json` when `add_group` / `save_routes` /
  `save_for_restart` write it, the one before kept as `show.json.before` (but for `save_routes`). A file
  from before windows were outputs (an ME's "window", the show's "multiview" window, "alwaysOnTop") is read as well
  and written in today's shape. `write_json(file, &json)` writes any of the
  show's files the same atomic way; a symlink stays a link, the file keeps its permissions.

## Example: open a show and keep its state

```rust
use laterna_core::ports::{ConfigStore, Store};
use laterna_core::show::brightness::Brightness;
use laterna_store_folder::{scan, FolderStore, ShowJson};

let root = std::path::PathBuf::from("my-show");
// show.json, checked: MEs, groups, outputs, (windows and the multiview's too), frame rate, clock.
let config = ShowJson::new(&root).read()?;
// The scenes: subfolders of the groups that hold a patch.json (any test of a folder will do).
let scenes = scan(&root, &config.groups, |dir| Some(dir.join("patch.json")).filter(|f| f.is_file()))?;
println!("{} scenes", scenes.len());
// The store of this show.
let store = FolderStore::open(root);
// A change makes a new state: kept, written to state.json on the store's thread two seconds later.
let state = store.load()?.with_on_air("LED", |me| me.with_brightness(Brightness::new(0.5)));
store.save(&state);
// Quitting: write what is left now.
store.flush();
```
