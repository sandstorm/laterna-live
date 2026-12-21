import { Disposable } from "../../../core/disposable/disposable.ts";
import type { Show } from "../../../core/show/show.ts";
import type { Surface } from "../../../generated/index.ts";
import { openDialog } from "../../../hosts/dialog/dialog.ts";
import { classes, html, morphChildren } from "../../../hosts/dom/dom.ts";
import { sourceName } from "../model/outputs/names.ts";
import { findSurface } from "../model/plan/surfaces.ts";
import type { RoutingModel } from "../model/routing-model.ts";
import type { TestImage } from "../test-image.ts";
import { sideBySide } from "./geometry/arrange.ts";
import { Inspector } from "./inspector.ts";
import { outputList } from "./output-list.ts";
import { programPicture } from "./program-picture.ts";
import { pictureOf, sectionsOf } from "./sections-of.ts";
import type { ShownSection } from "./shown-section.ts";
import { SurfaceView } from "./surface-view/surface-view.ts";
import "./arrange-dialog.css";

/**
 * A surface arranged, in a dialog over the board: the ME's picture with the sections of the surface's outputs, moved, pulled and
 * turned here. The displays follow at once, but where the ME waits for another size. The ME's size is set at the ME, never here.
 */
export class ArrangeDialog {
  readonly #model: RoutingModel;
  readonly #show: Show;
  readonly #testImage: TestImage;
  readonly #host: HTMLElement;
  readonly #head = html`<div class="arrange-dialog__head"></div>`;
  readonly #view = new SurfaceView({
    onChange: (key, section) => this.#model.adjust(key, { section }),
    onDone: () => this.#model.endAdjust(),
  });
  readonly #outputs = html`<div></div>`;
  readonly #inspector = new Inspector({ onSet: (key, section) => this.#model.setSections(new Map([[key, section]])) });
  readonly #body = html`<div class="arrange-dialog__body">${this.#view.element}<div class="arrange-dialog__side">${this.#outputs}${this.#inspector.element}</div></div>`;
  readonly #none = html`<p class="arrange-dialog__none">No output on this surface: route one to it.</p>`;
  #dialog: HTMLDialogElement | null = null;
  #subscriptions: Disposable | null = null;
  #surface = 0;
  #chosen: string | null = null;
  #snaps = true;

  /** `host`: where the dialog is put. */
  constructor(model: RoutingModel, show: Show, { testImage, host }: { testImage: TestImage; host: HTMLElement }) {
    this.#model = model;
    this.#show = show;
    this.#testImage = testImage;
    this.#host = host;
  }

  open(surface: number): void {
    this.close();
    [this.#surface, this.#chosen] = [surface, null];
    const dialog = openDialog(this.#host, html`<div class="arrange-dialog__content">${this.#head}${this.#none}${this.#body}</div>`, "arrange-dialog");
    dialog.addEventListener("close", () => this.#closed(dialog));
    this.#dialog = dialog;
    this.#subscriptions = Disposable.from(
      this.#model.onDidChange(() => this.#draw()),
      this.#testImage.onDidChange(() => this.#draw()),
      this.#show.onDidChange(["show", "live"], () => this.#draw()),
    );
    this.#draw();
  }

  close(): void {
    this.#dialog?.close();
  }

  dispose(): void {
    this.close();
  }

  #closed(dialog: HTMLDialogElement): void {
    if (this.#dialog !== dialog) return;
    this.#dialog = null;
    this.#subscriptions?.dispose();
    this.#subscriptions = null;
    if (this.#testImage.gridOf === this.#surface) this.#testImage.stopGrid();
  }

  #draw(): void {
    const { info, draft } = this.#model;
    const surface = findSurface(draft, this.#surface);
    // (removed meanwhile, perhaps on another device)
    if (!surface) return this.close();
    if (!info) return;
    const sections = sectionsOf(draft, info, surface.id);
    const chosen = sections.find(({ key }) => key === this.#chosen) ?? sections[0] ?? null;
    this.#none.hidden = sections.length > 0;
    this.#body.hidden = !sections.length;
    this.#view.draw({ size: pictureOf(draft, surface.id), picture: programPicture(this.#show, draft, surface.me), sections, chosen: chosen?.key ?? null, snaps: this.#snaps });
    morphChildren(this.#outputs, outputList(sections, chosen?.key ?? null, (key) => this.#choose(key)));
    this.#inspector.draw(chosen);
    this.#drawHead(surface, sections);
  }

  #drawHead(surface: Surface, sections: readonly ShownSection[]): void {
    const { width, height } = pictureOf(this.#model.draft, surface.id);
    const tool = (label: string, act: () => void, { isOn = false, title = "" } = {}) =>
      html`<button class=${classes("arrange-dialog__tool", isOn && "arrange-dialog__tool--on")} title=${title} aria-pressed=${String(isOn)} onclick=${act}>${label}</button>`;
    const placeSideBySide = () => this.#model.setSections(sideBySide(sections, { width, height }));
    morphChildren(this.#head, [
      html`<h3 class="arrange-dialog__title">${surface.name}</h3>`,
      html`<span class="arrange-dialog__facts">${sourceName(surface)} · ME ${width}×${height}</span>`,
      html`<span class="arrange-dialog__space"></span>`,
      sections.length > 1 ? tool("side by side", placeSideBySide, { title: "next to each other" }) : null,
      tool("snap", () => this.#toggleSnaps(), { isOn: this.#snaps, title: "edges, middles, 45°" }),
      tool("test grid", () => this.#testImage.toggleGrid(surface.id), { isOn: this.#testImage.gridOf === surface.id, title: "on the real displays" }),
      html`<button class="arrange-dialog__tool arrange-dialog__tool--done" onclick=${() => this.close()}>done</button>`,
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
