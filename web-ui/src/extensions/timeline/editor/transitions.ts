import type { Timeline } from "../../../generated/index.ts";
import { defaultDissolve, dissolveOf, editNear, editOf, measured, smoothCut, stepAt, withDissolve, type Edit, type Measure } from "../model/tracks/dissolves.ts";
import type { Editor } from "./editor.ts";

/** Frames per second where the ME of a track is not known. */
const FALLBACK_RATE = 50;

/**
 * The dissolves on the edits between clips, as a video editor's cut page has them: a key makes a cut a dissolve or a dissolve a
 * cut at the edit nearest the playhead (on the selected clip's track), another one makes the dissolve longer or shorter. A selected
 * dissolve goes first.
 */
export class Transitions {
  readonly #editor: Editor;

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

  /** A dissolve of the usual length on the edit (a beat when snapping, else a second); one that is there stays. */
  dissolve(): void {
    this.#set((timeline, edit) => (dissolveOf(edit.clip) > 0 ? dissolveOf(edit.clip) : defaultDissolve(timeline, edit, this.measureOf(edit))));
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

  /** The dissolve whose length a key or a wheel changes: the selected one, else the one nearest the playhead (null: none). */
  get lengthened(): Edit | null {
    return this.selected ?? this.#near((each) => dissolveOf(each.clip) > 0);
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
    const edit = this.selected ?? this.#near(() => true);
    if (!edit) return;
    this.#editor.session.change((now) => withEdit(now, edit, (fresh) => withDissolve(now, fresh, lengthOf(now, fresh))));
    const isDissolve = dissolveOf(editOf(this.#editor.session.timeline!, edit.clip.id)?.clip ?? edit.clip) > 0;
    this.#editor.view.selectDissolve(isDissolve ? edit.clip.id : null);
  }

  /** Of those edits that `fits`, the one nearest the playhead: on the selected clip's track, or on any. */
  #near(fits: (edit: Edit) => boolean): Edit | null {
    const { session, selected, targets, playhead } = this.#editor;
    return session.timeline && editNear(session.timeline, selected ? [selected.target] : targets, playhead, fits);
  }
}

/** What `change` makes of the timeline with the edit as it is there now (gone: nothing changes). */
function withEdit(timeline: Timeline, edit: Edit, change: (fresh: Edit) => Timeline): Timeline {
  const fresh = editOf(timeline, edit.clip.id);
  return fresh ? change(fresh) : timeline;
}
