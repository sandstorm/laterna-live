import type { Outputs } from "../../../../generated/index.ts";
import { sameJson } from "../../../../core/json/json.ts";
import { deckLinkText, ownFrameRate, parseDeckLink } from "../outputs/decklink.ts";
import { MULTIVIEW, asShown, filledDisplay, outputKey, sourceKey, type OutputRoute, type Source } from "../outputs/output.ts";

/** A routing: the outputs with what each shows, and the show's frame rate. Never changed: a change makes another one. */
export interface Plan {
  readonly routes: readonly OutputRoute[];
  readonly frameRate: number;
}

/** The output with this key. */
export function findOutput(plan: Plan, key: string | null): OutputRoute | undefined {
  return plan.routes.find((route) => outputKey(route) === key);
}

export function addOutput(plan: Plan, route: OutputRoute): Plan {
  return { ...plan, routes: [...plan.routes, asShown(route)] };
}

export function changeOutput(plan: Plan, key: string, change: Partial<OutputRoute>): Plan {
  return { ...plan, routes: plan.routes.map((route) => (outputKey(route) === key ? asShown({ ...route, ...change }) : route)) };
}

export function removeOutput(plan: Plan, key: string): Plan {
  return { ...plan, routes: plan.routes.filter((route) => outputKey(route) !== key) };
}

export function sameRoute(a: OutputRoute, b: OutputRoute): boolean {
  return sameJson(a, b);
}

/** The show at `rate`; its DeckLink outputs go along where the card has that mode. */
export function withFrameRate(plan: Plan, rate: number, info: Outputs): Plan {
  return { frameRate: rate, routes: plan.routes.map((route) => atRate(route, rate, info)) };
}

function atRate(route: OutputRoute, rate: number, info: Outputs): OutputRoute {
  if (route.decklink === undefined || ownFrameRate(info, route.me)) return route;
  const spec = parseDeckLink(route.decklink);
  const size = spec.mode.match(/^(\d+p)[\d.]+$/)?.[1];
  const modes = info.devices.find(({ id }) => id === spec.device)?.modes ?? [];
  const mode = size && modes.find((each) => each === size + rate);
  return mode ? { ...route, decklink: deckLinkText({ ...spec, mode }) } : route;
}

/** What a route takes from its source. */
export function from({ me, feed, multiview }: Source): Source {
  return { me, feed, multiview: multiview || undefined };
}

/** What a new window shows: the first ME's program that no window shows yet, then the multiview, then the first ME again. */
export function sourceOfNewWindow({ routes }: Plan, info: Outputs): Source {
  const programs = info.mes.map(({ name }): Source => ({ me: name, feed: "program" }));
  const isShown = (source: Source) => routes.some((route) => route.window && sourceKey(route) === sourceKey(source));
  return [...programs, MULTIVIEW].find((source) => !isShown(source)) ?? programs[0] ?? MULTIVIEW;
}

/** The first number no window has. */
export function freeWindowId({ routes }: Plan): number {
  let id = 1;
  while (routes.some(({ window }) => window?.id === id)) id++;
  return id;
}

/** The displays no open window but `key`'s fills, in any of `plans` (one that is to move leaves its display only with Apply). */
export function freeDisplays(plans: readonly Plan[], info: Outputs, key?: string): number[] {
  const others = plans.flatMap(({ routes }) => routes).filter((route) => route.open && outputKey(route) !== key);
  const taken = others.map(filledDisplay);
  return info.displays.map((_, display) => display).filter((display) => !taken.includes(display));
}

/** A Syphon name no other output has. */
export function freeSyphonName({ routes }: Plan): string {
  let name = "Laterna";
  for (let k = 2; routes.some(({ syphon }) => syphon === name); k++) name = `Laterna ${k}`;
  return name;
}
