import type { Interruption } from "../../../core/interruption/interruption.ts";
import type { AudioMeasurement, Me, MusicPart, RenderJobKind, RenderJobView, Scene, SceneLook } from "../../../generated/index.ts";

/** Which of the measured values the gains even out: the reaction, or the flicker (unrest). */
export type GainBy = "reaction" | "unrest";

/** Within this of 1 a gain is none (the scene hears the sound as it is). */
const ROUGHLY_ONE = 0.03;

const NAMES: Record<RenderJobKind, string> = { thumbnails: "Thumbnails", audioGains: "Audio gains" };

/** What a render is doing, in one line. */
export function progressLine({ kind, done, of, progress, failed }: RenderJobView): string {
  const name = NAMES[kind];
  const without = failed.length ? `, ${failed.length} without result` : "";
  switch (progress.state) {
    case "running":
      return `${name}: ${done} of ${of}${progress.scene ? ` · ${progress.scene}` : ""}`;
    case "done":
      return `${name}: done${without}`;
    case "stopped":
      return `${name}: stopped at ${done} of ${of}${without}`;
    case "failed":
      return `${name}: ${progress.error}`;
  }
}

export function isRunning(job: RenderJobView | null | undefined): boolean {
  return job?.progress.state === "running";
}

/** The music player's songs that can be heard: read, without an error; each file once. */
export function songChoices({ songs }: MusicPart): { file: string; label: string }[] {
  const files = new Map<string, string>();
  for (const { file, seconds, error } of songs) {
    if (seconds !== null && !error && !files.has(file)) files.set(file, `${file} · ${minutes(seconds)}`);
  }
  return [...files].map(([file, label]) => ({ file, label }));
}

/** m:ss */
export function minutes(seconds: number): string {
  const whole = Math.round(seconds);
  return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, "0")}`;
}

/** Asked before a render starts: it takes the GPU from the live picture. */
export function startInterruption(kind: RenderJobKind, mes: readonly Me[]): Interruption {
  const thumbnails = kind === "thumbnails";
  return {
    question: thumbnails ? "Render new thumbnails?" : "Measure the audio gains?",
    effects: [
      "Every scene renders at full speed, one after the other: the live picture may drop frames until it ends.",
      thumbnails ? "The pictures on the PVW buttons are replaced." : "The gains change only with Apply.",
    ],
    onAir: mes.filter(isSeen).map(({ name }) => name),
    confirm: thumbnails ? "render" : "measure",
  };
}

function isSeen(me: Me): boolean {
  return (me.program !== null || me.dsks.some(({ onAir }) => onAir)) && !me.fadeToBlack?.on;
}

/** A line of the results. */
export interface GainRow {
  readonly scene: string;
  readonly name: string;
  /** % of full scale */
  readonly reaction: number;
  readonly unrest: number;
  /** the gain set now */
  readonly old: number;
  /** the one measured (null: the scene does not react) */
  readonly new: number | null;
}

export function gainRows(audio: AudioMeasurement, scenes: readonly Scene[], by: GainBy): GainRow[] {
  return audio.scenes.map(({ scene: id, reaction, unrest, byReaction, byUnrest }) => {
    const scene = scenes.find((each) => each.id === id);
    const measured = by === "reaction" ? byReaction : byUnrest;
    return { scene: id, name: scene?.look.name || scene?.name || id, reaction, unrest, old: scene?.look.audioGain ?? 1, new: measured === null ? null : asSet(measured) };
  });
}

/** A gain as the look keeps it: near 1 is 1. */
function asSet(gain: number): number {
  return Math.abs(gain - 1) < ROUGHLY_ONE ? 1 : gain;
}

/** The scenes whose gain Apply changes, with their new looks. */
export function changedLooks(rows: readonly GainRow[], scenes: readonly Scene[]): { scene: Scene; look: SceneLook }[] {
  return rows.flatMap(({ scene: id, old, new: gain }) => {
    const scene = scenes.find((each) => each.id === id);
    if (!scene || gain === null || gain === old) return [];
    const { audioGain: _, ...rest } = scene.look;
    return [{ scene, look: gain === 1 ? rest : { ...rest, audioGain: gain } }];
  });
}
