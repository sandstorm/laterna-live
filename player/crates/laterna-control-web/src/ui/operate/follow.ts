// What a value follows: fixed, the beat (a curve over some beats) or the sound (a band's level or its hits); chosen in a flyout.
import { byId, html } from "../common.ts";
import type { Band, Curve, Each, Follow, FollowEnd, Param, ParamValue, Scene } from "../generated/index.ts";
import { currentState, message } from "./link.ts";
import { openFlyout, placeFlyout } from "./flyout.ts";
import { numberInput, toHex, fromHex, formatValue } from "./widgets.ts";

type Choices<T> = [T, string][];

const CURVES: Choices<Curve> = [
  ["sine", "sine"],
  ["triangle", "triangle"],
  ["square", "on / off"],
  ["up", "ramp up"],
  ["down", "ramp down"],
  ["hit", "hit"],
  ["random", "random value"],
  ["randomCurve", "random curve"],
];
const BEATS: Choices<number> = [
  [0.25, "1/4"],
  [0.5, "1/2"],
  [1, "1"],
  [2, "2"],
  [4, "4"],
  [8, "8"],
  [16, "16"],
];
const BANDS: Choices<Band> = [
  ["bass", "bass"],
  ["mid", "mid"],
  ["high", "high"],
  ["all", "all"],
];

// sent at most once a frame per value
const pendingFollows = new Map<string, { id: string; name: string; anim: Follow | null }>();
let sendFrame = 0;
function sendFollow(id: string, name: string, anim: Follow | null): void {
  pendingFollows.set(id + "\n" + name, { id, name, anim });
  if (sendFrame) return;
  sendFrame = requestAnimationFrame(() => {
    sendFrame = 0;
    for (const follow of pendingFollows.values()) message({ anim: follow });
    pendingFollows.clear();
  });
}

function labelOf<T>(choices: Choices<T>, value: T): string {
  return choices.find(([v]) => v === value)?.[1] ?? String(value);
}

/** What a value follows, short, for its button. */
export function followText(follow: Follow | undefined): string {
  if (!follow) return "♩";
  if (follow.mode === "beat") {
    const curve = follow.curve === "randomColor" ? "any colour" : labelOf(CURVES, follow.curve);
    return `♩ ${curve} · ${labelOf(BEATS, follow.beats)}`;
  }
  const hits = !follow.each || follow.each === "level" ? "" : follow.each === "switch" ? " · switch" : " · random";
  return `≋ ${follow.band}${hits}`;
}

/** The button that opens the choice of what the value follows. */
export function followButton(e: Scene, p: Param): HTMLButtonElement {
  const button = html<HTMLButtonElement>`<button class="fb" title="fixed, or follow the beat or the sound">${followText(e.anims?.[p.name])}</button>`;
  button.onclick = () => {
    // (the strip is built again with each choice: the flyout stays where its button was)
    if (openFlyout(byId("flyfollow"), button)) followEditor(e.id, p, button.getBoundingClientRect());
  };
  return button;
}

/** The ends a new follow starts with: from where the value stands to the farther end; for a colour to its opposite. */
function startingEnds(id: string, p: Param): { from: FollowEnd; to: FollowEnd } {
  const scene = currentState().entries.find((x) => x.id === id);
  const now: ParamValue = scene?.values?.[p.name] ?? p.default;
  if (p.kind === "color") {
    const color = Array.isArray(now) ? now : [];
    const rgb = [0, 1, 2].map((k) => Number(color[k] ?? 0));
    const alpha = color[3] ?? 1;
    return { from: [rgb[0], rgb[1], rgb[2], alpha], to: [1 - rgb[0], 1 - rgb[1], 1 - rgb[2], alpha] };
  }
  const value = Number(now) || 0;
  const ranged = p.kind === "float" ? p : { min: null, max: null };
  const min = ranged.min ?? Math.min(0, value);
  const max = ranged.max ?? (Math.max(value * 2, 0) || 1);
  return { from: value, to: max - value >= value - min ? max : min };
}

/** The flyout: fixed / beat / audio; curve and beats, or band and what a hit does; hard or soft; the two ends. */
function followEditor(id: string, p: Param, at: DOMRect): void {
  const panel = byId("flyfollow");
  const isColor = p.kind === "color";
  const before = currentState().entries.find((x) => x.id === id)?.anims?.[p.name];
  let follow: Follow | null = before ? { ...before } : null;
  const save = () => sendFollow(id, p.name, follow ? { ...follow } : null);

  /** a row of buttons, one of them on; a tap picks, sends and draws again */
  const segment = <T,>(choices: Choices<T>, value: T, pick: (v: T) => void) =>
    html`<div class="mseg">${choices.map(([v, text]) => {
      const choose = () => {
        pick(v);
        save();
        draw();
      };
      return html`<button class=${v === value ? "on" : null} onclick=${choose}>${text}</button>`;
    })}</div>`;
  const title = (text: string) => html`<h4>${text}</h4>`;

  const setMode = (mode: Follow["mode"] | "fixed") => {
    const kept = follow ? { from: follow.from, to: follow.to, soft: !!follow.soft } : { ...startingEnds(id, p), soft: false };
    if (mode === "fixed") follow = null;
    else if (mode === "beat") follow = { mode, curve: isColor ? "randomColor" : "sine", beats: isColor ? 1 : 4, ...kept };
    else follow = { mode: "audio", band: "bass", each: isColor ? "randomColor" : "level", ...kept };
  };

  /** the two ends: colour fields, or sliders with their values */
  const ends = (f: Follow) => {
    const fields = (["from", "to"] as const).flatMap((end) => {
      if (isColor) {
        const color = f[end] as number[];
        const setColor = (ev: Event) => {
          f[end] = fromHex((ev.target as HTMLInputElement).value, color[3]);
          save();
        };
        return [html`<span>${end}</span>`, html`<input type="color" value=${toHex(color)} oninput=${setColor}>`];
      }
      const label = html`<span>${end} ${formatValue(f[end] as number)}</span>`;
      const range = p.kind === "float" ? p : { min: null, max: null };
      const slider = numberInput(range.min, range.max, f[end] as number, (v) => {
        label.textContent = `${end} ${formatValue(v)}`;
        f[end] = v;
        save();
      });
      return [label, slider];
    });
    return html`<div class="ends">${fields}</div>`;
  };

  const draw = () => {
    const parts: HTMLElement[] = [
      title(p.label),
      segment([["fixed", "fixed"], ["beat", "♩ beat"], ["audio", "≋ audio"]], follow?.mode ?? "fixed", setMode),
    ];
    if (follow) {
      const f = follow;
      const anyColour: Choices<Curve> = isColor ? [["randomColor", "any colour"]] : [];
      let steps: boolean;
      if (f.mode === "beat") {
        steps = f.curve === "random" || f.curve === "randomColor";
        const curves: Choices<Curve> = CURVES.map(([v, t]) => [v, v === "random" && isColor ? "random between" : t]);
        parts.push(title("curve"), segment([...curves, ...anyColour], f.curve, (v) => (f.curve = v)), title("beats"), segment(BEATS, f.beats, (v) => (f.beats = v)));
      } else {
        steps = !!f.each && f.each !== "level";
        const hits: Choices<Each> = [
          ["level", "with the level"],
          ["switch", "hit: switch"],
          ["random", isColor ? "hit: random between" : "hit: random"],
          ...(isColor ? ([["randomColor", "hit: any colour"]] as Choices<Each>) : []),
        ];
        parts.push(title("sound"), segment(BANDS, f.band, (v) => (f.band = v)), title("it moves"), segment(hits, f.each ?? "level", (v) => (f.each = v)));
      }
      if (steps) parts.push(title("change"), segment([[false, "hard"], [true, "soft"]], !!f.soft, (v) => (f.soft = v)));
      const anyColourChosen = (f.mode === "beat" ? f.curve : f.each) === "randomColor";
      if (!anyColourChosen || !steps) parts.push(title("between"), ends(f));
    }
    panel.replaceChildren(...parts);
    placeFlyout(panel, at);
  };
  draw();
}
