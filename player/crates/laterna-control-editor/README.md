# laterna-control-editor

**The cables editor on the show's patches: cables' own editor UI in the browser, this crate as its file backend.**

An adapter: it tells the show what was saved or changed through laterna-core's `Command`s, and knows nothing
else of it.

## The cables editor, briefly

cables.gl patches are edited in cables' editor, a large web application (cables_ui). Normally it talks to the
cables.gl servers, or, in cables standalone, to an Electron app on the same machine. Here this crate is that backend:
it serves the built editor from `.deps/editor`, and the editor page asks it for what it needs, as TalkerAPI
commands (a name and some JSON) POSTed over HTTP:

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
 a tiny_http server  ──► Backend::handle(request) ──► answered here, or handed back (not an editor route)
                                │
                                ├─ savePatch ───► <scene>/patch.json ──► Command::Show(ShowCommand::SceneSaved(id))
                                └─ nativeValue ─────────────────────────► Command::Scene(id, SceneCommand::Live { "port/<op>/<port>", value })
```

`SceneSaved` asks for the scene to be loaded again; `SceneCommand::Live` sets a value in the scene's running copies
at once: values live, structure on save.

## Input

```rust
use std::collections::HashSet;

// the ops that run natively (the editor marks the others)
let native: HashSet<String> = ["Ops.Math.Sum".to_string()].into();
let (show, _inbox) = laterna_core::api::handle::pair(); // the show keeps the CommandInbox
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
- **Files**: `<scene>/patch.json` on save, with `objName` on every op (ops are loaded by name).
- **Commands**: `SceneSaved(id)` after each save, `SceneCommand::Live` for each value edited.

## Example: the editor on a web server

```rust
// Any tiny_http server can hand the editor its requests; what is not an editor route comes back.
let server = tiny_http::Server::http("127.0.0.1:8700").map_err(|e| e.to_string())?;
for request in server.incoming_requests() {
    // open http://127.0.0.1:8700/edit: the show's patches
    if let Some(request) = editor.handle(request) {
        let _ = request.respond(tiny_http::Response::from_string("not found").with_status_code(404));
    }
}
```

Without the built editor in `.deps/editor`, `Backend::new` returns an error.
