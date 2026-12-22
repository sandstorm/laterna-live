import type { Editor } from "./editor.ts";

/** Seconds played before and after the edit (Resolve's pre-roll and post-roll). */
export const ROLL_SECONDS = 2;
/** The show starts to play a little later than it is asked to (ms). */
const START_MS = 300;

/** What was there before the review, to go back to. */
interface Running {
  readonly back: number;
  readonly fullView: boolean;
  readonly timer: ReturnType<typeof setTimeout>;
}

/**
 * RVW (the Speed Editor's FULL VIEW pressed twice): the last edit played on PVW from `ROLL_SECONDS` before it to `ROLL_SECONDS`
 * after it, the multiview showing the preview whole; then the playhead and the view go back to where they were.
 */
export class Review {
  readonly #editor: Editor;
  #running: Running | null = null;

  constructor(editor: Editor) {
    this.#editor = editor;
  }

  get isRunning(): boolean {
    return this.#running !== null;
  }

  start(): void {
    const editor = this.#editor;
    const { scene, fullView } = editor.view.now;
    if (!scene || editor.view.now.source) return;
    this.stop();
    const at = editor.lastEdit ?? editor.smartEdit?.at ?? editor.playhead;
    const from = Math.max(0, at - ROLL_SECONDS);
    const back = editor.playhead;
    editor.view.change({ fullView: true });
    editor.seek(from);
    if (!editor.session.state?.playing) editor.player.playOrStop(scene);
    const timer = setTimeout(() => this.stop(), (at + ROLL_SECONDS - from) * 1000 + START_MS);
    this.#running = { back, fullView, timer };
  }

  /** It ends (early: STOP/PLAY): the timeline stands where it stood, the view as it was. */
  stop(): void {
    const running = this.#running;
    if (!running) return;
    this.#running = null;
    clearTimeout(running.timer);
    const editor = this.#editor;
    const { scene } = editor.view.now;
    if (scene && editor.session.state?.playing) editor.player.playOrStop(scene);
    editor.seek(running.back);
    editor.view.change({ fullView: running.fullView });
  }
}
