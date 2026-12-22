/** How long every scene is on the source tape (seconds). */
export const SCENE_SECONDS = 8;
/** The shortest clip from the tape (seconds). */
const SHORTEST = 0.2;

/** Where the source playhead is and the source's marks, in seconds of the tape (null: not set). */
export interface TapePlace {
  readonly at: number;
  readonly in: number | null;
  readonly out: number | null;
}

/**
 * The Speed Editor's source tape, as Resolve's: the scenes of the ME's banks one after another, each `SCENE_SECONDS` long. The
 * wheel moves a playhead through it; the scene under it is the source; In and Out are set in its time.
 */
export class SourceTape {
  readonly scenes: readonly string[];

  constructor(scenes: readonly string[]) {
    this.scenes = scenes;
  }

  get length(): number {
    return this.scenes.length * SCENE_SECONDS;
  }

  /** `at` on the tape: not before its start, not after the last scene's last moment. */
  clamp(at: number): number {
    return Math.max(0, Math.min(this.length - SHORTEST, at));
  }

  /** The scene at `at` (null: the tape is empty). */
  sceneAt(at: number): string | null {
    return this.scenes[this.#indexAt(at)] ?? null;
  }

  /** Where `scene` begins on the tape (null: not on it). */
  startOf(scene: string): number | null {
    const k = this.scenes.indexOf(scene);
    return k < 0 ? null : k * SCENE_SECONDS;
  }

  /** Where the scenes begin: where a slow turn pauses with SNAP. */
  get starts(): number[] {
    return this.scenes.map((_, k) => k * SCENE_SECONDS);
  }

  /** The clip the source makes: from In (else the start of the scene at Out, else under the playhead) to Out (else the end of
   *  that scene). Its scene is the one at its start. */
  clip({ at, in: from, out }: TapePlace): { scene: string; length: number } | null {
    const start = from ?? this.#index0(out ?? at) * SCENE_SECONDS;
    const scene = this.sceneAt(start);
    if (!scene) return null;
    const end = out !== null && out > start ? out : (this.#indexAt(start) + 1) * SCENE_SECONDS;
    return { scene, length: Math.max(SHORTEST, end - start) };
  }

  #indexAt(at: number): number {
    return Math.max(0, Math.min(this.scenes.length - 1, Math.floor(at / SCENE_SECONDS)));
  }

  /** (An Out at the very end of a scene belongs to it.) */
  #index0(at: number): number {
    return this.#indexAt(at - SHORTEST / 2);
  }
}
