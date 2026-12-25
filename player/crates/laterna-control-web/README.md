# laterna-control-web

**The Web UI that runs a show, in a browser or on an iPad on the LAN: Live, Timelines and Setup (scenes, routing, the show).**

An adapter: it operates the show only through laterna-core's `Command`s and reads it only from its `Snapshot`.

## Operating a show, briefly

The show runs on one machine (the GPU, the HDMI and DeckLink outputs); the operator stands somewhere else with an
iPad. So the operator's screen is a web page, served by this crate on the same machine, on the LAN, with a PIN in its
address:

```
http://show-mac.local:8600/?pin=4711
```

The screen Live shows a grid: one column per scene, rows PVW (cued), PGM (on air) and the DSKs (downstream keys), one strip per ME
(a mix effects bus: an output with its own program, e.g. the LED wall). A press sends a `Command` of laterna-core as
JSON: its target first, then what to do (`"do"`) and its values:

```rust
use serde_json::json;

let press = json!({"me": 0, "do": "cue", "scene": "led/01-waves"}); // PVW button of scene led/01-waves on ME 0
let key = json!({"me": 0, "dsk": 1, "do": "arm", "scene": "lt/a", "armed": true}); // DSK 2's row
let slider = json!({"scene": "led/01-waves", "do": "setValue", "name": "speed", "value": 0.5}); // a control of that scene
let tap = json!({"do": "tap"}); // the tempo
```

and it shows what comes back, up to 30 times a second: the parts of the show's state that changed (`show`: scenes and
arrangement; `controls`: only the scenes whose controls changed; `live`: the MEs with tally, timing and health, the beat;
`timelines`; `sound`: the sound files beside each timeline, the sound outputs; `music`: the music player, not sent again while a song just plays on; `log`), the first time all of them. The screen Routing (`/setup`) says which
outputs (windows, DeckLink cards, Syphon servers) show which ME, or the multiview.

## Core Idea

```
  the page (web-ui/) ─────────WebSocket / POST /api/command──► Command (or a list) ──► SwitcherHandle::send   (the CommandInbox carries it out)
  its screen Routing ─────────── POST ──► RoutingRequest (messages; with the MEs), WizardRequest, retry
                                              ──► Command with a RequestId ──► ask: waits until the snapshot answers that id
                                                                                         (applying waits for every ME)

  SwitcherHandle::snapshot() ──► Arc<Snapshot> ──► ui_state::state ──► UiState ──► StateJson, built once per snapshot ──► what changed ──► every open page
                                       ├─► ui_state::outputs ──► Outputs ──► GET /api/outputs
                                       ├─► ui_state::show_setup (with `ShowFolder` and the QR code) ──► ShowSetup ──► GET /api/show
                                       └─► ui_state::wizard  ──► WizardState ──► GET|POST /api/setup (the DeckLink setup's question)

  the Rust types of that JSON ──► typescript::write ──► web-ui/src/generated/*.ts (mise r ui:types) ──► imported by the page
```

The crate keeps no show state of its own. What it keeps is the UI's business: the PIN, the JSON last built,
and which images an image control can choose (`images.rs`: the scene's folder and the show's `images/`, where uploads
go). A sound file goes into its timeline's folder, or the show's `music/` (`songs.rs`: a name of its own, complete or not at all); its waveform is asked
for by itself (GET /api/song/peaks). What is in the linked folders is listed when somebody chooses from them (/api/song-folders).

## Input

```rust
use laterna_control_web::{persistent_pin, port_free, start, Config};

port_free("0.0.0.0:8600", std::time::Duration::from_secs(8))?; // an error while another server holds the port
let config = Config {
    addr: "0.0.0.0:8600".into(),
    pin: persistent_pin(None, Some("/tmp/show-pin".into())), // the same PIN on every start (bookmarks keep working)
    root: "show".into(),            // the show's folder: images, thumbnails
    editor: None,                   // or Some(Box::new(|req| …)): gets every request the UI does not answer
    devices: || vec![],             // the DeckLink devices for Routing: (index, name, output modes)
    syphon: false,
    saves: true,                    // Routing's changes are saved in show.json
    folder: Box::new(my_show_folder), // a `ShowFolder`: the show's files, the other shows, opening one (Setup's screen "Show")
    renders: None,                  // or Some(Box::new(my_renders)): laterna-core's `RenderJobs` (laterna-control-renders), the renders Setup starts (thumbnails, audio gains)
};
let (url, _port) = start(config, handle)?;
```

`handle` is a `laterna_core::api::handle::SwitcherHandle` (`handle::pair()`; the show keeps the CommandInbox). The server runs on its own threads until the process ends.

## Output

- **Commands** on the handle, as the UI sent them: `Command::Me(me, MeCommand::Cue { scene })`, `Command::Scene(scene,
  …)`, … Every command names its ME; scenes are named by id, never by index. A POST of Routing that has an answer
  (routing, retry, MEs, a DeckLink setup step) sends its command with a fresh `RequestId` and answers the HTTP request
  once the snapshot carries that id (`Snapshot::answers`), 60 s at most.
- **The URL** to print: `http://<lan address>:<port>/?pin=…` (and the machine's `.local` name, which survives DHCP).
- Errors in a command go back to that UI only (`{"ok": false, "error": …}`); it shows them. Of a list, none is sent
  when one is wrong. What Routing sends that is no `Command` (a routing, with `restart` when the show may start again for it) is read in `messages`.

## Example: what a press on the page becomes

```rust
use laterna_control_web::messages::commands;
use laterna_show_types::ids::MeId;
use laterna_core::api::command::Command;
use laterna_show_mixing::MeCommand;
use serde_json::json;

// What the page sends is the command: no state of the page needed to read it.
let press = commands(&json!({"me": 1, "do": "program", "scene": "led/01-waves"}))?;
assert_eq!(press, [Command::Me(MeId(1), MeCommand::Program { scene: "led/01-waves".into() })]);

// Several at once (a frame's values), carried out in their order.
let two = commands(&json!([{"me": 0, "do": "cut"}, {"do": "tap"}]))?;
assert_eq!(two.len(), 2);

// What makes no command: its error is the text the page shows.
assert!(commands(&json!({"do": "cue", "scene": "led/01-waves"})).is_err()); // which ME?
assert!(commands(&json!({"do": "quit"})).is_err()); // no such command
```

## The page

The page is made in [`web-ui/`](../../../web-ui/README.md) (TypeScript); its bundle `web-ui/dist/` is committed, compiled in here
(`ui_files.rs`) and served at `/` and `/ui/<file>` behind the PIN, so `cargo build` needs no Node.

The JSON it sends and takes is typed in Rust (`ui_state`, laterna-core's `Command` and requests, `messages`, and the types in
them); `mise r ui:types` writes their TypeScript to `web-ui/src/generated/`. `cargo test` fails when those are not of the Rust
types, when the page does not type-check, and when `web-ui/dist/` is not that of the sources (the last two only where the UI's
tools are installed; else it says it skipped).
