import type { Scene } from "../../../generated/index.ts";
import type { Editor } from "../editor/editor.ts";
import { transport } from "./transport.ts";

/** The transport in the live strip, while the selected scene is a timeline. */
export class StripTransport {
  readonly #editor: Editor;
  #shown: { scene: string; sync(): void } | null = null;

  constructor(editor: Editor) {
    this.#editor = editor;
  }

  /** What the strip shows of `scene`; null: it is no timeline. */
  of({ id, kind }: Scene): ReturnType<typeof transport> | null {
    if (kind !== "timeline") return null;
    const made = transport(this.#editor.player, id);
    this.#shown = { scene: id, sync: made.sync };
    return made;
  }

  /** The time goes on between two states. */
  tick(): void {
    const { show, player } = this.#editor;
    const shown = this.#shown;
    if (shown && show.state.show.selected === shown.scene && player.stateOf(shown.scene)?.playing) shown.sync();
  }
}
