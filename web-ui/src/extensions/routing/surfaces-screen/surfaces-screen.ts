import { Disposable } from "../../../core/disposable/disposable.ts";
import type { Show } from "../../../core/show/show.ts";
import type { Outputs } from "../../../generated/index.ts";
import { classes, html, morphChildren } from "../../../hosts/dom/dom.ts";
import { CrucialChanges } from "../dialogs/crucial-changes.ts";
import type { RoutingModel } from "../model/routing-model.ts";
import { TestImage } from "../test-image.ts";
import { fitted, sideBySide, type Arrangement } from "./geometry/arrange.ts";
import { Inspector } from "./inspector.ts";
import { outputList } from "./output-list.ts";
import { sectionsOf, surfaceOf } from "./sections-of.ts";
import type { ShownSection } from "./shown-section.ts";
import { SurfaceView } from "./surface-view/surface-view.ts";
import "./surfaces-screen.css";

/** How often it looks at what changes by itself (ms). */
const REFRESH_MS = 2000;

/**
 * The screen "Surfaces": an ME's picture over several displays, spread in a room. Each output shows a section of it, moved, pulled
 * and turned here; the displays follow at once.
 */
export class SurfacesScreen {
  readonly #model: RoutingModel;
  readonly #show: Show;
  readonly #testImage: TestImage;
  readonly #changes: CrucialChanges;
  readonly #tools = html`<div class="surfaces__tools"></div>`;
  readonly #view = new SurfaceView({
    onChange: (key, section) => this.#model.adjust(key, { section }),
    onDone: () => this.#model.endAdjust(),
  });
  readonly #outputs = html`<div></div>`;
  readonly #inspector = new Inspector({ onSet: (key, section) => this.#model.setSections(new Map([[key, section]])) });
  readonly #scroller = html`<div class="surfaces__scroller">${this.#view.element}<div class="surfaces__side">${this.#outputs}${this.#inspector.element}</div></div>`;
  readonly #none = html`<p class="surfaces__none">No output shows this ME: add one in Routing.</p>`;
  readonly #bar = html`<footer class="surfaces__bar"></footer>`;
  readonly element = html`<section class="surfaces">${this.#tools}${this.#none}${this.#scroller}${this.#bar}</section>`;
  readonly #subscriptions: Disposable;
  #timer: ReturnType<typeof setInterval> | undefined;
  #me: string | null = null;
  #chosen: string | null = null;
  #snaps = true;

  constructor(model: RoutingModel, show: Show) {
    this.#model = model;
    this.#show = show;
    this.#testImage = new TestImage(model, show);
    this.#changes = new CrucialChanges(model, show, { host: this.element, screen: "surfaces" });
    this.#subscriptions = Disposable.from(
      this.#testImage,
      model.onDidChange(() => this.#draw()),
      this.#testImage.onDidChange(() => this.#draw()),
      show.onDidChange(["show", "live"], () => this.#draw()),
    );
  }

  /** It is shown: takes the routing from the show, and looks again and again. */
  start(): void {
    if (this.#timer) return;
    this.#timer = setInterval(() => void this.#model.refresh(), REFRESH_MS);
    void this.#model.refresh();
    this.#draw();
  }

  /** Another screen is shown: no grid stays on, no dialog over the page. */
  stop(): void {
    if (!this.#timer) return;
    clearInterval(this.#timer);
    this.#timer = undefined;
    this.#testImage.stop();
    this.#changes.close();
  }

  dispose(): void {
    this.stop();
    this.#subscriptions.dispose();
  }

  #draw(): void {
    const { info } = this.#model;
    if (!info || !this.#timer) return;
    const me = this.#meOf(info);
    const size = surfaceOf(info, me);
    const sections = sectionsOf(this.#model.draft, info, me);
    const chosen = sections.find(({ key }) => key === this.#chosen) ?? sections[0] ?? null;
    this.#none.hidden = sections.length > 0;
    this.#scroller.hidden = !sections.length;
    this.#view.draw({ size, picture: this.#picture(me), sections, chosen: chosen?.key ?? null, snaps: this.#snaps });
    morphChildren(this.#outputs, outputList(sections, chosen?.key ?? null, (key) => this.#choose(key)));
    this.#inspector.draw(chosen);
    this.#drawTools(info, me, sections);
    this.#drawBar();
  }

  /** The chosen ME; at first the first one with a section, else the first. */
  #meOf(info: Outputs): string {
    const isThere = info.mes.some(({ name }) => name === this.#me);
    if (!isThere) this.#me = this.#model.draft.routes.find(({ section }) => section)?.me ?? info.mes[0].name;
    return this.#me!;
  }

  /** What is on program, as its thumbnail. */
  #picture(me: string): string | null {
    const { show, live } = this.#show.state;
    const scene = live.mes.find(({ name }) => name === me)?.program?.scene;
    return show.scenes.find(({ id }) => id === scene)?.thumbnail ?? null;
  }

  #drawTools(info: Outputs, me: string, sections: readonly ShownSection[]): void {
    const { width, height } = surfaceOf(info, me);
    const tool = (label: string, act: () => void, { isOn = false, title = "" } = {}) =>
      html`<button class=${classes("surfaces__tool", isOn && "surfaces__tool--on")} title=${title} aria-pressed=${String(isOn)} onclick=${act}>${label}</button>`;
    const choose = (name: string) => () => {
      this.#testImage.stop();
      [this.#me, this.#chosen] = [name, null];
      this.#draw();
    };
    const arrange = (label: string, title: string, arrangement: (outputs: readonly ShownSection[]) => Arrangement) =>
      sections.length ? html`<button class="surfaces__tool" title=${title} onclick=${() => void this.#changes.arrange(me, arrangement(sections))}>${label}</button>` : null;
    morphChildren(this.#tools, [
      ...(info.mes.length > 1 ? info.mes.map(({ name }) => tool(name, choose(name), { isOn: name === me })) : []),
      html`<span class="surfaces__size">${width} × ${height}</span>`,
      html`<button class="surfaces__tool" onclick=${() => this.#changes.openMeSettings(info.mes.find(({ name }) => name === me)!)}>size…</button>`,
      arrange("side by side…", "each output pixel for pixel beside the other, and the surface as large as that", sideBySide),
      arrange("fit to outputs…", "the surface as large as its sections need it", fitted),
      html`<span class="surfaces__space"></span>`,
      tool("snap", () => this.#toggleSnaps(), { isOn: this.#snaps, title: "to edges, middles and eighths of a turn" }),
      tool("test images", () => this.#testImage.toggleAll(), { isOn: this.#testImage.isOnAll, title: "on all outputs" }),
      tool("test grid", () => this.#testImage.toggleGrid(me), { isOn: this.#testImage.gridOf === me, title: "over the whole surface, on the real displays" }),
    ].filter((each) => each !== null));
  }

  #drawBar(): void {
    const { undoSteps, message } = this.#model;
    morphChildren(this.#bar, [
      html`<div class="surfaces__message" role="status">${message}</div>`,
      html`<button class="surfaces__tool" disabled=${undoSteps === 0} onclick=${() => void this.#changes.undo()}>${undoSteps > 1 ? `undo (${undoSteps})` : "undo"}</button>`,
    ]);
  }

  #choose(key: string): void {
    if (this.#chosen === key) return;
    this.#chosen = key;
    this.#draw();
  }

  #toggleSnaps(): void {
    this.#snaps = !this.#snaps;
    this.#draw();
  }
}
