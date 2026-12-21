import type { Outputs } from "../../../../generated/index.ts";
import { parseDeckLink } from "../outputs/decklink.ts";
import { displayName, ownTitle, sourceName, titleOf } from "../outputs/names.ts";
import { isFloating, outputKey, type OutputRoute } from "../outputs/output.ts";
import { findOutput, sameRoute, type Plan } from "./plan.ts";

/** What `draft` changes in `applied`, in words. */
export function changesOf(applied: Plan, draft: Plan, info: Outputs): string[] {
  const frameRate = draft.frameRate === applied.frameRate ? [] : [`show: ${applied.frameRate} → ${draft.frameRate} fps`];
  const changed = draft.routes.flatMap((route) => outputChanges(findOutput(applied, outputKey(route)), route, info));
  const removed = applied.routes.filter((route) => !findOutput(draft, outputKey(route))).map((route) => `${titleOf(route, info).name}: removed (stops sending)`);
  const restarts = restartedDeckLinks(applied, draft, info).map((me) => `the DeckLink outputs of ${me} restart: black for about a second`);
  return [...frameRate, ...changed, ...removed, ...restarts];
}

/** The MEs whose set of DeckLink outputs changes: each opens all of them again, so that they start together, in sync. */
export function restartedDeckLinks(applied: Plan, draft: Plan, info: Outputs): string[] {
  const deckLinksOf = ({ routes }: Plan, me: string) =>
    routes
      .filter((route) => route.me === me && route.open && route.decklink !== undefined)
      .map(({ decklink }) => decklink)
      .sort()
      .join("|");
  return info.mes.map(({ name }) => name).filter((me) => deckLinksOf(applied, me) !== "" && deckLinksOf(applied, me) !== deckLinksOf(draft, me));
}

function outputChanges(was: OutputRoute | undefined, route: OutputRoute, info: Outputs): string[] {
  const { name } = titleOf(route, info);
  if (!was) return [`${name}: new, shows ${shows(route, info)}`];
  if (was.open !== route.open) return [`${name}: ${route.open ? `on, shows ${shows(route, info)}` : "off"}`];
  const renamed = was.name === route.name ? [] : [`${ownTitle(route, info).name}: ${route.name ? `called “${route.name}”` : "without a name"}`];
  if (sameRoute({ ...was, name: undefined }, { ...route, name: undefined })) return renamed;
  return [...renamed, `${name}: ${shows(was, info)} → ${shows(route, info)}${signalChange(was, route)}`];
}

function shows(route: OutputRoute, info: Outputs): string {
  const where = !route.window ? "" : isFloating(route) ? " in a floating window" : ` on ${displayName(route.display!, info)}`;
  return `${sourceName(route)}${where}${route.ftb || route.multiview ? "" : " (no FTB)"}`;
}

function signalChange(was: OutputRoute, route: OutputRoute): string {
  if (route.decklink === undefined || was.decklink === route.decklink) return "";
  const signal = (text = "") => {
    const spec = parseDeckLink(text);
    return `${spec.signal} ${spec.mode}`;
  };
  return ` (${signal(was.decklink)} → ${signal(route.decklink)})`;
}
