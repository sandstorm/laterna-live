import { Disposable } from "../../../core/disposable/disposable.ts";
import type { Show } from "../../../core/show/show.ts";
import type { Outputs } from "../../../generated/index.ts";
import { classes, html, morphChildren } from "../../../hosts/dom/dom.ts";
import type { CrucialChanges } from "../dialogs/crucial-changes.ts";
import { findMe } from "../model/plan/mes.ts";
import type { RoutingModel } from "../model/routing-model.ts";
import type { Plan } from "../model/plan/plan.ts";
import type { TestImage } from "../test-image.ts";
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
 * and turned here; the displays follow at once, but where the surface waits for another size.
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
  readonly element = html`<section class="surfaces">${this.#tools}${this.#none}${this.#scroller}</section>`;
  readonly #subscriptions: Disposable;
  #timer: ReturnType<typeof setInterval> | undefined;
  #me: string | null = null;
  #chosen: string | null = null;
  #snaps = true;

  constructor(model: RoutingModel, show: Show, { testImage, changes }: { testImage: TestImage; changes: CrucialChanges }) {
    this.#model = model;
    this.#show = show;
    this.#testImage = testImage;
    this.#changes = changes;
    this.#subscriptions = Disposable.from(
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

  /** Another screen is shown: no grid stays on. */
  stop(): void {
    if (!this.#timer) return;
    clearInterval(this.#timer);
    this.#timer = undefined;
    this.#testImage.stopGrid();
  }

  dispose(): void {
    this.stop();
    this.#subscriptions.dispose();
  }

  #draw(): void {
    const { info, draft } = this.#model;
    if (!info || !this.#timer) return;
    const me = this.#meOf(draft);
    const size = surfaceOf(draft, me);
    const sections = sectionsOf(draft, info, me);
    const chosen = sections.find(({ key }) => key === this.#chosen) ?? sections[0] ?? null;
    this.#none.hidden = sections.length > 0;
    this.#scroller.hidden = !sections.length;
    this.#view.draw({ size, picture: this.#picture(me), sections, chosen: chosen?.key ?? null, snaps: this.#snaps });
    morphChildren(this.#outputs, outputList(sections, chosen?.key ?? null, (key) => this.#choose(key)));
    this.#inspector.draw(chosen);
    this.#drawTools(info, me, sections);
  }

  /** The chosen ME; at first the first one with a section, else the first. */
  #meOf(draft: Plan): string {
    if (!findMe(draft, this.#me ?? "")) this.#me = draft.routes.find(({ section }) => section)?.me ?? draft.mes[0].name;
    return this.#me!;
  }

  /** What `me` is called in the show now. */
  #nameNow(me: string): string {
    return findMe(this.#model.draft, me)?.was ?? me;
  }

  /** What is on program, as its thumbnail. */
  #picture(me: string): string | null {
    const { show, live } = this.#show.state;
    const scene = live.mes.find(({ name }) => name === this.#nameNow(me))?.program?.scene;
    return show.scenes.find(({ id }) => id === scene)?.thumbnail ?? null;
  }

  #drawTools({ show }: Outputs, me: string, sections: readonly ShownSection[]): void {
    const { mes } = this.#model.draft;
    const { width, height } = surfaceOf(this.#model.draft, me);
    const grid = this.#nameNow(me);
    const tool = (label: string, act: () => void, { isOn = false, title = "" } = {}) =>
      html`<button class=${classes("surfaces__tool", isOn && "surfaces__tool--on")} title=${title} aria-pressed=${String(isOn)} onclick=${act}>${label}</button>`;
    const choose = (name: string) => () => {
      this.#testImage.stopGrid();
      [this.#me, this.#chosen] = [name, null];
      this.#draw();
    };
    const arrange = (label: string, title: string, arrangement: (outputs: readonly ShownSection[]) => Arrangement) => {
      const place = () => {
        const { size, sections: placed } = arrangement(sections);
        this.#model.arrange(me, size, placed);
      };
      return show && sections.length ? tool(label, place, { title }) : null;
    };
    morphChildren(this.#tools, [
      ...(mes.length > 1 ? mes.map(({ name }) => tool(name, choose(name), { isOn: name === me })) : []),
      html`<span class="surfaces__size">${width} × ${height}</span>`,
      show ? tool("size", () => this.#changes.openMeSettings(me)) : null,
      arrange("side by side", "each output pixel for pixel beside the other, and the surface as large as that", sideBySide),
      arrange("fit to outputs", "the surface as large as its sections need it", fitted),
      html`<span class="surfaces__space"></span>`,
      tool("snap", () => this.#toggleSnaps(), { isOn: this.#snaps, title: "to edges, middles and eighths of a turn" }),
      tool("test grid", () => this.#testImage.toggleGrid(grid), { isOn: this.#testImage.gridOf === grid, title: "over the whole surface, on the real displays" }),
    ].filter((each) => each !== null));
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
