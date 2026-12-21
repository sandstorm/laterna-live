import { EventEmitter } from "../../../core/event-emitter/event-emitter.ts";
import type { FindShowReply, FoundShowView, GroupEdit, Reply, ShowSetup } from "../../../generated/index.ts";

/** What the show answers. */
export interface ShowSetupServer {
  load(): Promise<ShowSetup>;
  editGroups(edit: GroupEdit): Promise<Reply>;
  /** The show in `folder`, checked. */
  find(folder: string): Promise<FindShowReply>;
  open(folder: string): Promise<Reply>;
}

const NOT_REACHABLE = "the switcher is not reachable";

/** The show's folders and files, and the other shows, as the screen shows them. */
export class ShowSetupModel {
  readonly #server: ShowSetupServer;
  readonly #changed = new EventEmitter<void>();
  #setup: ShowSetup | null = null;
  #message = "";
  #isBusy = false;

  constructor(server: ShowSetupServer) {
    this.#server = server;
  }

  /** Null: not known yet. */
  get setup(): ShowSetup | null {
    return this.#setup;
  }

  /** What happened last. */
  get message(): string {
    return this.#message;
  }

  /** Something was sent and is not answered yet. */
  get isBusy(): boolean {
    return this.#isBusy;
  }

  readonly onDidChange = this.#changed.event;

  async load(): Promise<void> {
    try {
      this.#setup = await this.#server.load();
      this.#message = "";
    } catch {
      this.#message = NOT_REACHABLE;
    }
    this.#changed.fire();
  }

  /** True: done, and the folders are loaded again. */
  async editGroups(edit: GroupEdit): Promise<boolean> {
    const { ok } = await this.#ask(() => this.#server.editGroups(edit), failed);
    if (ok) await this.load();
    return ok;
  }

  /** The show in `folder` if it can be opened; else the message says why not. */
  async find(folder: string): Promise<FoundShowView | null> {
    return (await this.#ask(() => this.#server.find(folder), (error): FindShowReply => ({ show: null, error }))).show;
  }

  /** The switcher ends and starts again with the show; the connection loads the page anew then. */
  async open({ name, folder }: FoundShowView): Promise<boolean> {
    const { ok } = await this.#ask(() => this.#server.open(folder), failed);
    if (ok) this.#say(`${name} opens; this page comes back by itself. If it does not, look at the computer.`);
    return ok;
  }

  /** One question at a time; its error becomes the message. */
  async #ask<T extends { error?: string | null }>(ask: () => Promise<T>, unreachable: (error: string) => T): Promise<T> {
    this.#isBusy = true;
    this.#say("");
    const reply = await ask().catch(() => unreachable(NOT_REACHABLE));
    this.#isBusy = false;
    this.#say(reply.error ?? "");
    return reply;
  }

  #say(message: string): void {
    this.#message = message;
    this.#changed.fire();
  }
}

function failed(error: string): Reply {
  return { ok: false, error };
}
