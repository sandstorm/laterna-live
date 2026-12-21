import { Disposable } from "../disposable/disposable.ts";

/**
 * One event: its owner keeps the emitter and calls `fire`, everyone else gets `event` to subscribe with.
 * Listeners run in the order they subscribed; one that unsubscribes meanwhile is not called any more.
 */
export class EventEmitter<T> {
  readonly #listeners = new Set<(value: T) => void>();

  readonly event: Event<T> = (listener) => {
    // (wrapped: the same function may subscribe twice, and unsubscribe once)
    const entry = (value: T) => listener(value);
    this.#listeners.add(entry);
    return new Disposable(() => this.#listeners.delete(entry));
  };

  fire(value: T): void {
    for (const listener of [...this.#listeners]) if (this.#listeners.has(listener)) listener(value);
  }
}

/** Subscribes `listener`; disposing the result unsubscribes it. */
export type Event<T> = (listener: (value: T) => void) => Disposable;
