import type { Group, Scene, SceneLook } from "../../../generated/index.ts";
import { restartOf } from "../../../core/scenes/scenes.ts";

/** One setting of a scene, with what can be chosen. */
export interface Setting {
  readonly title: string;
  readonly hint?: string;
  readonly choices: readonly SettingChoice[];
  /** The index of the one chosen. */
  readonly chosen: number;
  /** The index of the one a scene has when nobody set it. */
  readonly usual: number;
}

export interface SettingChoice {
  readonly label: string;
  /** The scene's look with it. */
  readonly look: SceneLook;
}

/** The frame rates a scene can be capped to (0: every frame). */
const CAPS = [0, 30, 15, 10, 5, 2, 1];
const RESOLUTIONS = [[1, "full"], [2, "half"], [4, "quarter"]] as const;

/** Restart on take, automix, frame rate, resolution, and what goes with a cap and a smaller picture. */
export function settingsOf(scene: Scene, group?: Group): Setting[] {
  const { look } = scene;
  return [restart(scene, group), ...(look.role === "key" ? [] : [automix(look)]), ...frameRate(look), ...resolution(look)];
}

/** The settings somebody changed. */
export function changedSettings(scene: Scene, group?: Group): Setting[] {
  return settingsOf(scene, group).filter(({ chosen, usual }) => chosen !== usual);
}

/** The scene's look with its own name; empty, or the catalog's: without one. */
export function lookNamed(scene: Scene, name: string): SceneLook {
  return withField(scene.look, "name", name && name !== scene.name ? name : undefined);
}

function restart(scene: Scene, group?: Group): Setting {
  const restarts = restartOf(scene);
  // (as laterna-core's PerFrame::auto_restart: the group's, else keys restart)
  const usually = scene.look.autoRestart === undefined ? restarts : (group?.autoRestart ?? scene.look.role === "key");
  const chosen = (value: boolean) => withField(scene.look, "autoRestart", value === usually ? undefined : value);
  return {
    title: "on take",
    hint: restarts ? "runs on preview; at the take a fresh copy starts from its first frame" : "goes on air as it runs on preview",
    choices: [
      { label: "restart", look: chosen(true) },
      { label: "keep running", look: chosen(false) },
    ],
    chosen: restarts ? 0 : 1,
    usual: usually ? 0 : 1,
  };
}

function automix(look: SceneLook): Setting {
  return {
    title: "automix",
    hint: "whether automix may put it on air by itself",
    choices: [
      { label: "may pick it", look: withField(look, "automix", undefined) },
      { label: "leaves it out", look: withField(look, "automix", false) },
    ],
    chosen: (look.automix ?? true) ? 0 : 1,
    usual: 0,
  };
}

function frameRate(look: SceneLook): Setting[] {
  const cap = look.frameRateCap;
  const now = cap?.fps ?? 0;
  const rates = CAPS.includes(now) ? CAPS : [...CAPS, now];
  const capped = (fps: number, blend: boolean) => withField(look, "frameRateCap", fps ? { fps, blend } : undefined);
  const rate: Setting = {
    title: "frame rate",
    choices: rates.map((fps) => ({ label: fps ? `${fps}/s` : "every frame", look: capped(fps, cap?.blend ?? true) })),
    chosen: rates.indexOf(now),
    usual: 0,
  };
  if (!cap) return [rate];
  const between: Setting = {
    title: "between renders",
    choices: [
      { label: "crossfade", look: capped(cap.fps, true) },
      { label: "hold", look: capped(cap.fps, false) },
    ],
    chosen: cap.blend ? 0 : 1,
    usual: 0,
  };
  return [rate, between];
}

function resolution(look: SceneLook): Setting[] {
  const scale = look.renderScale;
  const scaled = (div: number, dither: boolean) => withField(look, "renderScale", div > 1 ? { div, dither } : undefined);
  const size: Setting = {
    title: "resolution",
    hint: "a change reloads the patch",
    choices: RESOLUTIONS.map(([div, label]) => ({ label, look: scaled(div, scale?.dither ?? false) })),
    chosen: RESOLUTIONS.findIndex(([div]) => div === (scale?.div ?? 1)),
    usual: 0,
  };
  if (!scale) return [size];
  const dither: Setting = {
    title: "dither",
    hint: "a fine noise, so soft gradients show no steps",
    choices: [
      { label: "off", look: scaled(scale.div, false) },
      { label: "noise", look: scaled(scale.div, true) },
    ],
    chosen: scale.dither ? 1 : 0,
    usual: 0,
  };
  return [size, dither];
}

/** `look` with the field set, or without it (undefined: back to the default). */
function withField<K extends keyof SceneLook>(look: SceneLook, field: K, value: SceneLook[K] | undefined): SceneLook {
  const next = { ...look };
  if (value === undefined) delete next[field];
  else next[field] = value;
  return next;
}
