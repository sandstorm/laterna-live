import type { TimelineCommand, TimelineState } from "../../../generated/index.ts";
import type { Interruption } from "../../../core/interruption/interruption.ts";
import type { Show } from "../../../core/show/show.ts";
import { transportInterruption, type TransportStep } from "../model/transport/on-air.ts";

/** Asks the operator before what interrupts the show; false: not wanted. */
export type Ask = (interruption: Interruption) => Promise<boolean>;

/** Without a state for this long (s) the connection is down: the time stands. */
const LONGEST_WAIT = 1;

/** Plays the show's timelines, and knows where each one is: one that plays goes on between two states. What would stop or move
 *  a locked timeline on air, or fade out another on air, asks first. */
export class Player {
  readonly #show: Show;
  readonly #ask: Ask;
  readonly #said = new Map<string, { state: TimelineState; at: number }>();

  constructor(show: Show, ask: Ask) {
    this.#show = show;
    this.#ask = ask;
  }

  stateOf(scene: string | null): TimelineState | undefined {
    return this.#show.state.timelines.find((timeline) => timeline.scene === scene);
  }

  /** Seconds from the start of the timeline `scene` (0: there is none). */
  positionOf(scene: string | null): number {
    const state = this.stateOf(scene);
    if (!state) return 0;
    const since = Math.min(LONGEST_WAIT, (performance.now() - this.#saidAt(state)) / 1000);
    return state.position + (state.playing ? since : 0);
  }

  playOrStop(scene: string): void {
    const state = this.stateOf(scene);
    if (state) void this.#step(scene, { do: state.playing ? "stop" : "play" });
  }

  /** Its songs fade out, then it stands. */
  fadeOut(scene: string): void {
    this.#tell(scene, { do: "fadeOut" });
  }

  seek(scene: string, at: number): void {
    void this.#step(scene, { do: "seek", at: Math.max(0, at) });
  }

  /** On air it cannot be changed while it is locked. */
  lock(scene: string, locked: boolean): void {
    this.#tell(scene, { do: "lock", locked });
  }

  async #step(scene: string, step: TransportStep): Promise<void> {
    const interruption = transportInterruption(this.#show.state, scene, step);
    if (!interruption || (await this.#ask(interruption))) this.#tell(scene, step);
  }

  #tell(scene: string, command: TimelineCommand): void {
    this.#show.send({ timeline: scene, ...command });
  }

  #saidAt(state: TimelineState): number {
    const last = this.#said.get(state.scene);
    if (last?.state === state) return last.at;
    const at = performance.now();
    this.#said.set(state.scene, { state, at });
    return at;
  }
}
