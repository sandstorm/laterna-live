import type { MeEdit } from "../../../../generated/index.ts";
import type { Plan } from "../plan/plan.ts";
import type { OutputRoute } from "./output.ts";

/** What comes out of a DeckLink output. */
export const SIGNALS: Readonly<Record<string, string>> = {
  fill: "Fill (picture)",
  key: "Key (alpha as grey)",
  fillkey: "Fill + Key (2 connectors)",
  internal: "Card keys it over its input",
};

/** A DeckLink spec, "<device>:<mode>:<signal>[:psf]", in parts. */
export interface DeckLinkSpec {
  readonly device: string;
  readonly mode: string;
  readonly signal: string;
  readonly psf: boolean;
}

export function parseDeckLink(text: string): DeckLinkSpec {
  const [device, ...rest] = text.split(":");
  const spec = { device, mode: "1080p50", signal: "fill", psf: false };
  for (const part of rest) {
    if (SIGNALS[part]) spec.signal = part;
    else if (part === "psf") spec.psf = true;
    else if (part) spec.mode = part;
  }
  return spec;
}

export function deckLinkText({ device, mode, signal, psf }: DeckLinkSpec): string {
  return [device, mode, signal].join(":") + (psf ? ":psf" : "");
}

/** Frames per second of a mode (1080i50: 25). */
export function modeRate(mode: string): number | null {
  const parts = mode.match(/^\d+([ip])([\d.]+)$/);
  if (!parts) return null;
  const fieldsPerFrame = parts[1] === "i" ? 2 : 1;
  return Number(parts[2]) / fieldsPerFrame;
}

/** A connector and what it carries. */
export interface Connector {
  readonly text: string;
  readonly carries: "fill" | "key";
}

export function connectorsOf({ signal }: DeckLinkSpec): Connector[] {
  switch (signal) {
    case "fillkey":
      return [{ text: "SDI A: FILL", carries: "fill" }, { text: "SDI B: KEY", carries: "key" }];
    case "key":
      return [{ text: "SDI: KEY (alpha)", carries: "key" }];
    case "internal":
      return [{ text: "SDI: KEYED OVER INPUT", carries: "fill" }];
    default:
      return [{ text: "SDI: FILL", carries: "fill" }];
  }
}

/** What to know about an output's settings; `wrong`: it may not work so. */
export interface Note {
  readonly text: string;
  readonly wrong: boolean;
}

/** Of a DeckLink output: a signal that does not go with its feed, a mode that is not the frame rate or size of what it shows. */
export function deckLinkNotes(route: OutputRoute, { mes, frameRate }: Plan): Note[] {
  const { mode, signal } = parseDeckLink(route.decklink ?? "");
  const notes = signalNotes(signal, route.feed).map((text) => ({ text, wrong: false }));
  const rate = modeRate(mode);
  const expected = ownFrameRate({ mes }, route.me) ?? frameRate;
  const follows = route.multiview ? "" : `, and ${route.me} with it`;
  if (rate !== null && rate !== expected) notes.push({ text: `runs at ${rate} fps${follows}; the show is at ${expected}`, wrong: false });
  const me = mes.find(({ name }) => name === route.me);
  if (me && !fitsHeight(mode, me.height ?? 0)) notes.push({ text: `${me.name} is ${me.width}×${me.height}: scaled to the mode, with black bars where it does not fill it`, wrong: false });
  return notes;
}

function signalNotes(signal: string, feed: string): string[] {
  const hasBackground = feed === "program" || feed === "clean";
  if (signal !== "fill" && hasBackground) return ["a key signal carries the feed's alpha: with program / clean that is solid where the background is"];
  if (signal === "fill" && !hasBackground) return ["a key feed as fill only: the keys show on black (use Fill + Key for a keyer)"];
  return [];
}

/** Whether pictures of `height` lines go out in `mode` as they are. */
export function fitsHeight(mode: string, height: number): boolean {
  return new RegExp(`^${height}[pi]`).test(mode);
}

/** An ME's frame rate where it is not the show's. */
export function ownFrameRate({ mes }: { readonly mes: readonly MeEdit[] }, me: string): number | null {
  return mes.find(({ name }) => name === me)?.frameRate ?? null;
}
