/**
 * Releases something once, on `dispose()` (later calls do nothing).
 *
 * Every registration and every listener returns one. An extension puts it into `context.subscriptions`.
 */
export class Disposable {
  /** One for several: the last one goes first. */
  static from(...disposables: { dispose(): unknown }[]): Disposable {
    return new Disposable(() => {
      for (const disposable of [...disposables].reverse()) disposable.dispose();
    });
  }

  #onDispose: (() => unknown) | null;

  constructor(onDispose: () => unknown) {
    this.#onDispose = onDispose;
  }

  dispose(): void {
    const release = this.#onDispose;
    this.#onDispose = null;
    release?.();
  }
}
