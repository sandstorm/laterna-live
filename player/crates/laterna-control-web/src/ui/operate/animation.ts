// What moves a value (its animation): fixed, the beat (a curve over some beats) or the sound (a band's level or its hits); chosen in a flyout.
import { byId, classes, fragment, html } from "../common.ts";
import type { Band, Curve, Each, Animation, AnimationEnd, Param, ParamValue, Scene } from "../generated/index.ts";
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
const pendingAnimations = new Map<string, { id: string; name: string; animation: Animation | null }>();
let sendFrame = 0;
function sendAnimation(id: string, name: string, animation: Animation | null): void {
  pendingAnimations.set(id + "\n" + name, { id, name, animation });
  if (sendFrame) return;
  sendFrame = requestAnimationFrame(() => {
    sendFrame = 0;
    for (const set of pendingAnimations.values()) message({ setAnimation: set });
    pendingAnimations.clear();
  });
}

function labelOf<T>(choices: Choices<T>, value: T): string {
  return choices.find(([v]) => v === value)?.[1] ?? String(value);
}

/** What a value follows, short, for its button. */
export function animationText(animation: Animation | undefined): string {
  if (!animation) return "♩";
  if (animation.mode === "beat") {
    const curve = animation.curve === "randomColor" ? "any colour" : labelOf(CURVES, animation.curve);
    return `♩ ${curve} · ${labelOf(BEATS, animation.beats)}`;
  }
  const hits = animation.each === "level" ? "" : animation.each === "switch" ? " · switch" : " · random";
  return `≋ ${animation.band}${hits}`;
}

const ANIMATION_TITLE = "fixed, or follow the beat or the sound";

/** Opens the choice of what the value follows under `button` (the strip is built again with each choice: the flyout
 *  stays where its button was). */
function openAnimation(scene: Scene, param: Param, button: HTMLElement): void {
  if (openFlyout(byId("flyanimation"), button)) animationEditor(scene.id, param, button.getBoundingClientRect());
}

/** The button that opens the choice of what the value follows. */
export function animationButton(scene: Scene, param: Param): HTMLButtonElement {
  /** opens the choice */
  const open = (ev: Event) => openAnimation(scene, param, ev.currentTarget as HTMLElement);
  return html`<button class="fb" title=${ANIMATION_TITLE} onclick=${open}>${animationText(scene.controls.animations?.[param.name])}</button>`;
}

/** The "♩ beat" button over a fader, red while the value follows something: what and how in the flyout. */
export function beatButton(scene: Scene, param: Param): HTMLButtonElement {
  const animation = scene.controls.animations?.[param.name];
  /** opens the choice */
  const open = (ev: Event) => openAnimation(scene, param, ev.currentTarget as HTMLElement);
  return html`<button class=${classes("fb beatb", animation && "on")} title=${ANIMATION_TITLE} onclick=${open}>${animation ? animationText(animation) : "♩ beat"}</button>`;
}

/** The ends a new animation starts with: from where the value stands to the farther end; for a colour to its opposite. */
function startingEnds(id: string, param: Param): { from: AnimationEnd; to: AnimationEnd } {
  const scene = currentState().scenes.find((x) => x.id === id);
  const now: ParamValue = scene?.controls.values?.[param.name] ?? param.default;
  if (param.kind === "color") {
    const color = Array.isArray(now) ? now : [];
    const rgb = [0, 1, 2].map((k) => Number(color[k] ?? 0));
    const alpha = color[3] ?? 1;
    return { from: [rgb[0], rgb[1], rgb[2], alpha], to: [1 - rgb[0], 1 - rgb[1], 1 - rgb[2], alpha] };
  }
  const value = Number(now) || 0;
  const range = param.kind === "float" ? param : { min: null, max: null };
  const min = range.min ?? Math.min(0, value);
  const max = range.max ?? (Math.max(value * 2, 0) || 1);
  return { from: value, to: max - value >= value - min ? max : min };
}

type BeatAnimation = Extract<Animation, { mode: "beat" }>;
type SoundAnimation = Extract<Animation, { mode: "audio" }>;

/** The flyout: fixed / beat / audio; curve and beats, or band and what a hit does; hard or soft; the two ends. */
function animationEditor(id: string, param: Param, at: DOMRect): void {
  const panel = byId("flyanimation");
  const isColor = param.kind === "color";
  const range = param.kind === "float" ? param : { min: null, max: null };
  const before = currentState().scenes.find((x) => x.id === id)?.controls.animations?.[param.name];
  let animation: Animation | null = before ? { ...before } : null;
  /** sends what the value follows now */
  const save = () => sendAnimation(id, param.name, animation ? { ...animation } : null);

  /** a row of buttons, one of them on; a tap picks, sends and draws again */
  const segment = <T,>(choices: Choices<T>, value: T, pick: (v: T) => void) =>
    html`<div class="mseg">${choices.map(([v, text]) => {
      /** this one picked */
      const choose = () => {
        pick(v);
        save();
        draw();
      };
      return html`<button class=${v === value ? "on" : null} onclick=${choose}>${text}</button>`;
    })}</div>`;

  /** fixed, or a new animation of the beat or the sound that keeps the ends it had */
  const setMode = (mode: Animation["mode"] | "fixed") => {
    const kept = animation ? { from: animation.from, to: animation.to, soft: !!animation.soft } : { ...startingEnds(id, param), soft: false };
    if (mode === "fixed") animation = null;
    else if (mode === "beat") animation = { mode, curve: isColor ? "randomColor" : "sine", beats: isColor ? 1 : 4, ...kept };
    else animation = { mode: "audio", band: "bass", each: isColor ? "randomColor" : "level", ...kept };
  };

  /** the beat: which curve, over how many beats */
  const beatChoices = (f: BeatAnimation) => {
    const curves: Choices<Curve> = CURVES.map(([v, t]) => [v, v === "random" && isColor ? "random between" : t]);
    const anyColour: Choices<Curve> = isColor ? [["randomColor", "any colour"]] : [];
    return fragment`<h4>curve</h4>${segment([...curves, ...anyColour], f.curve, (v) => (f.curve = v))}
      <h4>beats</h4>${segment(BEATS, f.beats, (v) => (f.beats = v))}`;
  };

  /** the sound: which band, and whether its level or its hits move the value */
  const soundChoices = (f: SoundAnimation) => {
    const hits: Choices<Each> = [
      ["level", "with the level"],
      ["switch", "hit: switch"],
      ["random", isColor ? "hit: random between" : "hit: random"],
      ...(isColor ? ([["randomColor", "hit: any colour"]] as Choices<Each>) : []),
    ];
    return fragment`<h4>sound</h4>${segment(BANDS, f.band, (v) => (f.band = v))}
      <h4>it moves</h4>${segment(hits, f.each, (v) => (f.each = v))}`;
  };

  /** one end of a colour: a colour field */
  const colourEnd = (f: Animation, end: "from" | "to") => {
    const color = f[end] as number[];
    /** a colour picked for this end */
    const pick = (ev: Event) => {
      f[end] = fromHex((ev.target as HTMLInputElement).value, color[3]);
      save();
    };
    return fragment`<span>${end}</span><input type="color" value=${toHex(color)} oninput=${pick}>`;
  };

  /** one end of a number: a slider (or a number field) with its value */
  const numberEnd = (f: Animation, end: "from" | "to") => {
    const label = html`<span>${end} ${formatValue(f[end] as number)}</span>`;
    /** this end moved */
    const slid = (v: number) => {
      label.textContent = `${end} ${formatValue(v)}`;
      f[end] = v;
      save();
    };
    return fragment`${label}${numberInput(range.min, range.max, f[end] as number, slid)}`;
  };

  /** what the animation is made of: the beat's or the sound's choices; hard or soft; the two ends */
  const animationChoices = (f: Animation) => {
    const steps = f.mode === "beat" ? f.curve === "random" || f.curve === "randomColor" : f.each !== "level";
    const anyColourChosen = (f.mode === "beat" ? f.curve : f.each) === "randomColor";
    const ends = (["from", "to"] as const).map((end) => (isColor ? colourEnd(f, end) : numberEnd(f, end)));
    return fragment`${f.mode === "beat" ? beatChoices(f) : soundChoices(f)}
      ${steps ? fragment`<h4>change</h4>${segment([[false, "hard"], [true, "soft"]], !!f.soft, (v) => (f.soft = v))}` : null}
      ${!anyColourChosen || !steps ? fragment`<h4>between</h4><div class="ends">${ends}</div>` : null}`;
  };

  const MODES: Choices<Animation["mode"] | "fixed"> = [["fixed", "fixed"], ["beat", "♩ beat"], ["audio", "≋ audio"]];
  const draw = () => {
    panel.replaceChildren(fragment`<h4>${param.label}</h4>${segment(MODES, animation?.mode ?? "fixed", setMode)}${animation ? animationChoices(animation) : null}`);
    placeFlyout(panel, at);
  };
  draw();
}
