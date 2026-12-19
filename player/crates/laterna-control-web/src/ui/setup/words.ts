// Outputs and changes of the routing in words: an output's name, a display's, what the draft changes.
import type { RouteAsked } from "../generated/index.ts";
import { outputKey, sameRoute, parseDeckLink, feedLabel } from "./model.ts";
import { setup, info } from "./state.ts";

/** a change of the draft against what is applied, in words */
export interface Change {
  text: string;
  /** it takes something off air */
  warn: boolean;
}

/** A DeckLink device by its id. */
function deviceName(id: string): string {
  return info().devices.find((d) => d.id === id)?.name ?? `device ${id} (not found now)`;
}

/** Where an HDMI output shows: a display by its number. */
export function displayName(display: number | null | undefined): string {
  if (display === null || display === undefined) return "a window on the main display";
  return info().displays?.[display] ?? `display ${display} (not connected now)`;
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
