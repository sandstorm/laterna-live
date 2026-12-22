import type { Timeline } from "../../../generated/index.ts";
import { beatSecondsAt, defaultDissolve, dissolveOf, editOf, measured, smoothCut, stepAt, withDissolve, type Edit, type Measure } from "../model/tracks/dissolves.ts";
import { asEdit } from "../model/tracks/smart-edit.ts";
import type { Editor } from "./editor.ts";

/** Frames per second where the ME of a track is not known. */
const FALLBACK_RATE = 50;

/** A dissolve's usual length as SET made it: in beats where it was set under a song with SNAP, else in seconds. */
interface Usual {
  readonly seconds: number;
  readonly beats: number | null;
}

/**
 * The dissolves on the edits between clips, as a video editor's cut page has them: a key makes a cut a dissolve or a dissolve a
 * cut at the Smart Indicator (`Editor.smartEdit`), another one makes the dissolve longer or shorter. A selected dissolve goes first.
 */
export class Transitions {
  readonly #editor: Editor;
  /** set by TRANS DUR pressed twice (null: a beat when snapping, else a second) */
  #usual: Usual | null = null;

  constructor(editor: Editor) {
    this.#editor = editor;
  }

  /** The selected dissolve's edit (null: none is selected, or it is gone). */
  get selected(): Edit | null {
    const { timeline } = this.#editor.session;
    const edit = timeline && editOf(timeline, this.#editor.view.now.dissolve);
    return edit && dissolveOf(edit.clip) > 0 ? edit : null;
  }

  /** How a dissolve on `edit` is measured: by beats when snapping, else by the frames of its ME. */
  measureOf(edit: Edit): Measure {
    const me = this.#editor.show.state.live.mes.find(({ name }) => name === edit.target.me);
    return { snaps: this.#editor.view.now.snaps, frameRate: me?.frameRate || FALLBACK_RATE };
  }

  /** A dissolve of the usual length on the edit (a beat when snapping, else a second, or as SET made it); one that is there stays. */
  dissolve(): void {
    this.#set((timeline, edit) => (dissolveOf(edit.clip) > 0 ? dissolveOf(edit.clip) : this.#usualAt(timeline, edit)));
  }

  /** The dissolve that TRANS DUR changes is the usual length from now on (SET). */
  setUsual(): void {
    const edit = this.lengthened;
    const { timeline } = this.#editor.session;
    if (!edit || !timeline) return this.#editor.say("no dissolve there");
    const seconds = dissolveOf(edit.clip);
    const beat = this.#editor.view.now.snaps ? beatSecondsAt(timeline, edit.clip.start) : null;
    this.#usual = { seconds, beats: beat && seconds / beat };
  }

  #usualAt(timeline: Timeline, edit: Edit): number {
    const measure = this.measureOf(edit);
    const usual = this.#usual;
    if (!usual) return defaultDissolve(timeline, edit, measure);
    const beat = measure.snaps && usual.beats ? beatSecondsAt(timeline, edit.clip.start) : null;
    return measured(timeline, edit, beat && usual.beats ? usual.beats * beat : usual.seconds, measure);
  }

  /** A hard cut instead of the dissolve. */
  cut(): void {
    this.#set(() => 0);
  }

  /** A dissolve of two frames: a cut that does not jump. */
  smoothCut(): void {
    this.#set((_, edit) => smoothCut(this.measureOf(edit)));
  }

  /** The dissolve longer (`by` > 0) or shorter by steps: quarter beats when snapping, else frames. Never shorter than a step. */
  changeLength(by: number): void {
    const edit = this.lengthened;
    if (edit && by) this.#editor.session.change((now) => this.longer(now, edit, by));
  }

  /** The dissolve whose length a key or a wheel changes: the selected one, else the one at the Smart Indicator (null: none). */
  get lengthened(): Edit | null {
    return this.selected ?? this.#near((each) => dissolveOf(each.clip) > 0);
  }

  /** The edit CUT, DIS and SMTH CUT change: the selected dissolve's, else the one at the Smart Indicator (null: none). */
  get changed(): Edit | null {
    return this.selected ?? this.#near(() => true);
  }

  /** `timeline` with the dissolve on `edit` `by` steps longer than it is there (a wheel adds up its turns from where it began). */
  longer(timeline: Timeline, edit: Edit, by: number): Timeline {
    return withEdit(timeline, edit, (fresh) => {
      const measure = this.measureOf(fresh);
      return withDissolve(timeline, fresh, measured(timeline, fresh, dissolveOf(fresh.clip) + by * stepAt(timeline, fresh, measure), measure));
    });
  }

  /** The dissolve on `edit` `length` seconds long (as long as its clips allow), from where it was dragged. */
  dragged(timeline: Timeline, edit: Edit, length: number): Timeline {
    return withEdit(timeline, edit, (fresh) => withDissolve(timeline, fresh, measured(timeline, fresh, length, this.measureOf(fresh))));
  }

  /** The edit gets the dissolve `lengthOf` gives it, and is selected when it has one. */
  #set(lengthOf: (timeline: Timeline, edit: Edit) => number): void {
    const edit = this.changed;
    if (!edit) return this.#editor.say("no edit there");
    this.#editor.session.change((now) => withEdit(now, edit, (fresh) => withDissolve(now, fresh, lengthOf(now, fresh))));
    const isDissolve = dissolveOf(editOf(this.#editor.session.timeline!, edit.clip.id)?.clip ?? edit.clip) > 0;
    this.#editor.view.selectDissolve(isDissolve ? edit.clip.id : null);
    this.#editor.noteEdit(edit.clip.start);
  }

  /** The edit at the Smart Indicator, if it is one between two clips and `fits`. */
  #near(fits: (edit: Edit) => boolean): Edit | null {
    const smart = this.#editor.smartEdit;
    const edit = smart && asEdit(smart);
    return edit && fits(edit) ? edit : null;
  }
}

/** What `change` makes of the timeline with the edit as it is there now (gone: nothing changes). */
function withEdit(timeline: Timeline, edit: Edit, change: (fresh: Edit) => Timeline): Timeline {
  const fresh = editOf(timeline, edit.clip.id);
  return fresh ? change(fresh) : timeline;
}
