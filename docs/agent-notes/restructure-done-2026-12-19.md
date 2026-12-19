# Restructuring: what was done (2026-12-19)

Status: **agent notes, not reviewed by a human.** Companion to `restructure-2026-12-19.md` (the plan). Written at the
end of one day's work; not updated afterwards.

Everything below is in `main`. It builds without warnings and `cargo test --release` passes. **Nothing was rendered
by the agent** (owner's rule): conformance and every hardware check are still to be run by the owner.

## Steps of the plan

| Step | State | Notes |
|---|---|---|
| 1. Docs into `docs/` | done before this day | `architecture.md`, `development.md`, `decisions/` not written: curated, to be written with the owner |
| 2. CLI | done | clap; `laterna <show>`, `measure`, `devices`; dev binary `laterna-render`; `play`, `mix`, `decode-image`, terminal wizard, `bridge/` removed (owner: only the web UI) |
| 3. Renames | done | ME, KeyLayer, Scene (= one grid column), Source / `SourceThread`, background vs key; later `OffscreenGlContext`, `TimeWindowStats`, mise `laterna:*`, env `LATERNA_RENDER` |
| 4. Crate split | done | `laterna-{algo,base,content,core,store,io,control}-*`, see CLAUDE.md "Repo state notes" |
| 5. ShowState, Pool split, store | done | `state.json` (reads `layout.json` once if missing), saved on one thread |
| 6. Command / Snapshot | done | `Handle` / `Owner` (arc-swap); web, APC, editor are crates |
| 7. `Bus` → `me/`, switcher in core | mostly | see "Not done" |
| 8. cables ops by namespace | done | `register()` per module, `cgl/`, `gltf_load/` split |

Also: every crate has a README in one shape (model: `laterna-algo-beat`, as the owner edited it; rules in the local
skill `.claude/skills/deslop`). Crate code and READMEs do not refer to the layers above them. Each step was deslopped
before merging.

## Not done (from the plan)

- `Switcher::start(config, ports)`: the binary's shell still owns `Owner` and carries out the commands; laterna-core
  offers `Show::with`, `me::start`, `Cmd`. Moving the command loop in means moving windows, displays and the
  controller into the snapshot path.
- show.json is written by the binary through `laterna_store_folder::show_file`, not through the `Store` port.
- `parking_lot` everywhere; one ring-buffer logger instead of `Log` (the `log` crate is in, the `Log` buffer stays).
- Ports declared once in ops (a macro), `with_op` re-entrancy: need owner decisions.
- `notify`, `glow`, Metal: not started (the plan says optional / after measuring).

## For the owner to run or check

- Conformance, ops and shaders: `mise r laterna:build`, then
  `node conformance/native.ts --suite ops --suite shaders && node conformance/report.ts`. Frames should be identical
  to before (all moves); every case renders once more because the renderer binary is new.
- Control page, Outputs page, APC, editor: the click list per step is in the commit messages of steps 3, 5, 6 and 7
  (`git log a2a0fed..main`).
- Show machine: frame pacing with output windows (display link now behind a port), DeckLink fill + key with unplug /
  replug (`OutputError` Retry / Reopen / GiveUp), a crashing scene keeps its last frame, reload on save, state.json
  saved ~0.5 s after a change, a clean quit and restart, the snapshot built every 30 ms on a big show.
- Open questions: commit `shows/*/state.json` or ignore it; naming doubts listed in TODO.md "5c".
