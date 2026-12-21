import type { MeEdit, Outputs, Surface } from "../../../../generated/index.ts";
import { meChanges, sizeOf } from "../mes/me-edits.ts";
import { parseDeckLink } from "../outputs/decklink.ts";
import { ownTitle, placeOf, sourceName, titleOf } from "../outputs/names.ts";
import { outputKey, type OutputRoute } from "../outputs/output.ts";
import { isSameMe, onNamesOf } from "./mes.ts";
import { findOutput, sameOrder, sameRoute, type Plan } from "./plan.ts";
import { findSurface } from "./surfaces.ts";

/** What `draft` changes in `applied`, in words. */
export function changesOf(applied: Plan, draft: Plan, info: Outputs): string[] {
  const frameRate = draft.frameRate === applied.frameRate ? [] : [`show: ${applied.frameRate} → ${draft.frameRate} fps`];
  const added = draft.mes.filter((me) => !applied.mes.some((was) => isSameMe(was, me))).map((me) => `${me.name}: new, ${sizeOf(me)}`);
  const mes = applied.mes.flatMap((was) => changesOfMe(was, draft, applied.frameRate));
  // (an output or a surface does not change because its ME gets another name)
  const before = onNamesOf(applied, draft);
  const surfaces = surfaceChanges(before, draft);
  const changed = draft.routes.flatMap((route) => outputChanges(findOutput(before, outputKey(route)), route, { info, before, draft }));
  const removed = applied.routes.filter((route) => !findOutput(draft, outputKey(route))).map((route) => `${titleOf(route, info).name}: removed (stops sending)`);
  const order = sameOrder(applied, draft) ? [] : ["outputs: other order"];
  return [...frameRate, ...mes, ...added, ...surfaces, ...changed, ...removed, ...order];
}

function changesOfMe(was: MeEdit, draft: Plan, showRate: number): string[] {
  const me = draft.mes.find((each) => isSameMe(was, each));
  if (!me) return [`${was.name}: removed`];
  const changes = meChanges(was, me, showRate);
  return changes.length ? [`${was.name}: ${changes.join(", ")}`] : [];
}

/** "Surface “Wall”: new, on LED PROGRAM", "…: LED PROGRAM → LED CLEAN", "…: called “Floor”", "…: removed". */
function surfaceChanges(before: Plan, draft: Plan): string[] {
  const title = (surface: Surface) => `Surface “${surface.name}”`;
  const changed = draft.surfaces.flatMap((surface) => {
    const was = findSurface(before, surface.id);
    if (!was) return [`${title(surface)}: new, on ${sourceName(surface)}`];
    const renamed = was.name === surface.name ? [] : [`${title(was)}: called “${surface.name}”`];
    const input = sourceName(was) === sourceName(surface) ? [] : [`${title(surface)}: ${sourceName(was)} → ${sourceName(surface)}`];
    return [...renamed, ...input];
  });
  const removed = before.surfaces.filter(({ id }) => !findSurface(draft, id)).map((surface) => `${title(surface)}: removed`);
  return [...changed, ...removed];
}

/** What the words of an output's changes look up. */
interface Words {
  readonly info: Outputs;
  readonly before: Plan;
  readonly draft: Plan;
}

function outputChanges(was: OutputRoute | undefined, route: OutputRoute, words: Words): string[] {
  const { info } = words;
  const { name } = titleOf(route, info);
  const fed = (of: OutputRoute) => fedWith(of, words);
  if (!was) return [`${name}: new, shows ${shows(route, words)}`];
  if (was.open !== route.open) return [`${name}: ${route.open ? `on, shows ${shows(route, words)}` : "off"}`];
  const renamed = was.name === route.name ? [] : [`${ownTitle(route, info).name}: ${route.name ? `called “${route.name}”` : "without a name"}`];
  if (sameRoute(plain(was), plain(route))) return renamed;
  const sides = [fed, (of: OutputRoute) => (of.window ? placeOf(of.window, info) : ""), signalOf, sectionOf].map((side) => [side(was), side(route)]);
  const changes = sides.filter(([before, after]) => before !== after).map(([before, after]) => `${before} → ${after}`);
  return [...renamed, `${name}: ${changes.join(", ") || "other settings"}`];
}

/** Without what is said elsewhere: its name, and on a surface the surface's input. */
function plain(route: OutputRoute): OutputRoute {
  return { ...route, name: undefined, ...(route.surface === undefined ? {} : { me: "", feed: "program" }) };
}

function shows(route: OutputRoute, words: Words): string {
  return `${fedWith(route, words)}${route.window ? `, ${placeOf(route.window, words.info)}` : ""}`;
}

/** What it shows: a feed, or a surface (by its name now, else as it was). */
function fedWith(route: OutputRoute, { before, draft }: Words): string {
  const surface = findSurface(draft, route.surface) ?? findSurface(before, route.surface);
  const source = surface ? `surface “${surface.name}”` : sourceName(route);
  return `${source}${route.ftb ? "" : " (no FTB)"}`;
}

function sectionOf({ section }: OutputRoute): string {
  if (!section) return "the whole picture";
  const { x, y, width, height, angle } = section;
  return `${Math.round(width)}×${Math.round(height)} at ${Math.round(x)}, ${Math.round(y)}${angle ? `, ${angle}°` : ""}`;
}

function signalOf({ decklink }: OutputRoute): string {
  if (decklink === undefined) return "";
  const { mode, signal } = parseDeckLink(decklink);
  return `${mode} ${signal}`;
}
