import type { Clip, Timeline } from "../../../generated/index.ts";
import { EventEmitter } from "../../../core/event-emitter/event-emitter.ts";
import { beatsAround, stepThrough } from "../model/navigation/marks.ts";
import { songAt } from "../model/songs/songs.ts";
import { withFittingDissolves } from "../model/tracks/dissolves.ts";
import { moved } from "../model/tracks/moves.ts";
import { endOf } from "../model/tracks/room.ts";
import { findClip } from "../model/tracks/tracks.ts";
import { roll, slide, slip, trimEnd, trimStart, type Trim } from "../model/tracks/trims.ts";
import type { Gesture } from "./editing-session.ts";
import type { Editor } from "./editor.ts";

/** What turning the Speed Editor's wheel does while its key is held, as its keys name it: a clip's edges, place or contents, the
 *  dissolve at the Smart Indicator (`transitionDuration`), or the selected clip's place among the others (`move`). */
export type WheelEdit = ClipEdit | "transitionDuration";

/** The edits of a clip (`Editor.clipToEdit` says which clip). */
export type ClipEdit = "trimIn" | "trimOut" | "roll" | "slide" | "slipSource" | "slipDestination" | "move";

const TRIMS: Record<Exclude<ClipEdit, "move">, Trim> = { trimIn: trimStart, trimOut: trimEnd, roll, slide, slipSource: slip, slipDestination: slip };

/** Steps of the wheel from one place to the next (MOVE). */
const STEPS_PER_PLACE = 3;

/** The steps turned so far, and what a step is: a frame of `frameRate`, or with `snaps` under a song a beat. */
interface Units {
  readonly snaps: boolean;
  readonly frameRate: number;
  readonly steps: number;
}

/** An edit under way: of which clip, and by how many steps of the wheel in all so far. */
interface Turning {
  readonly edit: WheelEdit;
  readonly clip: number;
  readonly gesture: Gesture;
  steps: number;
}

/**
 * Edits made by turning a wheel while a key is held, as on Resolve's Speed Editor: the key goes down (`hold`), each turn adds to the
 * ones before, the key comes up (`end`) and it is one step to undo. A step of the wheel is a frame; with SNAP and a song there, a
 * beat (an edge that moves goes from beat to beat); a dissolve's step is `Transitions`' (a frame, or a quarter beat).
 */
export class WheelEdits {
  readonly #editor: Editor;
  readonly #changed = new EventEmitter<void>();
  #turning: Turning | null = null;

  constructor(editor: Editor) {
    this.#editor = editor;
  }

  /** After an edit began or ended. */
  readonly onDidChange = this.#changed.event;

  /** The edit under way and its clip (null: none). */
  get now(): { edit: WheelEdit; clip: number } | null {
    return this.#turning && { edit: this.#turning.edit, clip: this.#turning.clip };
  }

  /** Its key went down: the edit begins on the clip there is now (it is selected). */
  hold(edit: WheelEdit): void {
    if (!this.#isOnMarks(edit)) this.#follow(edit);
  }

  /** The wheel turned `steps` while the key of `edit` is held. In Source mode TRIM IN and TRIM OUT move the source's marks. */
  turn(edit: WheelEdit, steps: number): void {
    if (this.#isOnMarks(edit)) return this.#editor.deck.moveMark(edit === "trimIn" ? "in" : "out", steps / this.#editor.frameRate);
    const turning = this.#follow(edit);
    if (!turning) return;
    turning.steps += steps;
    // (the change may be made again later: with the units of now)
    const units: Units = { snaps: this.#editor.view.now.snaps, frameRate: this.#editor.frameRate, steps: turning.steps };
    turning.gesture.update((before) => withFittingDissolves(this.#edited(before, edit, turning.clip, units)));
  }

  /** The key came up: the edit is one step to undo. */
  end(): void {
    const turning = this.#turning;
    if (!turning) return;
    this.#turning = null;
    turning.gesture.end();
    const timeline = this.#editor.session.timeline;
    const clip = timeline && findClip(timeline, turning.clip)?.clip;
    if (clip) this.#editor.noteEdit(turning.edit === "trimOut" || turning.edit === "roll" ? endOf(clip) : clip.start);
    this.#changed.fire();
  }

  #isOnMarks(edit: WheelEdit): boolean {
    return !!this.#editor.view.now.source && (edit === "trimIn" || edit === "trimOut");
  }

  #edited(before: Timeline, edit: WheelEdit, clip: number, units: Units): Timeline {
    if (edit === "transitionDuration") return this.#longer(before, clip, units.steps);
    if (edit === "move") return moved(before, clip, Math.trunc(units.steps / STEPS_PER_PLACE));
    const found = findClip(before, clip)?.clip;
    return found ? TRIMS[edit](before, clip, seconds(before, edit, found, units)) : before;
  }

  #longer(before: Timeline, clip: number, steps: number): Timeline {
    const { transitions } = this.#editor;
    const dissolve = transitions.lengthened;
    return dissolve && dissolve.clip.id === clip ? transitions.longer(before, dissolve, steps) : before;
  }


  /** The edit under way, or a new one when it was another edit. */
  #follow(edit: WheelEdit): Turning | null {
    if (this.#turning?.edit === edit) return this.#turning;
    this.end();
    const clip = this.#clipOf(edit);
    if (clip === null) {
      this.#editor.say(edit === "transitionDuration" ? "no dissolve there" : "no clip there");
      return null;
    }
    const gesture = this.#editor.session.begin();
    this.#turning = gesture && { edit, clip, gesture, steps: 0 };
    this.#changed.fire();
    return this.#turning;
  }

  /** The clip the edit changes: for a dissolve the clip after its edit. */
  #clipOf(edit: WheelEdit): number | null {
    if (edit === "transitionDuration") return this.#editor.transitions.lengthened?.clip.id ?? null;
    return this.#editor.clipToEdit(edit);
  }
}

/** How far the steps move the clip's edit: frames; with SNAP under a song whole beats, an edge that moves from beat to beat. */
function seconds(before: Timeline, edit: ClipEdit, clip: Clip, { snaps, frameRate, steps }: Units): number {
  const edge = edit === "trimOut" || edit === "roll" ? endOf(clip) : edit === "slide" ? clip.start : null;
  const song = snaps ? songAt(before, edge ?? clip.start) : undefined;
  if (!song) return steps / frameRate;
  const count = Math.round(steps);
  if (edge === null) return (count * 60) / song.grid.bpm;
  return stepThrough(beatsAround(song, edge, 1, Math.abs(count)), edge, count) - edge;
}
