# web-ui

**The page that runs a show: Live, Timelines and Setup (Scenes, Routing with its surfaces, Show). TypeScript, no framework, one bundle, served by the switcher.**

```
  Rust (laterna-control-web) ──state in parts──► Connection ──► Show (core/) ──events──► extensions draw
                             ◄──── Command ───── Connection ◄── Show.send ◄───────────── extensions
```

- `src/core/`: the show as the page knows it, without DOM. `Show` holds the state as last received and says which parts changed;
  a value changed here is shown at once, and is the show's again when that has it.
- `src/hosts/`: what extensions work with: the window and its screens, dialogs (also the question before the show is interrupted), controls, faders, actions and keys, flyouts, linked folders and sound files.
- `src/extensions/<name>/`: a feature each (alarms, animations, apc, arrange, automix, awake, beat, brightness, colors, delay-measure, grid, health, help, images, mes, music-player, renders, routing, scene-strip, show-menu, show-setup, sound-outputs, speed-editor, timeline, transition). They never import each other: they meet in `core/`, by an
  action, or in a place of the window.
- `src/generated/`: the types of the JSON, from the Rust types (`mise r ui:types`). Never edited.
- `src/extensions.ts`: the list of them; `src/main.ts`: the start.

A **command** goes to the switcher (`Command` in Rust); an **action** is what the page does, by name (keys and buttons run it).

## An extension

```ts
export const tapTempo: Extension = {
  id: "tap-tempo",
  activate({ show, window, actions, subscriptions }) {
    const button = html`<button class="side-button">TAP</button>`;
    onPress(button, () => show.send({ do: "tap" }));
    subscriptions.push(window.addTo("side", button, 20));
  },
};
```

`grid` is a good one to read first. Why it is built this way: docs/agent-notes/web-ui-architecture-2026-12-21.md.

## Rules

ESLint checks them: which folder may import which, no DOM in `core/` and `model/`, small functions. CSS is BEM
(`block__element--modifier`), one declaration per line, imported by the view it belongs to.

## Commands

```sh
mise r ui:install   # the tools, once and when the lockfile changes
mise r ui:check     # types, lint, tests
mise r ui:types     # src/generated/ from the Rust types
mise r ui:build     # dist/ (committed; laterna:build runs it first)
```
