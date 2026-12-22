import type { Song } from "../../../generated/index.ts";
import { beatsAround, stepThrough, stopOnTheWay } from "../model/navigation/marks.ts";
import { songAt } from "../model/songs/songs.ts";
import { editsOf } from "../model/tracks/smart-edit.ts";
import type { Editor } from "./editor.ts";

/** A coarse step (SCRL) without a song: seconds. */
export const COARSE_SECONDS = 0.5;
/** A slow turn with SNAP holds at an edit for this many steps of the wheel. */
export const PAUSE_STEPS = 4;
/** A move asked for this recently (ms) goes on from where it went, not from the playhead the show said last. */
const AIMED_MS = 500;
/** Beats in a bar (SCRL with SNAP). */
const BAR = 4;

/** What the wheel goes through: the playhead's moment, the edits, the song there (with SNAP). */
interface Ground {
  readonly time: number;
  readonly stops: number[];
  readonly song: Song | null;
}

/**
 * The playhead moved by the Speed Editor's wheel (JOG and SCRL), in the timeline or on the source tape. A step is a frame (JOG) or
 * `COARSE_SECONDS` (SCRL); with SNAP and a song under the playhead a beat or a bar, and the edits count as beats; with SNAP
 * without a song a slow turn holds at each edit for a moment (`PAUSE_STEPS`), as in Resolve.
 */
export class Navigation {
  readonly #editor: Editor;
  /** steps that did not make a whole beat yet */
  #carry = 0;
  /** steps the playhead still holds at an edit */
  #pause = 0;
  #aimed: { at: number; when: number } | null = null;

  constructor(editor: Editor) {
    this.#editor = editor;
  }

  /** The wheel turned `steps` (geared): `coarse` SCRL, else JOG; `slow`: turned slowly. */
  nudge(steps: number, coarse: boolean, slow: boolean): void {
    const left = this.#afterPause(steps);
    if (!left) return;
    const ground = this.#ground();
    if (ground.song) return this.#throughBeats(ground, left, coarse ? BAR : 1);
    this.#carry = 0;
    const seconds = left * (coarse ? COARSE_SECONDS : 1 / this.#editor.frameRate);
    const stop = this.#editor.view.now.snaps && slow ? stopOnTheWay(ground.stops, ground.time, seconds) : null;
    if (stop !== null) this.#pause = PAUSE_STEPS;
    this.#go(stop ?? ground.time + seconds);
  }

  /** The playhead `seconds` on (back: negative), from where the last move went: SHTL. */
  seekBy(seconds: number): void {
    this.#go(this.#ground().time + seconds);
  }

  /** The steps left after the playhead held at an edit. */
  #afterPause(steps: number): number {
    const held = Math.min(this.#pause, Math.abs(steps));
    this.#pause -= held;
    return Math.sign(steps) * (Math.abs(steps) - held);
  }

  #throughBeats({ time, stops, song }: Ground, steps: number, every: number): void {
    const count = this.#carry + steps;
    const whole = Math.trunc(count);
    this.#carry = count - whole;
    if (!whole || !song) return;
    const beats = beatsAround(song, time, every, Math.abs(whole));
    this.#go(stepThrough([...beats, ...stops], time, whole));
  }

  #ground(): Ground {
    const editor = this.#editor;
    const { source, snaps } = editor.view.now;
    const said = source ? source.at : editor.playhead;
    const time = this.#aimed && performance.now() - this.#aimed.when < AIMED_MS ? this.#aimed.at : said;
    if (source) return { time, stops: editor.deck.tape.starts, song: null };
    const timeline = editor.session.timeline;
    const stops = timeline ? editor.targets.flatMap((target) => editsOf(timeline, target).map(({ at }) => at)) : [];
    const song = (snaps && timeline && songAt(timeline, time)) || null;
    return { time, stops, song };
  }

  #go(at: number): void {
    const editor = this.#editor;
    this.#aimed = { at: Math.max(0, at), when: performance.now() };
    if (editor.view.now.source) editor.deck.moveTo(at);
    else editor.seek(at);
  }
}
