# laterna-control-web

**The Web UI that runs a show: Operate (a browser or an iPad on the LAN) and Setup (routing, MEs, DeckLink).**

An adapter: it operates the show only through laterna-core's `Command`s and reads it only from its `Snapshot`.

## Timelines

The screen "Timelines" (`ui/operate/timeline/`): `model` (a timeline as a value and what is done to it), `content` (fetched by
revision, changed at once, told to the show edit by edit; undo of this page's own edits), `tracks`, `library`, `clip-strip`,
`transport`, `screen`. Every drag tells the show as it goes: an ME that shows the timeline shows the edit.

## Operating a show, briefly

The show runs on one machine (the GPU, the HDMI and DeckLink outputs); the operator stands somewhere else with an
iPad. So the operator's screen is a web page, served by this crate on the same machine, on the LAN, with a PIN in its
address:

```
http://show-mac.local:8600/?pin=4711
```

Operate shows a grid: one column per scene, rows PVW (cued), PGM (on air) and the DSKs (downstream keys), one strip per ME
(a mix effects bus: an output with its own program, e.g. the LED wall). A press sends a `Command` of laterna-core as
JSON: its target first, then what to do (`"do"`) and its values:

```rust
use serde_json::json;

let press = json!({"me": 0, "do": "cue", "scene": "led/01-waves"}); // PVW button of scene led/01-waves on ME 0
let key = json!({"me": 0, "dsk": 1, "do": "arm", "scene": "lt/a", "armed": true}); // DSK 2's row
let slider = json!({"scene": "led/01-waves", "do": "setValue", "name": "speed", "value": 0.5}); // a control of that scene
let tap = json!({"do": "tap"}); // the tempo
```

and it shows what comes back about 30 times a second: the show's state as one JSON object (the scenes, the MEs
with tally, timing and health, the beat, the log). Setup (`/setup`) changes the routing: which ME goes to which HDMI
display, DeckLink card or Syphon server.

## Core Idea

```
  Operate (ui/operate.html) ──WebSocket / POST /api/command──► Command (or a list) ──► SwitcherHandle::send   (the CommandInbox carries it out)
  Setup (ui/setup.html) ──────── POST ──► RoutingRequest (messages), MeEdit list, WizardRequest, retry
                                              ──► Command with a RequestId ──► ask: waits until the snapshot answers that id
                                                                                         (applying waits for every ME)

  SwitcherHandle::snapshot() ──► Arc<Snapshot> ──► ui_state::state ──► UiState ──► JSON text, built once per snapshot ──► every open Operate
                                       ├─► ui_state::outputs ──► Outputs ──► GET /api/outputs
                                       └─► ui_state::wizard  ──► WizardState ──► GET|POST /api/setup (the DeckLink setup's question)

  the Rust types of that JSON ──► typescript::write ──► src/ui/generated/*.ts (mise r ui:types) ──► imported by the UI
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

`handle` is a `laterna_core::api::handle::SwitcherHandle` (`handle::pair()`; the show keeps the CommandInbox). The server runs on its own threads until the process ends.

## Output

- **Commands** on the handle, as the UI sent them: `Command::Me(me, MeCommand::Cue { scene })`, `Command::Scene(scene,
  …)`, … Every command names its ME; scenes are named by id, never by index. A POST of Setup that has an answer
  (routing, retry, MEs, a DeckLink setup step) sends its command with a fresh `RequestId` and answers the HTTP request
  once the snapshot carries that id (`Snapshot::answers`), 60 s at most.
- **The URL** to print: `http://<lan address>:<port>/?pin=…` (and the machine's `.local` name, which survives DHCP).
- Errors in a command go back to that UI only (`{"ok": false, "error": …}`); it shows them. Of a list, none is sent
  when one is wrong. What Setup sends that is no `Command` (a routing with its windows) is read in `messages`.

## Example: what a press in Operate becomes

```rust
use laterna_control_web::messages::commands;
use laterna_core::api::command::{Command, MeCommand, MeId};
use serde_json::json;

// What the page sends is the command: no state of the page needed to read it.
let press = commands(&json!({"me": 1, "do": "program", "scene": "led/01-waves"}))?;
assert_eq!(press, [Command::Me(MeId(1), MeCommand::Program { scene: "led/01-waves".into() })]);

// Several at once (a frame's values), carried out in their order.
let two = commands(&json!([{"me": 0, "do": "cut"}, {"do": "tap"}]))?;
assert_eq!(two.len(), 2);

// What makes no command: its error is the text Operate shows.
assert!(commands(&json!({"do": "cue", "scene": "led/01-waves"})).is_err()); // which ME?
assert!(commands(&json!({"do": "quit"})).is_err()); // no such command
```

## The UI's files

TypeScript (strict) in `src/ui/`, bundled by esbuild into one ES module per page, `src/ui/bundle/operate.js` and
`setup.js`; those and the CSS are compiled into the crate and served at `/ui/<file>` behind the PIN like everything
else. The bundles are committed, so `cargo build` needs no Node. The build tools are npm packages of this crate
(`package.json`, pinned in `package-lock.json`, devDependencies only): `typescript` (the checker), `esbuild`, and
`htl` and `idiomorph`, which end up in the bundles.

```sh
mise r ui:install   # npm ci into node_modules (once, and when the lockfile changes)
mise r ui:types     # src/ui/generated/: the TypeScript types of the JSON, from the Rust types (cargo run --example export-ts)
mise r ui:check     # tsc: the type check
mise r ui:build     # the bundles (laterna:build runs it first)
```

`cargo test` fails when src/ui/generated/ is not that of the Rust types, type-checks, and fails when a bundle is not that of the sources, where the tools are installed (else it
says it skipped). A new CSS file goes into `UI_FILES` in `ui_files.rs` (a test fails otherwise).

How a view is written: `html` from common.ts (Observable's Hypertext Literal: values are escaped, an attribute that
is null or false is left out, `onclick=${f}` sets the handler, line breaks in a template are only formatting). A view
drawn whole from each state goes into the page with `morphChildren` (idiomorph): what stays keeps its focus, an open
menu and its scroll position. The grid and the SEL strip change many times a second; they are built when the layout
or the scene changes (the grid morphed too: its scroller, a swipe and the button under a finger stay), and in between
only their classes and values are set.

Where Operate keeps state: the show has it (`link.ts`, the state as last received), and every view is drawn from that.
What only the page knows is in the one object `ui` (`ui.ts`). A value of the show that the operator changes (the bank,
SEL, the arrangement, a look) goes through `change` in `changes.ts`: shown at once, sent, and the show's again once the
show has it or 3 seconds are over. Only a gesture while it lasts (a swipe, a drag, a held fader) stays in its module.

The JSON the switcher sends and takes is
typed in Rust (`ui_state`, laterna-core's `Command` and requests, `messages`, and the types in them); `src/ui/generated/` holds their
TypeScript, one file per type and `index.ts` for all, and the UI imports its types from there.

```
src/ui/generated/              the JSON's types, generated (mise r ui:types): UiState, Command (with MeCommand,
                               DskCommand, SceneCommand), Outputs, SetupRoute, WizardRequest, WizardState, … ; index.ts
                               exports them all
src/ui/common.ts, common.css   both pages: byId, html / svg templates, morphChildren, post / getJson; the colours, buttons, top bar
src/ui/operate.html            Operate: the page, its build and socket port
  operate/main.ts      render: every state the show sends, the keys for a keyboard
  operate/link.ts      the WebSocket and polling, send (commands), onActiveMe / onDsk / onScene, the state as last received
  operate/ui.ts        what only this page holds, in one object; what the device keeps (localStorage)
  operate/changes.ts   values of the show changed here, shown until the show has them
  operate/selection.ts SEL: the selected scene
  operate/pages.ts     the banks' scroller: swipes, and the way to the shown bank
  operate/arrangement.ts the show's arrangement (order, buttons per row, banks)
  operate/looks.ts     each scene's look (role, name, restart on take, frame rate cap, resolution)
  operate/banks.ts     the 8 banks of an ME, the one shown, a scene's rows
  operate/grid.ts      the grid (banks, SEL, KEY, PGM, PVW) and its tally
  operate/arrange.ts   the screen "Edit": every bank of the ME; arrange-drag.ts: scenes dragged into place
  operate/slots.ts     what arrange changes: a scene put in a place, the column count, a bank's name, RESET
  operate/strip.ts     the SEL strip: the selected scene, presets, its controls kept up to date
  operate/controls.ts  one control per kind (fader, hue fader, switch, choice, pad, images, text, event)
  operate/faders.ts    the ranged number's fader and the colour's hue fader
  operate/picker.ts    the colour picker, a flyout: hue disc, brightness, hex, a scene's colours connected
  operate/editing.ts   the control in hand (state updates leave it alone), values sent once a frame
  operate/pad.ts, images.ts   the point and image controls
  operate/settings.ts  a scene's restart on take, frame rate, resolution, name, rows
  operate/animation.ts what moves a value (beat or sound), its flyout
  operate/beat.ts      tempo, TAP, the sound input
  operate/mes.ts       the ME button and its MEs; what is wrong now, red in the top bar
  operate/health.ts    dropped frames and load (sparklines), a scene's cost
  operate/brightness.ts the ME's brightness, the APC's fader marks
  operate/more.ts      the menu: AUTO rate, DSKs, switches, the log
  operate/automix.ts   the AUTOMIX button's flyout: gap and take
  operate/flyout.ts, widgets.ts, awake.ts   flyouts; slider, fader, name field; the iPad's display stays on
  operate/base.css, grid.css, strip.css     in this order
src/ui/setup.html              Setup
  setup/main.ts        loads the routing, polls which outputs are down
  setup/state.ts       the routing applied and as edited, sent to the show, undo
  setup/words.ts       an output's name, a display's, what the draft changes, in words
  setup/board.ts       render: MEs and feeds, outputs, the wires between
  setup/cards.ts       an output's card, an ME's feeds
  setup/decklink.ts    a DeckLink output's menus, connectors and what may be wrong
  setup/add.ts         the buttons for a new output
  setup/trim.ts        an output's brightness, live while dragged
  setup/model.ts       feeds, DeckLink specs, an output's key, frame rates
  setup/identify.ts    the test image on the outputs
  setup/me.ts          an ME's settings (the show starts again)
  setup/wizard.ts      the DeckLink wizard
  setup/setup.css
src/ui/bundle/         operate.js, setup.js: built by build.ts, committed
```
