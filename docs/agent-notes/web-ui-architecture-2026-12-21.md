# The Web UI in extensions (2026-12-21)

Written by an agent. The owner's decision: the Web UI is built like `typst-experiment` (Zwiebelfisch): small core, hosts
that offer mechanism, every feature an extension. Look and behaviour stay as they are.

## The cut between Rust and the browser

- **Rust owns the show**: state, rules, time, locks, files. The browser never decides what goes on air.
- **Out**: `Command`s as JSON over the socket, the same ones the APC sends.
- **Back**: the state in five parts: `show` (scenes, groups, arrangement, selection, settings), `controls` (what is set per
  scene: values, presets, animations), `live` (MEs, beat, APC, costs, the values that move by themselves), `timelines`,
  `log`. A message is `{ "type": "state", "parts": { … } }` with the parts whose JSON changed since the last message on this
  socket; the first message has all. A part comes whole, except `controls`: only the scenes that changed, each of them whole.
  (Which scenes there are is said by `show`: controls of a scene not in it are dropped.) A command that was wrong:
  `{ "type": "reply", "ok": false, "error": "…" }`.
- **What is in a timeline** is fetched by revision (`GET /api/timeline`), not pushed.
- **A timeline edit**: the browser computes the finished clips (neighbours cut, clips split) and sends every record that
  changed as one batch. Rust applies the batch to a copy and checks it (no overlap on a track, lengths, unique ids,
  keyframes in order); it stores all of it or nothing. It never trims. A refused batch counts up `refused` in the
  timeline's state: the browser fetches what is there and does the gesture again on that. (Figma and tldraw work like this.)
- **Types** are generated from the Rust types (ts-rs) into `web-ui/src/generated/`.

## The folders

```
web-ui/
  build.ts  eslint.config.js  eslint-rules/  vitest.config.ts  package.json
  src/
    index.html  main.ts          the one page: Live, Edit, Timelines, Routing are its tabs
    generated/                   the JSON's types
    core/<name>/<name>.ts        models without DOM: show, arrangement, …
    hosts/<name>/<name>.ts       mechanism: extension-host, window, actions, controls, connection, dom
    extensions/<name>/<name>.ts  one feature each: <name>.css, model/ (no DOM), views
    testing/                     for *.test.ts only
  dist/                          the bundle, committed, compiled into laterna-control-web
```

Rules (ESLint checks them): `core/` imports only `core/` and `generated/`, and has no DOM; `hosts/` import `core/` and
`hosts/`; an extension imports `core/`, `hosts/` and itself, never another extension; from outside a module only its entry
`<name>.ts` is imported; no re-exports; functions stay under the limits in `eslint.config.js`. State lives in what
`activate` makes, not at the top level of a file.

## How a view follows the show

`Show` (core) holds the state, with this page's own changes that are on their way already in it. A view subscribes to the
parts it draws: `show.onDidChange(["live"], draw)`, and calls `draw()` once itself. An extension is activated
after the first state has come, so `show.state` is always there. A view sets what differs by hand where it is drawn many
times a second (tallies, levels, faders); where that is simpler it draws itself whole and `morphChildren` (idiomorph)
changes what differs.

## Commands and actions

A **command** (`Command`) is what goes to Rust, and only that. An **action** is something the page does, by its name
(`automix.open`): keys run it, and it is how one extension uses another. An action may send commands.

## Routing (was: Setup)

A tab beside Live, Edit and Timelines (`/setup` still opens it). On the left what can be shown: the MEs with their feeds, and
the **multiview**. On the right where it goes: displays (fullscreen), **floating window**, DeckLink, Syphon. The multiview goes
to displays and to a floating window; without a route of its own it is a floating window, as before.

An output can be **named** (`name` of its route, in show.json): the name is on its card and in its test image; without one it is
called as the device calls itself.

**Identify** (held) flashes only while "Test image on all outputs" is on: then every output shows its test image, and the one
that is held flashes. Without the test image it shows that output's image and does not flash.

## Styles

BEM, one declaration per line, a file per module, no ids in selectors. The values of the old files are kept as they are;
only the selectors are new. Tokens (`--red`, `--here`, …) and bare elements are in `hosts/window/window.css`.
