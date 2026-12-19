# laterna-store-folder

**A show as a folder on disk: show.json, the scenes in the group folders, the state between runs.**

An adapter: it implements laterna-core's `Store` and `ConfigStore` ports and depends on `laterna-core` only (and
`tempfile`, `log`).

## Core Idea

```
 <show>/show.json ──► ShowJson::read ────► ShowConfig { mes, groups, fps, clock }
                                                        │ groups
                                                        ▼
 <show>/<group>/<scene>/ ──► scan(root, groups, content_file) ──► Vec<Scene>   sorted by name, group by group

 <show>/state.json ─────────────┐
 else <show>/layout.json        ├─► FolderStore::load() ──► ShowState
   (version 3 as it is,         │
    version 2 converted)        │
 else per-ME-folder layout.json ┘     (never written; a file that is no JSON object is kept as <name>.broken)

 FolderStore::save(&state) ──► the store's thread ──► write_json(state.json)
   returns at once              0.5 s after the last change,    a new file renamed over the old one:
                                at most 2 s after the first     old or new, never half
 flush() / drop: writes what is left

 MEs, routes, fps ──► ShowJson::save_mes / save_routes / save_fps ──► show.json   (the rest of the file stays;
                      ShowJson::take_back: the show.json from before again)
```

## Input

- **The show's folder** (`root`): `show.json`, the group folders, `state.json` or an older `layout.json`.
- **What a scene is**: `scan` takes a `content_file(dir) -> Option<PathBuf>`; the caller decides which files
  count (e.g. patch.json, image.glsl, *.fs).
- **Shows from before the groups**: `FolderStore::open(root, legacy, scenes)` with `legacy` = (ME name, its folder);
  `scenes` for converting a version 2 layout. Today's shows pass `vec![]` and the scanned scenes.
- **The state** to keep: `save(&state)` from any thread, as often as it changes.

## Output

- **`ShowConfig`** from `ShowJson::new(dir).read()`: every mistake named, with the file.
- **`Vec<Scene>`** from `scan`: id = the folder relative to `root`, '/'-separated.
- **`ShowState`** from `load()`: state.json, else layout.json, else the defaults.
- **Files**: `<show>/state.json` (pretty JSON, version 3); `show.json` when `save_mes` / `save_routes` /
  `save_fps` write it, the one before kept as `show.json.before`. `write_json(file, &json)` writes any of the
  show's files the same atomic way; a symlink stays a link, the file keeps its permissions.

## Example: open a show and keep its state

```rust
use laterna_core::store::{ConfigStore, Store};
use laterna_store_folder::{scan, FolderStore, ShowJson};

let root = std::path::PathBuf::from("my-show");
// show.json, checked: MEs, groups, outputs, frame rate, clock.
let config = ShowJson::new(&root).read()?;
// The scenes: subfolders of the groups that hold a patch.json (any test of a folder will do).
let scenes = scan(&root, &config.groups, |dir| Some(dir.join("patch.json")).filter(|f| f.is_file()))?;
// The store of this show (no folders from before the groups).
let store = FolderStore::open(root, vec![], scenes);
let mut state = store.load()?;
// A change: kept, written to state.json on the store's thread half a second later.
state.set_brightness("LED", 0.5);
store.save(&state);
// Quitting: write what is left now.
store.flush();
```
