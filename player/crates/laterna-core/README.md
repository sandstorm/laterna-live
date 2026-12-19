# laterna-core

**The show's data (config, scenes, state), the ports for outputs and storage, and the mixer.**

The centre, in the sense of ports and adapters: no files, sockets, devices or windows; adapters (`laterna-io-*`,
`laterna-store-folder`, `laterna-control-*`) implement or use its ports. Content crates never depend on it.

## Core Idea

```
 laterna-store-folder ──► ShowConfig { mes, groups, fps, clock }      (show.json, checked; fixed while running)
                                       │ groups
                                       ▼
 Scan (finds the folders) ──► Catalog ──► scenes(): Arc<Vec<Scene>>   one Scene = one column of the grid
                              rescan()

 Store::load() ──► ShowState ◄── Layout::parse(page JSON), set_value, store_preset, set_brightness, …
                     │   └────► Store::save(&state)     returns at once; the adapter writes later
                     │
                     ├─ per_frame() ──► PerFrame        cap(id), scale(id), restart(scene, groups), brightness(me):
                     │                                  what an ME reads in every frame, swapped whole
                     └─ layers::layers(&state, me, &scenes, keys) ──► Slots   per layer, per column: a scene index

 rendered textures ──► Mixer (weighted_sum, over, dim, upscale) ──► fbo ──► Output::present   (laterna-io-*)

 laterna-control-* ──► Handle::send(Command) ──► the switcher (Owner::commands, one thread carries them out)
                   ◄── Handle::snapshot() ◄──── Owner::publish(Snapshot)   the MEs, scenes, state, beat, outputs
```

## Input

- **The show's configuration**: a `ShowConfig`, read and checked by laterna-store-folder (`show_file::read`).
- **The scenes**: `Catalog::new(root, groups, scan)` with a `Scan` that finds them (laterna-store-folder's `scan`
  for a show folder). `rescan()` looks again.
- **The state**: from a `Store` (`load()`); the page's changes as calls on `ShowState` (`set_layout(Layout::parse(&json)?)`,
  `set_value`, `store_preset`, `set_follows`, `set_brightness`, `set_last_on`, `rename_mes`). Hand it back with
  `save(&state)`; `flush()` when quitting.
- **Pictures**: premultiplied RGBA textures and a framebuffer on the caller's current GL context, for the `Mixer`.
- **Commands** (`command.rs`): what operates the switcher, `Me`, `Values`, `Outputs`, `Show`; scenes always by id
  (`SceneId`). One that needs an answer carries a `Reply`.

## Output

- **`catalog.scenes()`** (lock-free), `find(id)`, `generation()` (changes with every rescan).
- **`ShowState`**: `values(id)`, `preset(id, k)`, `follows(id)`, `brightness(me)` (0..1), `last_on(me)`,
  `visible(me, row, scene)`; `to_json()` is the JSON the page reads as "layout" (unknown fields kept).
- **`PerFrame`**: frame rate cap and render scale per scene, restart on take, brightness per ME.
- **`Slots`** from `layers::layers`: per layer (`LAYERS` = 8), per column, the catalog index of its scene or a gap.
- **The `Mixer`** draws into `fbo`: `weighted_sum` (cross-dissolve: `[(a, 1.0 - t), (b, t)]`), `over` (keys), `dim`
  (brightness, FTB), `upscale` (a smaller render, optionally dithered). An `Output` sends a framebuffer somewhere.
- **`Snapshot`** (`snapshot.rs`): the switcher as the adapters see it, swapped whole (`handle.rs`: `pair()` makes the
  `Handle` the adapters clone and the `Owner` the switcher keeps).

## Example: the page changes the state, an ME reads it

```rust
use laterna_core::catalog::{Catalog, Scene};
use laterna_core::layers::layers;
use laterna_core::show_config::Group;
use laterna_core::show_state::Layout;
use laterna_core::store::{testing::MemoryStore, Store};
use serde_json::json;

// The scenes. For a show folder the Scan is laterna-store-folder's `scan`; here two scenes by hand.
let groups = vec![Group { name: "Backgrounds".into(), folder: "show/led".into(), restart: None }];
let scan = Box::new(|_: &std::path::Path, _: &[Group]| {
    Ok(vec![
        Scene { id: "led/01-waves".into(), name: "01-waves".into(), group: 0, file: "show/led/01-waves/patch.json".into() },
        Scene { id: "led/02-lt-title".into(), name: "02-lt-title".into(), group: 0, file: "show/led/02-lt-title/image.glsl".into() },
    ])
});
let catalog = Catalog::new("show".into(), groups, scan)?;

// The state as kept: FolderStore (laterna-store-folder) in a show, MemoryStore in tests.
let store = MemoryStore::default();
let mut state = store.load()?;

// The page sends its layout (column order, a 25 fps cap for the waves) and a control value.
state.set_layout(Layout::parse(&json!({"order": ["led/02-lt-title"], "cap": {"led/01-waves": {"fps": 25}}}))?);
state.set_value("led/01-waves", "speed", json!(0.5));
state.set_brightness("LED", 0.8);
store.save(&state); // FolderStore writes it on its own thread, later

// The ME "LED" reads what it needs in every frame, without the state's lock.
let per_frame = state.per_frame(false);
let scenes = catalog.scenes();
assert_eq!(per_frame.cap("led/01-waves").fps, 25.0);
assert!(per_frame.restart(&scenes[1], catalog.groups())); // "lt-": a key, waits at its first frame until taken

// Its buttons with two key rows: layer 0 has the title first (the page's order), then the waves.
let slots = layers(&state, "LED", &scenes, 2);
assert_eq!(slots[0], [Some(1), Some(0)]);
```

Depends on `laterna-base-gl`, `laterna-content` (`Param`), `laterna-algo-frametime` (timing in the snapshot), serde,
arc-swap and parking_lot.
