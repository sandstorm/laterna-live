import { nameOf, sceneById } from "../../../core/scenes/scenes.ts";
import { classes, html } from "../../../hosts/dom/dom.ts";
import { BuiltFrom } from "../built-from.ts";
import type { Editor } from "../editor/editor.ts";
import { SCENE_SECONDS } from "../model/navigation/source-tape.ts";
import { timeText } from "../model/transport/time-text.ts";
import "./source-tape.css";

/** The tape's scale (px a second): a scene is 8 s, 320 px. */
const PIXELS_PER_SECOND = 40;

/**
 * Source mode's half of the screen, as Resolve's source tape viewer: the active ME's scenes one after another, 8 s each, the
 * source playhead in the middle, In and Out marked. The scene under it is the source (on PVW).
 */
export class SourceTapeView {
  readonly #editor: Editor;
  readonly #head = html`<div class="source-tape__head"></div>`;
  readonly #strip = html`<div class="source-tape__strip"></div>`;
  readonly #range = html`<div class="source-tape__range" hidden></div>`;
  readonly #marks = { in: mark("in"), out: mark("out") };
  readonly #scenes: HTMLElement[] = [];
  readonly #from = new BuiltFrom();
  readonly element = html`<div class="source-tape" hidden>
    ${this.#head}
    <div class="source-tape__window">${this.#strip}<div class="source-tape__playhead"></div></div>
  </div>`;

  constructor(editor: Editor) {
    this.#editor = editor;
  }

  draw(): void {
    const { view, deck, show } = this.#editor;
    const { source } = view.now;
    this.element.hidden = !source;
    if (!source) return;
    const { tape } = deck;
    const thumbnails = tape.scenes.map((scene) => sceneById(show.state, scene)?.thumbnail ?? "");
    if (this.#from.isOutdated(tape.scenes.join(), thumbnails.join(), JSON.stringify(show.state.show.scenes.map(({ id }) => nameOf(show.state, id))))) this.#build(tape.scenes, thumbnails);
    const window = this.#strip.parentElement!;
    const middle = (window.clientWidth || 1200) / 2;
    this.#strip.style.transform = `translateX(${(middle - source.at * PIXELS_PER_SECOND).toFixed(1)}px)`;
    this.#scenes.forEach((each, k) => each.classList.toggle("source-tape__scene--current", tape.scenes[k] === source.scene));
    this.#showMarks(source.in, source.out);
    const clip = tape.clip(source);
    const preset = source.preset ? ` · preset ${source.preset}` : "";
    const marks = [source.in !== null && `In ${timeText(source.in)}`, source.out !== null && `Out ${timeText(source.out)}`, clip && `${clip.length.toFixed(2)} s`].filter(Boolean).join(" · ");
    this.#head.replaceChildren(html`<b class="source-tape__title">Source</b>`, html`<span class="source-tape__name">${nameOf(show.state, source.scene)}${preset}</span>`, html`<span class="source-tape__marks">${marks}</span>`);
  }

  #build(scenes: readonly string[], thumbnails: readonly string[]): void {
    const { show } = this.#editor;
    this.#scenes.length = 0;
    this.#scenes.push(
      ...scenes.map((scene, k) => {
        const picture = thumbnails[k] ? { backgroundImage: `url("${thumbnails[k]}")` } : {};
        return html`<div class="source-tape__scene" style=${{ left: px(k * SCENE_SECONDS), width: px(SCENE_SECONDS), ...picture }}>
          <span class="source-tape__label">${nameOf(show.state, scene)}</span>
        </div>`;
      }),
    );
    const seconds = Array.from({ length: scenes.length * SCENE_SECONDS }, (_, k) => html`<i class=${classes("source-tape__tick", k % SCENE_SECONDS === 0 && "source-tape__tick--scene")} style=${{ left: px(k) }}></i>`);
    this.#strip.replaceChildren(...this.#scenes, ...seconds, this.#range, this.#marks.in, this.#marks.out);
  }

  #showMarks(from: number | null, to: number | null): void {
    for (const [which, at] of [["in", from], ["out", to]] as const) {
      this.#marks[which].hidden = at === null;
      if (at !== null) this.#marks[which].style.left = px(at);
    }
    this.#range.hidden = from === null && to === null;
    const start = from ?? to ?? 0;
    this.#range.style.left = px(Math.min(start, to ?? start));
    this.#range.style.width = px(from !== null && to !== null ? Math.max(0, to - from) : 0);
  }
}

function mark(which: "in" | "out"): HTMLElement {
  return html`<i class=${`source-tape__mark source-tape__mark--${which}`} hidden>${which === "in" ? "IN" : "OUT"}</i>`;
}

function px(seconds: number): string {
  return `${(seconds * PIXELS_PER_SECOND).toFixed(1)}px`;
}
