import type { TrackTarget } from "../../../generated/index.ts";
import { classes, html } from "../../../hosts/dom/dom.ts";
import type { Editor } from "../editor/editor.ts";
import { sameTarget } from "../model/tracks/tracks.ts";
import type { WheelEdit } from "../editor/wheel-edits.ts";
import "./smart-edit.css";

/** Edits that move a clip's contents or place, not an edge: that clip is shown, not the edge. */
const MOVES_CLIP: readonly WheelEdit[] = ["slipSource", "slipDestination", "slide", "move"];

/** An edge is trimmed or rolled (or a dissolve made longer): the indicator is green. */
function isTrimming(edit: WheelEdit | undefined): boolean {
  return !!edit && !MOVES_CLIP.includes(edit);
}

/**
 * The Smart Indicator, as in Resolve's cut page: an arrow in the ruler and a handle on the track at the edit CUT, DIS, the trims,
 * ROLL and TRANS DUR act on (`Editor.smartEdit`). Orange while In is set (an edit from the source goes there), green while an edge
 * is trimmed; a clip that slips, slides or moves is outlined orange instead.
 */
export class SmartEditMarker {
  readonly #editor: Editor;
  readonly #arrow = html`<div class="smart-edit smart-edit--arrow" title="Edit" hidden></div>`;
  readonly #handle = html`<div class="smart-edit smart-edit--handle" hidden></div>`;

  constructor(editor: Editor) {
    this.#editor = editor;
  }

  /** What lies over the rows. */
  get elements(): HTMLElement[] {
    return [this.#arrow, this.#handle];
  }

  /** Where the indicator is now, over the lanes in `content` (`data-lane` k: the k-th of the editor's targets). */
  place(content: HTMLElement, px: (seconds: number) => string): void {
    const editor = this.#editor;
    const smart = editor.smartEdit;
    const editing = editor.wheel.now;
    this.#outline(content, editing && !isTrimming(editing.edit) ? editing.clip : null);
    const lane = smart && this.#laneOf(content, smart.target);
    for (const part of this.elements) part.hidden = !lane;
    if (!smart || !lane) return;
    this.#look(px(smart.at), editor.view.now.marks.in !== null, isTrimming(editing?.edit));
    this.#handle.style.top = `${lane.offsetTop}px`;
    this.#handle.style.height = `${lane.offsetHeight}px`;
  }

  #look(x: string, isMarked: boolean, isTrimmed: boolean): void {
    const look = classes("smart-edit", isMarked && "smart-edit--marked", isTrimmed && "smart-edit--trimming");
    for (const part of this.elements) {
      part.className = `${look} ${part === this.#arrow ? "smart-edit--arrow" : "smart-edit--handle"}`;
      part.style.transform = `translateX(${x})`;
    }
  }

  #laneOf(content: HTMLElement, target: TrackTarget): HTMLElement | null {
    const k = this.#editor.targets.findIndex((each) => sameTarget(each, target));
    return content.querySelector<HTMLElement>(`[data-lane="${k}"]`);
  }

  #outline(content: HTMLElement, clip: number | null): void {
    for (const each of content.querySelectorAll(".clip--moving")) if (Number((each as HTMLElement).dataset.clip) !== clip) each.classList.remove("clip--moving");
    if (clip !== null) content.querySelector(`[data-clip="${clip}"]`)?.classList.add("clip--moving");
  }
}
