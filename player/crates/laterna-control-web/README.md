# laterna-control-web

**The web pages that run a show: the control page (a browser or an iPad on the LAN) and the Outputs page.**

An adapter: it operates the show only through laterna-core's `Command`s and reads it only from its `Snapshot`.

## Operating a show, briefly

The show runs on one machine (the GPU, the HDMI and DeckLink outputs); the operator stands somewhere else with an
iPad. So the operator's screen is a web page, served by this crate on the same machine, on the LAN, with a PIN in its
address:

```
http://show-mac.local:8600/?pin=4711
```

The page shows a grid: one column per scene, rows PVW (cued), PGM (on air) and the key layers, one strip per ME
(a mix effects bus: an output with its own program, e.g. the LED wall). A press sends a small JSON message:

```rust
use serde_json::json;

let press = json!({"act": {"action": "cue", "me": 0, "id": "led/01-waves"}}); // PVW button of scene led/01-waves
let slider = json!({"param": {"id": "led/01-waves", "name": "speed", "value": 0.5}}); // a control of that scene
```

and it shows what comes back about 30 times a second: the show's state as one JSON object (the scenes, the MEs
with tally, timing and health, the beat, the log). The Outputs page (`/outputs`) changes the routing: which ME goes to
which HDMI display, DeckLink card or Syphon server.

## Core Idea

```
  page (control.html) ──WebSocket / POST──► parse::message ──► Command ──► Handle::send   (the Owner carries it out)
  Outputs page (outputs.html) ── POST ────► parse::routing  ──► Command with a Reply ──► waits for the answer
                                                                                         (applying waits for every ME)

  Handle::snapshot() ──► Arc<Snapshot> ──► page::state ──► JSON text, built once per snapshot ──► every open page
                                       └─► page::outputs ──► GET /api/outputs
```

The crate keeps no show state of its own. What it keeps is the pages' business: the PIN, the JSON last built,
and which images an image control can choose (`images.rs`: the scene's folder and the show's `images/`, where uploads
go).

## Input

```rust
use laterna_control_web::{persistent_pin, port_free, start, Config};

port_free("0.0.0.0:8600", std::time::Duration::from_secs(8))?; // an error while another server holds the port
let config = Config {
    addr: "0.0.0.0:8600".into(),
    pin: persistent_pin(None, Some("/tmp/show-pin".into())), // the same PIN on every start (bookmarks keep working)
    root: "show".into(),            // the show's folder: images, thumbnails
    editor: None,                   // or Some(Box::new(|req| …)): gets every request the pages do not answer
    devices: || vec![],             // the DeckLink devices for the Outputs page: (index, name, output modes)
    syphon: false,
    saves: true,                    // the Outputs page's changes are saved in show.json
};
let (url, _port) = start(config, handle)?;
```

`handle` is a `laterna_core::handle::Handle` (`handle::pair()`; the show keeps the Owner). The server runs on its own threads until the process ends.

## Output

- **Commands** on the handle, one per press: `Command::Me(me, MeCommand::Cue(scene))`, `Command::Values(scene, …)`,
  `Command::Outputs(OutputCommand::Route(request, reply))`, … Scenes are named by id, never by index.
- **The URL** to print: `http://<lan address>:<port>/?pin=…` (and the machine's `.local` name, which survives DHCP).
- Errors in a message go back to that page only (`{"ok": false, "error": …}`); the page shows them.

## Example: what a press on the page becomes

```rust
use laterna_control_web::parse;
use laterna_core::command::{Command, MeCommand, MeId};
use laterna_core::snapshot::Snapshot;
use serde_json::json;

// The page's messages need the snapshot it saw: an action without "me" is for the active ME, a toggle turns the
// switch the other way.
let seen = Snapshot { active: 1, ..Default::default() };
let c = parse::message(&json!({"act": {"action": "program", "id": "led/01-waves"}}), &seen)?;
assert_eq!(c, Command::Me(MeId(1), MeCommand::Program("led/01-waves".into())));

// A message that makes no command: its error is the text the page shows.
assert!(parse::message(&json!({"act": {"action": "cue"}}), &seen).is_err()); // which scene?
```

The pages are plain HTML with their script inline (`src/control.html`, `src/outputs.html`), compiled into the crate.
