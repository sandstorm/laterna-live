import type { Command, DskCommand, Me, MeCommand, StateParts, UiState } from "../../generated/index.ts";
import { EventEmitter } from "../event-emitter/event-emitter.ts";
import type { Disposable } from "../disposable/disposable.ts";
import { PendingChanges } from "./pending-changes.ts";
import { withParts } from "./received-state.ts";

/** A part of the state, as the show sends it and views subscribe to it. */
export type Part = keyof UiState;

/** A value of the show that this page changes: a key of its own, and where it is in the state. */
export interface Shared<T> {
  readonly key: string;
  readonly of: (state: UiState) => T;
  /** the state with `value` there */
  readonly with: (state: UiState, value: T) => UiState;
}

/** Whether `parts` is a whole state, as the first message is. */
export function isWhole(parts: StateParts): parts is UiState {
  return !!(parts.show && parts.controls && parts.live && parts.timelines && parts.sound && parts.music && parts.log);
}

/** How the show is reached: the page's connection, or a test. */
export interface Delivery {
  /** Sends the commands, to be carried out in this order. */
  deliver(commands: Command[]): void;
  /** Calls `run` with the page's next frame. */
  nextFrame(run: () => void): void;
}

/**
 * The show as this page sees it: the state Rust sent, with the changes made here that Rust does not have yet already in it.
 *
 * Views read `state`, and draw again when a part they show changes (`onDidChange`). Nothing but the show's commands
 * changes the show: `send`, or `change` for a value that has to be seen at once.
 */
export class Show {
  readonly #delivery: Delivery;
  readonly #changed = new EventEmitter<ReadonlySet<Part>>();
  readonly #pending = new PendingChanges();
  readonly #soon = new Map<string, Command>();
  #received: UiState;
  #state: UiState;

  /** `first`: the first state that came in; there is no show without one. */
  constructor(first: UiState, delivery: Delivery) {
    this.#received = this.#state = first;
    this.#delivery = delivery;
  }

  get state(): UiState {
    return this.#state;
  }

  /** The ME this page (and the APC) works on. */
  get activeMe(): Me {
    return this.#state.live.mes[this.#state.show.activeMe];
  }

  /** Calls `listener` after any of `parts` changed. */
  onDidChange(parts: readonly Part[], listener: () => void): Disposable {
    return this.#changed.event((changed) => {
      if (parts.some((part) => changed.has(part))) listener();
    });
  }

  /** Parts that came from the show. */
  receive(parts: StateParts): void {
    this.#received = withParts(this.#received, parts);
    this.#pending.settle(this.#received);
    this.#update();
  }

  send(...commands: Command[]): void {
    if (commands.length) this.#delivery.deliver(commands);
  }

  /** Sends `command` with the next frame; another one for the same `key` before then replaces it. */
  sendSoon(key: string, command: Command): void {
    if (!this.#soon.size) this.#delivery.nextFrame(() => this.#sendCollected());
    this.#soon.set(key, command);
  }

  /** `command` for the active ME. */
  sendToMe(command: MeCommand): void {
    this.send({ me: this.#state.show.activeMe, ...command });
  }

  /** `command` for DSK `dsk` (0..) of the active ME. */
  sendToDsk(dsk: number, command: DskCommand): void {
    this.send({ me: this.#state.show.activeMe, dsk, ...command });
  }

  /** `shared` is `value` from now on: seen at once, sent with `command`. */
  change<T>(shared: Shared<T>, value: T, command: Command): void {
    this.#pending.add(shared, value, () => {
      this.#pending.settle(this.#received);
      this.#update();
    });
    this.send(command);
    this.#update();
  }

  #sendCollected(): void {
    const commands = [...this.#soon.values()];
    this.#soon.clear();
    this.send(...commands);
  }

  #update(): void {
    const before = this.#state;
    this.#state = this.#pending.over(this.#received);
    const parts = Object.keys(this.#state) as Part[];
    const changed = new Set(parts.filter((part) => before[part] !== this.#state[part]));
    if (changed.size) this.#changed.fire(changed);
  }
}
