# laterna-control-editor

**The cables editor on the show's patches: cables' own editor UI in the browser, this crate as its file backend.**

An adapter: it tells the switcher what was saved or changed through laterna-core's `Command`s, and knows nothing
else of it.

## The cables editor, briefly

cables.gl patches are edited in cables' editor, a large web application (cables_ui). Normally it talks to the
cables.gl servers, or, in cables standalone, to an Electron app on the same machine. Here the switcher serves it:
`mise run editor:setup` builds it into `.deps/editor`, and the editor page asks this crate for what it needs, as
TalkerAPI commands (a name and some JSON) POSTed to the switcher:

```
POST /api/talker/getPatch?patch=led/01-waves    {}                          → the patch.json of that scene
POST /api/talker/savePatch?patch=led/01-waves   {"ops": [...], …}           → written to its patch.json
POST /api/talker/nativeValue?patch=led/01-waves {"op": "a1b2", "port": "speed", "value": 0.5}
```

A patch is a JSON file, `<scene folder>/patch.json`: a list of ops (`objName` says which, e.g. `Ops.Math.Sum`), their
port values and the links between them. The editor also needs every op's code and the cables core libraries;
those come from the cables checkout in `.deps/editor`.

## Core Idea

```
 browser: /edit/<scene> (host.html, cables_ui in an iframe)
     │ GET  /ui/…, /api/ops/ops.core.js, /api/op/<name>.js, /api/corelib/…, /patch/<scene>/<asset>   files, below their folders only
     │ POST /api/talker/<command>?patch=<scene>
     ▼
 laterna-control-web ──► Backend::handle(request) ──► answered here, or handed back (not an editor route)
                                │
                                ├─ savePatch ───► <scene>/patch.json ──► Command::Show(ShowCommand::SceneSaved(id))
                                └─ nativeValue ─────────────────────────► Command::Values(id, ValueCommand::Live { "port/<op>/<port>", value })
```

The switcher reloads a saved scene (on preview, or on air too if the operator said so) and sets an edited value in
the scene's running copies at once: values live, structure on save.

## Input

```rust
use std::collections::HashSet;

// the ops the player runs natively (the binary hands in laterna-content-cables' list; the editor marks the others)
let native: HashSet<String> = ["Ops.Math.Sum".to_string()].into();
let (show, _owner) = laterna_core::handle::pair(); // in the switcher: its own Handle
let editor = laterna_control_editor::Backend::new(
    std::path::Path::new("show"),            // the show's folder: the scenes below it are the patches
    native,
    Some("/tmp/editor-settings.json".into()), // the UI's preferences, kept across starts
    show,
)?; // Err when the editor is not built (.deps/editor)
```

## Output

- **Answers** to the editor's requests (`Backend::handle(request)` returns the request when it is not one of its
  routes).
- **Files**: `<scene>/patch.json` on save, with `objName` on every op (what the native player loads by).
- **Commands**: `SceneSaved(id)` after each save, `ValueCommand::Live` for each value edited.

## Example: the editor on a web server of its own

```rust
// In the switcher laterna-control-web hands the editor every request that is not its own
// (`Config { editor: Some(Box::new(move |r| editor.handle(r))), .. }`). Alone it needs a server:
let server = tiny_http::Server::http("127.0.0.1:8700").map_err(|e| e.to_string())?;
for request in server.incoming_requests() {
    // open http://127.0.0.1:8700/edit: the show's patches
    if let Some(request) = editor.handle(request) {
        let _ = request.respond(tiny_http::Response::from_string("not found").with_status_code(404));
    }
}
```

Without the built editor the switcher runs without it ("editor off: …").
