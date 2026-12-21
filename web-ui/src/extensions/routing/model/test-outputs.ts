import type { Me, Outputs } from "../../../generated/index.ts";
import type { OutputRoute } from "./outputs/output.ts";

/** For tests: STAGE with a floating window and a DeckLink card, LED with a rate of its own and a Syphon output. */
export function testOutputs(more: Partial<Outputs> = {}): Outputs {
  const routes: OutputRoute[] = [
    { window: true, me: "STAGE", feed: "program", ftb: true },
    { decklink: "1:1080p50:fillkey", me: "STAGE", feed: "dsks", ftb: true },
    { syphon: "Laterna", me: "LED", feed: "clean", ftb: false },
  ];
  return {
    mes: [{ name: "STAGE", size: [1920, 1080], dsks: 2 }, { name: "LED", size: [768, 256], dsks: 0 }],
    routes,
    windows: { STAGE: { open: true, has: true, display: null }, LED: { open: false, has: false, display: null }, "": { open: false, has: false, display: null } },
    displays: ["LED wall", "Beamer"],
    frameRate: 50,
    show: { frameRate: 50, mes: [{ name: "STAGE", dsks: null, frameRate: null }, { name: "LED", dsks: 0, frameRate: 30 }] },
    run: 1,
    down: [],
    devices: [{ id: "1", name: "DeckLink Duo", modes: ["1080p50", "1080p25"] }],
    setup: { running: false },
    syphon: true,
    saves: true,
    ...more,
  } as Outputs;
}

/** An ME as the live state has it, with something on program. */
export function liveMe(name: string, more: Partial<Me> = {}): Me {
  return { name, program: { scene: "g/s", renderMs: 1 }, dsks: [], fadeToBlack: { level: 0, on: false, rate: 1 }, ...more } as unknown as Me;
}
