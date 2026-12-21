import type { Outputs } from "../../../../generated/index.ts";
import { sameJson } from "../../../../core/json/json.ts";
import { deckLinkText, ownFrameRate, parseDeckLink } from "../outputs/decklink.ts";
import { MULTIVIEW, outputKey, type OutputRoute, type Source } from "../outputs/output.ts";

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
  return { ...plan, routes: [...plan.routes, route] };
}

export function changeOutput(plan: Plan, key: string, change: Partial<OutputRoute>): Plan {
  return { ...plan, routes: plan.routes.map((route) => (outputKey(route) === key ? { ...route, ...change } : route)) };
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

/** Why `output` cannot show `source`; null: it can. */
export function whyNot(plan: Plan, output: OutputRoute, source: Source): string | null {
  if (!output.window) return source.multiview ? "the multiview goes to a display or a floating window, not to DeckLink or Syphon" : null;
  const key = outputKey({ ...output, ...from(source) });
  if (key === outputKey(output) || !findOutput(plan, key)) return null;
  return source.multiview ? "the multiview has an output already (one display or floating window)" : `${source.me} has an HDMI output or a floating window already (one per ME)`;
}

/** What a route takes from its source. */
export function from({ me, feed, multiview }: Source): Source {
  return { me, feed, multiview: multiview || undefined };
}

/** What a new window would show: the first ME that has none yet, then the multiview. */
export function sourceWithoutWindow(plan: Plan, info: Outputs): Source | undefined {
  const programs = info.mes.map(({ name }): Source => ({ me: name, feed: "program" }));
  return [...programs, MULTIVIEW].find((source) => !findOutput(plan, outputKey({ window: true, ...source })));
}

/** The displays no other output uses (`key`: the output that asks). */
export function freeDisplays(plan: Plan, info: Outputs, key?: string): number[] {
  const taken = plan.routes.filter((route) => route.window && route.open && outputKey(route) !== key).map(({ display }) => display);
  return info.displays.map((_, display) => display).filter((display) => !taken.includes(display));
}

/** A Syphon name no other output has. */
export function freeSyphonName({ routes }: Plan): string {
  let name = "Laterna";
  for (let k = 2; routes.some(({ syphon }) => syphon === name); k++) name = `Laterna ${k}`;
  return name;
}
