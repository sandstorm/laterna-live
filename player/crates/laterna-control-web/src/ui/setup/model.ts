// Outputs and feeds as the routing names them: an ME's feeds, DeckLink specs, an output's key.
import type { FrameRate, Route, RouteAsked } from "../generated/index.ts";

/** a feed of an ME (laterna_core::route::Feed) */
export interface Feed {
  id: string;
  label: string;
  desc: string;
  /** the layers its pictogram shows: "bg", "k1", "k2" */
  pic: string[];
}

/** An ME's feeds (route.rs): program, clean, one per key layer, all keys. */
export function feedsOf(keys: number): Feed[] {
  const keyPicture = (k: number) => (k % 2 ? "k2" : "k1");
  const keyFeeds = Array.from({ length: keys }, (_, k) => ({
    id: `key${k + 1}`,
    label: `KEY ${k + 1}`,
    desc: `key ${k + 1} alone, on transparent`,
    pic: [keyPicture(k)],
  }));
  return [
    { id: "program", label: "PROGRAM", desc: "everything on air", pic: ["bg", "k1", "k2"] },
    { id: "clean", label: "CLEAN", desc: "without the keys", pic: ["bg"] },
    ...keyFeeds,
    { id: "keys", label: "KEYS", desc: keys === 2 ? "both keys, on transparent" : "all keys, on transparent", pic: ["k1", "k2"] },
  ];
}

/** every feed name the routing may use (for labels): up to 8 keys */
export const FEEDS = feedsOf(8);

export function feedLabel(feed: string): string {
  return FEEDS.find((f) => f.id === feed)?.label ?? feed;
}

/** what comes out of a DeckLink output */
export const SIGNALS: Record<string, string> = {
  fill: "Fill (picture)",
  key: "Key (alpha as grey)",
  fillkey: "Fill + Key (2 connectors)",
  internal: "Card keys it over its input",
};

export function copyRoutes(routes: RouteAsked[]): RouteAsked[] {
  return routes.map((r) => ({ ...r }));
}

/** An output's identity: what stays when its settings change (an ME's window, a DeckLink device, a Syphon name). */
export function outputKey(r: Route): string {
  if (r.window) return "window:" + r.me;
  if (r.decklink !== undefined) return "decklink:" + r.decklink.split(":")[0];
  if (r.syphon !== undefined) return "syphon:" + r.syphon;
  return "png:" + r.png;
}

export function sameRoute(a: Route, b: Route): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}

/** a DeckLink spec, "<device>:<mode>:<signal>[:psf]", in parts */
export interface DeckLinkSpec {
  dev: string;
  mode: string;
  signal: string;
  psf: boolean;
}

export function parseDeckLink(spec: string): DeckLinkSpec {
  const [dev, ...rest] = spec.split(":");
  const parsed = { dev, mode: "1080p50", signal: "fill", psf: false };
  for (const part of rest) {
    if (SIGNALS[part]) parsed.signal = part;
    else if (part === "psf") parsed.psf = true;
    else if (part) parsed.mode = part;
  }
  return parsed;
}

export function deckLinkSpec(d: DeckLinkSpec): string {
  return [d.dev, d.mode, d.signal].join(":") + (d.psf ? ":psf" : "");
}

/** Frames per second of a DeckLink mode (1080i50: 25). */
export function modeFps(mode: string): number | null {
  const m = mode.match(/^\d+([ip])([\d.]+)$/);
  if (!m) return null;
  const fieldsPerFrame = m[1] === "i" ? 2 : 1;
  return Number(m[2]) / fieldsPerFrame;
}

/** A frame rate as show.json has it (50, 59.94, "60000/1001") in frames per second, to two decimals. */
export function framesPerSecond(rate: FrameRate): number {
  if (typeof rate === "number") return rate;
  const [frames, seconds] = rate.split("/").map(Number);
  return Math.round((frames / (seconds || 1)) * 100) / 100;
}
