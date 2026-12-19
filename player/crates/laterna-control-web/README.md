# laterna-control-web

**The Web UI that runs a show: Operate (a browser or an iPad on the LAN) and Setup (routing, MEs, DeckLink).**

An adapter: it operates the show only through laterna-core's `Command`s and reads it only from its `Snapshot`.

## Operating a show, briefly

The show runs on one machine (the GPU, the HDMI and DeckLink outputs); the operator stands somewhere else with an
iPad. So the operator's screen is a web page, served by this crate on the same machine, on the LAN, with a PIN in its
address:

```
http://show-mac.local:8600/?pin=4711
```

Operate shows a grid: one column per scene, rows PVW (cued), PGM (on air) and the key layers, one strip per ME
(a mix effects bus: an output with its own program, e.g. the LED wall). A press sends a small JSON message:

```rust
use serde_json::json;

let press = json!({"act": {"action": "cue", "me": 0, "id": "led/01-waves"}}); // PVW button of scene led/01-waves
let slider = json!({"param": {"id": "led/01-waves", "name": "speed", "value": 0.5}}); // a control of that scene
```

and it shows what comes back about 30 times a second: the show's state as one JSON object (the scenes, the MEs
with tally, timing and health, the beat, the log). Setup (`/setup`) changes the routing: which ME goes to which HDMI
display, DeckLink card or Syphon server.

## Core Idea

```
  Operate (ui/operate.html) ──WebSocket / POST──► parse::message ──► Command ──► Handle::send   (the Owner carries it out)
  Setup (ui/setup.html) ──────── POST ──────────► parse::routing  ──► Command with a Reply ──► waits for the answer
                                                                                         (applying waits for every ME)

  Handle::snapshot() ──► Arc<Snapshot> ──► ui_state::state ──► JSON text, built once per snapshot ──► every open Operate
                                       └─► ui_state::outputs ──► GET /api/outputs
```

The crate keeps no show state of its own. What it keeps is the UI's business: the PIN, the JSON last built,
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
    editor: None,                   // or Some(Box::new(|req| …)): gets every request the UI does not answer
    devices: || vec![],             // the DeckLink devices for Setup: (index, name, output modes)
    syphon: false,
    saves: true,                    // Setup's changes are saved in show.json
};
let (url, _port) = start(config, handle)?;
```

`handle` is a `laterna_core::handle::Handle` (`handle::pair()`; the show keeps the Owner). The server runs on its own threads until the process ends.

## Output

- **Commands** on the handle, one per press: `Command::Me(me, MeCommand::Cue(scene))`, `Command::Values(scene, …)`,
  `Command::Outputs(OutputCommand::Route(request, reply))`, … Scenes are named by id, never by index.
- **The URL** to print: `http://<lan address>:<port>/?pin=…` (and the machine's `.local` name, which survives DHCP).
- Errors in a message go back to that UI only (`{"ok": false, "error": …}`); it shows them.

## Example: what a press in Operate becomes

```rust
use laterna_control_web::parse;
use laterna_core::command::{Command, MeCommand, MeId};
use laterna_core::snapshot::Snapshot;
use serde_json::json;

// Operate's messages need the snapshot it saw: an action without "me" is for the active ME, a toggle turns the
// switch the other way.
let seen = Snapshot { active: 1, ..Default::default() };
let c = parse::message(&json!({"act": {"action": "program", "id": "led/01-waves"}}), &seen)?;
assert_eq!(c, Command::Me(MeId(1), MeCommand::Program("led/01-waves".into())));

// A message that makes no command: its error is the text Operate shows.
assert!(parse::message(&json!({"act": {"action": "cue"}}), &seen).is_err()); // which scene?
```

## The UI's files

Plain HTML shells with ES modules and CSS (no build step), compiled into the crate and served at `/ui/<file>` behind
the PIN like everything else. At load a module only wires its own part of the page (with the helpers of
common.js and widgets.js); everything else runs from event handlers and `render`, so modules may import each other
in a circle (Setup's do). A new file goes into `UI_FILES` in `lib.rs` (a test fails otherwise; another runs
`node --check` on every module where Node is installed).

```
src/ui/common.js, common.css   both parts: $ / el / button, post / getJson; the colours
src/ui/operate.html            Operate: the page, its build and socket port, modulepreload of every module
  operate/main.js      render: every state the show sends, the keys for a keyboard
  operate/link.js      the WebSocket and polling, message / act, the state as last received
  operate/view.js      grid or arrange mode, and when either is built again
  operate/layout.js    the show's layout (order, visibility per row, names, caps), saved and pending
  operate/layers.js    the 8 layers of an ME, the one shown, a scene's rows
  operate/grid.js      the grid (layers, SEL, KEY, PGM, PVW) and its tally
  operate/arrange.js   the arrange mode: every layer of the ME, scenes dragged into place
  operate/strip.js     the SEL strip: the selected scene, presets, its controls kept up to date
  operate/controls.js  one control per kind (fader, hue fader, switch, choice, pad, images, text, event)
  operate/settings.js  a scene's restart on take, frame rate, resolution, name, rows
  operate/follow.js    what a value follows (beat or sound), its flyout
  operate/beat.js      tempo, TAP, the sound input
  operate/mes.js       the ME bar and the red alarm bar
  operate/health.js    dropped frames and load (sparklines), a scene's cost
  operate/master.js    the ME's brightness, the APC's fader marks
  operate/more.js      behind ⋯: AUTO rate, keys, automix, switches, the log
  operate/flyout.js, widgets.js, awake.js   flyouts; slider, fader, name field; the iPad's display stays on
  operate/base.css, grid.css, strip.css     in this order
src/ui/setup.html              Setup
  setup/main.js        loads the routing, polls which outputs are down
  setup/state.js       the routing applied and as edited, sent to the show, undo
  setup/board.js       render: MEs and feeds, outputs, the wires between
  setup/cards.js       an output's card, an ME's feeds, the add buttons, an output's brightness
  setup/model.js       feeds, DeckLink specs, an output's key
  setup/identify.js    the test image on the outputs
  setup/me.js          an ME's settings (the show starts again)
  setup/wizard.js      the DeckLink wizard
  setup/setup.css
```
