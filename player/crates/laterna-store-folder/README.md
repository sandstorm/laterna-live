# laterna-store-folder

A show as a folder on disk: the `Store` adapter of `laterna-core`. It reads and checks `show.json`, finds the scenes in
the group folders, and keeps the show's state (`ShowState`) between runs. Depends on `laterna-core` only (and
`tempfile`); never on another adapter.

## What it hides

- **File names and formats.** `show.json` (MEs, groups, outputs, frame rate, clock; older shapes: a `"folder"` per ME,
  `"buses"`, an ME's own `"decklink"` / `"syphon"`), `<show>/state.json`, and the older `layout.json`: version 3 is
  read as it is, version 2 (roles `"keys"` / `"scenes"`, stars per ME) and the per-folder files of shows from before
  the groups are converted. A show without `state.json` reads `layout.json` once; `layout.json` is never written or
  deleted. A file that is not a JSON object is kept beside it as `<name>.broken`.
- **Writing atomically.** A new file beside the old one, renamed over it: a reader (or a crash) sees the old or the
  new file, never half of one. A symlink stays a link; the file keeps its permissions.
- **When the state is written.** `save` hands the state to the store's own thread and returns at once. The thread
  writes half a second after the last change, at most two seconds after the first unwritten one, and only when
  something changed. `flush` (and dropping the store) writes what is left.

## Public interface

- **`FolderStore::open(root, legacy, scenes) -> FolderStore`**, which implements `laterna_core::store::Store`:
  `load()` (state.json, else layout.json, else the defaults), `save(&state)`, `flush()`. `legacy`: (ME name, its
  folder) of shows from before the groups; `scenes`: for converting a version 2 layout.
- **`scan(root, groups, content_file) -> Result<Vec<Scene>, String>`**: the group folders' subfolders in which
  `content_file` finds something to show (the binary knows the kinds: patch.json, image.glsl, *.fs), sorted by name,
  the groups in order; an id is the folder relative to `root`.
- **`show_file`**: `read(dir)` / `parse(dir, &json) -> Result<ShowConfig, String>` (every mistake named, with the
  file); what the Outputs page writes: `save_mes(file, mes)` (via `edit_mes`, `check`; the file before is kept as
  `show.json.before`), `save_routes(file, routes, windows)`, `save_fps(file, fps)`; `mes_summary(file)`.
- **`write_json(file, &json)`**: the atomic write, for any JSON file of the show.

```rust
use laterna_core::store::Store;
use laterna_store_folder::{scan, show_file, FolderStore};

let root = std::path::PathBuf::from("shows/neoscon-live");
let config = show_file::read(&root)?;
let scenes = scan(&root, &config.groups, |dir| Some(dir.join("patch.json")).filter(|f| f.is_file()))?;
let store = FolderStore::open(root, vec![], scenes);
let mut state = store.load()?;
state.set_brightness("LED", 0.5);
store.save(&state); // written on the store's thread, half a second later
store.flush();
```
