import type { TimelineCommand, TimelineState } from "../../../generated/index.ts";
import type { Show } from "../../../core/show/show.ts";

/** Without a state for this long (s) the connection is down: the time stands. */
const LONGEST_WAIT = 1;

/** Plays the show's timelines, and knows where each one is: one that plays goes on between two states. */
export class Player {
  readonly #show: Show;
  readonly #said = new Map<string, { state: TimelineState; at: number }>();

  constructor(show: Show) {
    this.#show = show;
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
    if (state) this.#tell(scene, { do: state.playing ? "stop" : "play" });
  }

  /** Its songs fade out, then it stands. */
  fadeOut(scene: string): void {
    this.#tell(scene, { do: "fadeOut" });
  }

  seek(scene: string, at: number): void {
    this.#tell(scene, { do: "seek", at: Math.max(0, at) });
  }

  /** On air it cannot be changed while it is locked. */
  lock(scene: string, locked: boolean): void {
    this.#tell(scene, { do: "lock", locked });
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
