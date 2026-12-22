import { Disposable } from "../../core/disposable/disposable.ts";

/** What an action does; its arguments are what whoever runs it gives it. */
export type ActionHandler = (...args: any[]) => void;

/** A key that runs an action. */
export interface KeyBinding {
  /** `KeyboardEvent.key`, small: "c", " ", "pagedown"; with Ctrl or Cmd: "mod+1". */
  readonly key: string;
  readonly action: string;
  /** What the action is given. */
  readonly args?: readonly unknown[];
  /** Whether the key means this now (another screen is shown, nothing is open); left out: always. */
  readonly when?: () => boolean;
  /** Only with Shift (true) or without it (false); left out: either way. */
  readonly shift?: boolean;
  /** False: a key held down runs it once. Left out: again and again. */
  readonly repeats?: boolean;
}

/**
 * What the page can do, by name (`automix.open`): keys run it, and it is how one extension uses another. (A command, in
 * contrast, is what goes to the show; an action may send some.)
 */
export class Actions {
  readonly #handlers = new Map<string, ActionHandler>();
  readonly #keys = new Set<KeyBinding>();

  constructor() {
    document.addEventListener("keydown", (event) => this.#onKey(event));
  }

  /** `<extension>.<name>`; registered twice is an error. */
  register(id: string, handler: ActionHandler): Disposable {
    if (this.#handlers.has(id)) throw new Error(`the action ${id} is there already`);
    this.#handlers.set(id, handler);
    return new Disposable(() => this.#handlers.delete(id));
  }

  /** Whether there is an action `id` (one of an extension that is not there, or not yet). */
  has(id: string): boolean {
    return this.#handlers.has(id);
  }

  run(id: string, ...args: unknown[]): void {
    const handler = this.#handlers.get(id);
    if (!handler) throw new Error(`there is no action ${id}`);
    handler(...args);
  }

  /** Of several for a key, the first whose `when` holds runs. Keys typed into a field are never meant. */
  registerKey(binding: KeyBinding): Disposable {
    this.#keys.add(binding);
    return new Disposable(() => this.#keys.delete(binding));
  }

  #onKey(event: KeyboardEvent): void {
    if (isField(event.target)) return;
    const key = (event.ctrlKey || event.metaKey ? "mod+" : "") + event.key.toLowerCase();
    const binding = [...this.#keys].find((each) => each.key === key && (each.shift ?? event.shiftKey) === event.shiftKey && (each.when?.() ?? true));
    if (!binding) return;
    event.preventDefault();
    if (event.repeat && binding.repeats === false) return;
    this.run(binding.action, ...(binding.args ?? []));
  }
}

function isField(target: EventTarget | null): boolean {
  return target instanceof HTMLElement && ["INPUT", "SELECT", "TEXTAREA"].includes(target.tagName);
}
