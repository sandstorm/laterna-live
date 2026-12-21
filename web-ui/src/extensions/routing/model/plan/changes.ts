import type { Outputs } from "../../../../generated/index.ts";
import { parseDeckLink } from "../outputs/decklink.ts";
import { ownTitle, placeOf, sourceName, titleOf } from "../outputs/names.ts";
import { outputKey, type OutputRoute } from "../outputs/output.ts";
import { findOutput, sameRoute, type Plan } from "./plan.ts";

/** What `draft` changes in `applied`, in words. */
export function changesOf(applied: Plan, draft: Plan, info: Outputs): string[] {
  const frameRate = draft.frameRate === applied.frameRate ? [] : [`show: ${applied.frameRate} → ${draft.frameRate} fps`];
  const changed = draft.routes.flatMap((route) => outputChanges(findOutput(applied, outputKey(route)), route, info));
  const removed = applied.routes.filter((route) => !findOutput(draft, outputKey(route))).map((route) => `${titleOf(route, info).name}: removed (stops sending)`);
  return [...frameRate, ...changed, ...removed];
}

function outputChanges(was: OutputRoute | undefined, route: OutputRoute, info: Outputs): string[] {
  const { name } = titleOf(route, info);
  if (!was) return [`${name}: new, shows ${shows(route, info)}`];
  if (was.open !== route.open) return [`${name}: ${route.open ? `on, shows ${shows(route, info)}` : "off"}`];
  const renamed = was.name === route.name ? [] : [`${ownTitle(route, info).name}: ${route.name ? `called “${route.name}”` : "without a name"}`];
  if (sameRoute({ ...was, name: undefined }, { ...route, name: undefined })) return renamed;
  const sides = [fedWith, (of: OutputRoute) => (of.window ? placeOf(of.window, info) : ""), signalOf, sectionOf].map((words) => [words(was), words(route)]);
  const changes = sides.filter(([before, after]) => before !== after).map(([before, after]) => `${before} → ${after}`);
  return [...renamed, `${name}: ${changes.join(", ") || "other settings"}`];
}

function shows(route: OutputRoute, info: Outputs): string {
  return `${fedWith(route)}${route.window ? `, ${placeOf(route.window, info)}` : ""}`;
}

function fedWith(route: OutputRoute): string {
  return `${sourceName(route)}${route.ftb ? "" : " (no FTB)"}`;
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
