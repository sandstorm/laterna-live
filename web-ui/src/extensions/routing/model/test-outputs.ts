import type { Me, Outputs } from "../../../generated/index.ts";
import { asShown, type OutputRoute } from "./outputs/output.ts";
import { changeOutput, findOutput, type Plan } from "./plan/plan.ts";

/** For tests: STAGE in window 1 and on a DeckLink card, LED with a rate of its own on Syphon. */
export function testOutputs(more: Partial<Outputs> = {}): Outputs {
  const routes: OutputRoute[] = [
    { window: { id: 1, fullScreen: false, keepAfloat: false }, me: "STAGE", feed: "program", ftb: true },
    { decklink: "1:1080p50:fillkey", me: "STAGE", feed: "dsks", ftb: true },
    { syphon: "Laterna", me: "LED", feed: "clean", ftb: false },
  ];
  return {
    mes: [{ name: "STAGE", size: [1920, 1080], dsks: 2 }, { name: "LED", size: [768, 256], dsks: 0 }],
    routes,
    surfaces: [],
    windowMode: "windows",
    displays: ["LED wall", "Beamer"],
    frameRate: 50,
    show: { frameRate: 50, mes: [{ name: "STAGE", dsks: null, frameRate: null }, { name: "LED", dsks: 0, frameRate: 30 }] },
    revision: 4,
    run: 1,
    down: [],
    sizes: [],
    multiviewError: null,
    devices: [{ id: "1", name: "DeckLink Duo", modes: ["1080p50", "1080p25"] }],
    setup: { running: false },
    syphon: true,
    saves: true,
    ...more,
  } as Outputs;
}

/** An output in a window. */
export function windowRoute(id: number, more: Partial<OutputRoute> = {}): OutputRoute {
  return asShown({ window: { id, fullScreen: false, keepAfloat: false }, me: "STAGE", feed: "program", ...more });
}

/** `plan` with window `id` full screen on `display`. */
export function fullScreenOn(plan: Plan, id: number, display: number): Plan {
  const key = `window:${id}`;
  return changeOutput(plan, key, { window: { ...findOutput(plan, key)!.window!, display, fullScreen: true } });
}

/** An ME as the live state has it, with something on program. */
export function liveMe(name: string, more: Partial<Me> = {}): Me {
  return { name, program: { scene: "g/s", renderMs: 1 }, dsks: [], fadeToBlack: { level: 0, on: false, rate: 1 }, ...more } as unknown as Me;
}
