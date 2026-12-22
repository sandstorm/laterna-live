import type { EditedView } from "../../../generated/index.ts";
import type { Editor } from "../editor/editor.ts";

/** The show forgets it after three seconds (laterna-core's EDITED_FOR), so a page that is gone keeps nothing. */
const SAY_AGAIN_MS = 1000;

/**
 * Tells the show which timeline is open on this screen and what the multiview shows for it (`EditedView`: its previews whole, in
 * Source mode the source's, or with FULL VIEW off the tiles; while another device's holds, it waits). When it is opened it goes to
 * the preview of its MEs, once, unless it is on air.
 */
export class EditedTimeline {
  readonly #editor: Editor;
  #said: string | null = null;
  #saidView: EditedView | null = null;
  #cued: string | null = null;
  #sayAgain: ReturnType<typeof setInterval> | undefined;

  constructor(editor: Editor) {
    this.#editor = editor;
  }

  /** `scene`: the one open on this screen now; null: another screen is shown, or none is open. */
  follow(scene: string | null): void {
    if (scene !== this.#said || (scene !== null && this.#view !== this.#saidView)) this.#say(scene);
    if (scene !== null) this.#cueOnce(scene);
  }

  dispose(): void {
    this.follow(null);
  }

  #say(scene: string | null): void {
    const { show } = this.#editor;
    // (only its own: another device may have one open)
    if (this.#said !== null && this.#said !== scene) show.send({ do: "closeTimeline", scene: this.#said });
    if (scene !== this.#said) this.#cued = null;
    this.#said = scene;
    this.#saidView = this.#view;
    clearInterval(this.#sayAgain);
    if (scene === null) return;
    const say = () => show.send({ do: "editTimeline", scene, view: this.#view });
    say();
    this.#sayAgain = setInterval(say, SAY_AGAIN_MS);
  }

  get #view(): EditedView {
    const { fullView, source } = this.#editor.view.now;
    return !fullView ? "tiles" : source ? "preview" : "timeline";
  }

  /** (Its MEs are known once its tracks are here.) */
  #cueOnce(scene: string): void {
    const { session, show } = this.#editor;
    if (this.#cued === scene || !session.timeline || !session.state) return;
    this.#cued = scene;
    const isCued = show.state.live.mes.some(({ preview }) => preview?.scene === scene);
    if (!isCued && !session.state.onAir) this.#editor.cue();
  }
}
