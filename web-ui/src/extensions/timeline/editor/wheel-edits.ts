import type { Timeline } from "../../../generated/index.ts";
import { withFittingDissolves } from "../model/tracks/dissolves.ts";
import { roll, slide, slip, trimEnd, trimStart, type Trim } from "../model/tracks/trims.ts";
import type { Gesture } from "./editing-session.ts";
import type { Editor } from "./editor.ts";

/** What turning the Speed Editor's wheel does to a clip, as its keys name it; `transitionDuration`: to the dissolve that TRANS DUR
 *  changes (`Transitions.lengthened`). */
export type WheelEdit = ClipEdit | "transitionDuration";

type ClipEdit = "trimIn" | "trimOut" | "roll" | "slipSource" | "slipDestination";

const TRIMS: Record<ClipEdit, Trim> = { trimIn: trimStart, trimOut: trimEnd, roll, slipSource: slip, slipDestination: slide };

/** Without a turn for this long (ms) the edit is one step to undo. */
const PAUSE_MS = 800;

/** An edit under way: of which clip, and by how much in all so far. */
interface Turning {
  readonly edit: WheelEdit;
  readonly clip: number;
  readonly gesture: Gesture;
  by: number;
  pause: ReturnType<typeof setTimeout> | undefined;
}

/** Edits made by turning a wheel: each turn adds to the one before, and a pause ends it, as one step to undo. */
export class WheelEdits {
  readonly #editor: Editor;
  #turning: Turning | null = null;

  constructor(editor: Editor) {
    this.#editor = editor;
  }

  /** The clip `edit` is made to (`Editor.clipToEdit`) changes by `by` seconds more; a dissolve by `by` steps (frames, or quarter
   *  beats when snapping). The dissolves that do not fit any more are shortened. */
  turn(edit: WheelEdit, by: number): void {
    const turning = this.#follow(edit);
    if (!turning) return;
    turning.by += by;
    const total = turning.by;
    turning.gesture.update((before) => withFittingDissolves(this.#changed(before, edit, turning.clip, total)));
    clearTimeout(turning.pause);
    turning.pause = setTimeout(() => this.end(), PAUSE_MS);
  }

  /** The edit under way is over. */
  end(): void {
    const turning = this.#turning;
    this.#turning = null;
    clearTimeout(turning?.pause);
    turning?.gesture.end();
  }

  #changed(before: Timeline, edit: WheelEdit, clip: number, by: number): Timeline {
    if (edit !== "transitionDuration") return TRIMS[edit](before, clip, by);
    const { transitions } = this.#editor;
    const dissolve = transitions.lengthened;
    return dissolve && dissolve.clip.id === clip ? transitions.longer(before, dissolve, by) : before;
  }

  /** The edit under way, or a new one when it was another edit or clip. */
  #follow(edit: WheelEdit): Turning | null {
    const clip = this.#clipOf(edit);
    const turning = this.#turning;
    if (turning && turning.edit === edit && turning.clip === clip) return turning;
    this.end();
    if (clip === null) {
      this.#editor.say(edit === "transitionDuration" ? "no dissolve there" : "no clip there");
      return null;
    }
    const gesture = this.#editor.session.begin();
    this.#turning = gesture && { edit, clip, gesture, by: 0, pause: undefined };
    return this.#turning;
  }

  /** The clip the edit changes: for a dissolve the clip after its edit. */
  #clipOf(edit: WheelEdit): number | null {
    if (edit === "transitionDuration") return this.#editor.transitions.lengthened?.clip.id ?? null;
    return this.#editor.clipToEdit(edit === "roll" ? "cut" : "clip");
  }
}
