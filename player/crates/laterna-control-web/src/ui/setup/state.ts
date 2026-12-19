// The routing: as the show has it (applied) and as it is being edited (draft); what goes to the show and back.
import { byId, getJson, postJson } from "../common.ts";
import type { Outputs, RouteAsked, RoutingReply } from "../generated/index.ts";
import { copyRoutes, outputKey, sameRoute, parseDeckLink, deckLinkSpec, feedLabel, framesPerSecond } from "./model.ts";
import { render } from "./board.ts";
import { showWizard } from "./wizard.ts";

/** the routing before a change, to go back to */
export interface UndoStep {
  routes: RouteAsked[];
  fps?: number;
  /** what the change was, in words */
  what: string;
}

/** a change of the draft against what is applied, in words */
export interface Change {
  text: string;
  /** it takes something off air */
  warn: boolean;
}

/** Setup's state; every view is drawn from it (board.ts) */
export const setup = {
  /** what the switcher said last (GET /api/outputs); null until it answered */
  info: null as Outputs | null,
  /** the routing in effect */
  applied: [] as RouteAsked[],
  /** the routing as edited (it goes to the show at once) */
  draft: [] as RouteAsked[],
  /** the show's frame rate, applied and edited */
  fps: { applied: 0, draft: 0 },
  /** the output being routed (an index into draft): the next feed tapped goes to it */
  selected: null as number | null,
  /** the routings before the last changes, the last one last */
  undo: [] as UndoStep[],
  /** a change is on its way to the show */
  sending: false,
};

/** what the change on its way takes back (an undo), null: a new change */
let undoing: string | null = null;
/** changes sent so far (an answer from before the last one is old) */
let sends = 0;
/** what to say once, under the board */
let status = "";

/** what the switcher said last; Setup draws nothing before it answered */
export function info(): Outputs {
  if (!setup.info) throw new Error("the outputs are not loaded yet");
  return setup.info;
}

export function selectOutput(index: number | null): void {
  setup.selected = index;
}

export function setStatus(text: string): void {
  status = text;
}
/** what to say once (it is gone after it was shown) */
export function takeStatus(): string {
  const said = status;
  status = "";
  return said;
}

/** the colour of an ME (the wires, the cards) */
export function meColor(name: string): string {
  const index = Math.max(0, info().mes.findIndex((m) => m.name === name));
  return `var(--me${index % 4})`;
}

function deviceName(id: string): string {
  return info().devices.find((d) => d.id === id)?.name ?? `device ${id} (not found now)`;
}

export function displayName(display: number | null | undefined): string {
  if (display === null || display === undefined) return "a window on the main display";
  return info().displays?.[display] ?? `display ${display} (not connected now)`;
}

/** The HDMI output of an ME that has one but no routing for it (opened at the computer). */
function windowRoute(me: string): RouteAsked {
  const window = info().windows?.[me];
  return { window: true, me, feed: "program", ftb: true, on: window?.open ?? false, display: window?.display ?? null };
}

/** The routing with the HDMI outputs as they are now. */
function withWindows(routes: RouteAsked[]): RouteAsked[] {
  const windows = info().windows ?? {};
  const routed = routes.map((r): RouteAsked => {
    if (!r.window) return { ...r, on: r.on !== false };
    return { ...r, on: !!windows[r.me]?.open, display: windows[r.me]?.display ?? null };
  });
  for (const m of info().mes) {
    const hasRoute = routed.some((r) => r.window && r.me === m.name);
    if (windows[m.name]?.has && !hasRoute) routed.push(windowRoute(m.name));
  }
  return routed;
}

/** the error of an output that is down, if it is */
export function downOf(r: RouteAsked): string | undefined {
  return (info().down ?? []).find((d) => outputKey(d.output) === outputKey(r))?.error;
}

/** An output's [icon, name, what it is]. */
export function title(r: RouteAsked): [string, string, string] {
  if (r.window) return ["HDMI", `HDMI ${r.me}`, displayName(r.display)];
  if (r.decklink !== undefined) {
    const dev = parseDeckLink(r.decklink).dev;
    return ["SDI", `DeckLink ${dev}`, deviceName(dev)];
  }
  if (r.syphon !== undefined) return ["SY", `Syphon “${r.syphon}”`, "for other apps on this Mac"];
  return ["PNG", "PNG frames", r.png ?? ""];
}

/** Asks which outputs are down, now; draws the cards again when that changed (or `force`). */
export async function refreshDown(force = false): Promise<void> {
  if (!setup.info || setup.sending) return;
  const sendsBefore = sends;
  let now: Outputs;
  try {
    now = await getJson<Outputs>("/api/outputs");
  } catch {
    return;
  }
  // (the state from before a change that went out meanwhile)
  if (setup.sending || sends !== sendsBefore) return;
  const known = info();
  const downChanged = JSON.stringify(now.down) !== JSON.stringify(known.down);
  known.down = now.down;
  known.windows = now.windows;
  known.displays = now.displays;
  if (takeWindowsOpenedAtTheComputer(now)) force = true;
  if (now.setup?.running && !byId<HTMLDialogElement>("setup").open) showWizard();
  if (downChanged || force) render();
}

/** An output window opened or closed at the computer meanwhile: into the routing. True when something changed. */
function takeWindowsOpenedAtTheComputer(now: Outputs): boolean {
  let changed = false;
  for (const m of info().mes) {
    const opened = now.windows?.[m.name]?.open && !setup.applied.some((r) => r.window && r.me === m.name);
    if (!opened) continue;
    setup.applied.push(windowRoute(m.name));
    if (!setup.draft.some((r) => r.window && r.me === m.name)) setup.draft.push(windowRoute(m.name));
    changed = true;
  }
  for (const applied of setup.applied.filter((r) => r.window)) {
    const isOpen = now.windows?.[applied.me]?.open ?? false;
    if (applied.on === isOpen) continue;
    const edited = setup.draft.find((r) => outputKey(r) === outputKey(applied));
    if (edited && edited.on === applied.on) edited.on = isOpen;
    applied.on = isOpen;
    changed = true;
  }
  return changed;
}

/** Loads the routing from the show (again), forgetting what was edited. */
export async function load(): Promise<void> {
  let loaded: Outputs;
  try {
    loaded = await getJson<Outputs>("/api/outputs");
  } catch {
    byId("msg").textContent = "switcher not reachable";
    return;
  }
  setup.info = loaded;
  setup.applied = withWindows(loaded.routes);
  setup.draft = copyRoutes(setup.applied);
  setup.fps = { applied: loaded.fps, draft: loaded.fps };
  setup.undo = [];
  setup.selected = null;
  render();
  if (loaded.setup?.running) showWizard();
}

/** The show's frame rate; its DeckLink outputs go along where the card has that mode. */
export function setFps(fps: number): void {
  setup.fps.draft = fps;
  for (const r of setup.draft) {
    if (r.decklink === undefined || ownFps(r.me)) continue;
    const spec = parseDeckLink(r.decklink);
    const size = spec.mode.match(/^(\d+p)[\d.]+$/)?.[1];
    const modes = info().devices.find((d) => d.id === spec.dev)?.modes;
    const mode = size && modes?.find((m) => m === size + fps);
    if (mode) r.decklink = deckLinkSpec({ ...spec, mode });
  }
  setup.selected = null;
  render();
}

/** The ME's frame rate where it is not the show's. */
export function ownFps(me: string): number | null {
  const fps = info().show?.mes.find((m) => m.name === me)?.fps;
  return fps === null || fps === undefined ? null : framesPerSecond(fps);
}

/** What the draft changes against what is applied, in words. */
export function changes(): Change[] {
  const { applied, draft } = setup;
  const out: Change[] = [];
  if (setup.fps.draft !== setup.fps.applied) out.push({ text: `show: ${setup.fps.applied} → ${setup.fps.draft} fps`, warn: false });
  const name = (r: RouteAsked) => title(r)[1];
  const shows = (r: RouteAsked) => {
    const where = r.window ? ` on ${displayName(r.display)}` : "";
    return `${r.me} ${feedLabel(r.feed)}${where}${r.ftb ? "" : " (no FTB)"}`;
  };
  const signal = (spec: string | undefined) => {
    const d = parseDeckLink(spec ?? "");
    return d.signal ? `${d.signal} ${d.mode}` : "";
  };
  for (const r of draft) {
    const was = applied.find((a) => outputKey(a) === outputKey(r));
    if (!was) out.push({ text: `${name(r)}: new, shows ${shows(r)}`, warn: false });
    else if (was.on !== r.on) out.push({ text: `${name(r)}: ${r.on ? `on, shows ${shows(r)}` : "off"}`, warn: !r.on });
    else if (!sameRoute(was, r)) {
      const signalChange = r.decklink !== undefined && was.decklink !== r.decklink ? ` (${signal(was.decklink)} → ${signal(r.decklink)})` : "";
      out.push({ text: `${name(r)}: ${shows(was)} → ${shows(r)}${signalChange}`, warn: false });
    }
  }
  for (const a of applied) {
    if (!draft.some((r) => outputKey(r) === outputKey(a))) out.push({ text: `${name(a)}: removed (stops sending)`, warn: false });
  }
  // an ME whose set of DeckLink outputs changes reopens all of them (they start together, in sync)
  const deckLinksOf = (routes: RouteAsked[], me: string) =>
    routes
      .filter((r) => r.me === me && r.on && r.decklink !== undefined)
      .map((r) => r.decklink)
      .sort()
      .join("|");
  for (const m of info().mes) {
    const before = deckLinksOf(applied, m.name);
    if (before !== deckLinksOf(draft, m.name) && before !== "") {
      out.push({ text: `the DeckLink outputs of ${m.name} restart: black for about a second`, warn: true });
    }
  }
  return out;
}

/** What this output showed before the last change (where undo goes back to), if that is something else. */
export function oldWire(r: RouteAsked): RouteAsked | null {
  const was = setup.undo.at(-1)?.routes.find((a) => outputKey(a) === outputKey(r));
  const elsewhere = was && (!r.on || was.me !== r.me || was.feed !== r.feed);
  return was?.on && elsewhere ? was : null;
}

/** Back to the routing before the last change. */
export function undoLast(): void {
  const step = setup.undo.pop();
  if (!step) return;
  setup.draft = copyRoutes(step.routes);
  if (step.fps !== undefined) setup.fps.draft = step.fps;
  setup.selected = null;
  undoing = step.what;
  render();
}

/** Sends what was changed on the page to the show (one change at a time; what changed meanwhile goes after it). */
export async function send(): Promise<void> {
  const before = setup.applied;
  const fpsBefore = setup.fps.applied;
  const routes = copyRoutes(setup.draft);
  const fps = setup.fps.draft;
  const what = changes()
    .map((c) => c.text)
    .join(" · ");
  const undone = undoing;
  undoing = null;
  setup.sending = true;
  try {
    const answer = await postJson<RoutingReply>("/api/outputs", { routes, ...(fps !== fpsBefore ? { fps } : {}) });
    if (!answer.ok && !answer.partly) throw answer.error;
    setup.applied = routes;
    setup.fps.applied = fps;
    if (undone === null) {
      setup.undo.push({ routes: before, fps: fpsBefore, what });
      setup.undo.splice(0, setup.undo.length - 50);
    }
    status = (undone !== null ? "undone: " + undone : what) + (answer.ok ? "" : " · in part: " + answer.error);
  } catch (error) {
    setup.draft = copyRoutes(before);
    setup.fps.draft = fpsBefore;
    setup.selected = null;
    status = "not changed: " + (typeof error === "string" ? error : "switcher not reachable");
  }
  setup.sending = false;
  sends++;
  render();
}
