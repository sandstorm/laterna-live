/** Says whether something has to be built again: whether any of what it is built from is another one than the last time. */
export class BuiltFrom {
  #last: readonly unknown[] | null = null;

  isOutdated(...from: unknown[]): boolean {
    const isSame = this.#last?.length === from.length && from.every((each, k) => each === this.#last![k]);
    this.#last = from;
    return !isSame;
  }
}
