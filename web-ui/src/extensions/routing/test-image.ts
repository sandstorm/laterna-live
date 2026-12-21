import { EventEmitter } from "../../core/event-emitter/event-emitter.ts";
import type { Show } from "../../core/show/show.ts";
import { testImageRequests, type TestImages } from "./model/outputs/test-image.ts";
import type { RoutingModel } from "./model/routing-model.ts";

/** It fades unless it is asked for again (ms). */
const ASK_AGAIN_MS = 600;
const NONE: TestImages = { all: false, held: null, grid: null };

/** The test image: outputs show it as long as it is asked for, all of them, or the one whose IDENTIFY is held. */
export class TestImage {
  readonly #model: RoutingModel;
  readonly #show: Show;
  readonly #changed = new EventEmitter<void>();
  readonly #letGo = () => {
    if (this.#images.held !== null) this.#set({ ...this.#images, held: null });
  };
  #images = NONE;
  #askAgain: ReturnType<typeof setInterval> | undefined;

  constructor(model: RoutingModel, show: Show) {
    this.#model = model;
    this.#show = show;
    for (const name of LETS_GO) window.addEventListener(name, this.#letGo);
  }

  readonly onDidChange = this.#changed.event;

  get isOnAll(): boolean {
    return this.#images.all;
  }

  toggleAll(): void {
    this.#set({ ...NONE, all: !this.#images.all });
  }

  /** The surface whose outputs show the grid over the ME's picture. */
  get gridOf(): number | null {
    return this.#images.grid;
  }

  toggleGrid(surface: number): void {
    this.#set({ ...NONE, grid: this.#images.grid === surface ? null : surface });
  }

  /** The surface is not looked at any more. */
  stopGrid(): void {
    if (this.#images.grid !== null) this.#set({ ...this.#images, grid: null });
  }

  /** The output with `key` shows it until the pointer is let go. */
  hold(key: string): void {
    this.#set({ ...this.#images, held: key });
  }

  stop(): void {
    if (isOn(this.#images)) this.#set(NONE);
  }

  dispose(): void {
    this.stop();
    for (const name of LETS_GO) window.removeEventListener(name, this.#letGo);
  }

  #set(images: TestImages): void {
    this.#images = images;
    clearInterval(this.#askAgain);
    if (isOn(images)) this.#askAgain = setInterval(() => this.#ask(), ASK_AGAIN_MS);
    this.#ask();
    this.#changed.fire();
  }

  #ask(): void {
    const { info, applied } = this.#model;
    // (locked meanwhile, perhaps on another device: it fades)
    if (info && this.#show.state.show.mode === "setup") this.#show.send({ do: "identify", outputs: testImageRequests(applied.routes, info, this.#images) });
  }
}

function isOn({ all, held, grid }: TestImages): boolean {
  return all || held !== null || grid !== null;
}

const LETS_GO = ["pointerup", "pointercancel", "blur"] as const;
