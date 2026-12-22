import type { TimelineCommand, TimelineState } from "../../../generated/index.ts";
import type { Interruption } from "../../../core/interruption/interruption.ts";
import type { Show } from "../../../core/show/show.ts";
import { transportInterruption, type TransportStep } from "../model/transport/on-air.ts";
import { ScrubSender } from "./scrub-sender.ts";

/** Asks the operator before what interrupts the show; false: not wanted. */
export type Ask = (interruption: Interruption) => Promise<boolean>;

/** Without a state for this long (s) the connection is down: the time stands. */
const LONGEST_WAIT = 1;

/** Plays the show's timelines, and knows where each one is: one that plays goes on between two states. What would stop or move
 *  a locked timeline on air, or fade out another on air, asks first. A standing one moved by hand is scrubbed: the show's monitor
 *  outputs follow its playhead. */
export class Player {
  readonly #show: Show;
  readonly #ask: Ask;
  readonly #said = new Map<string, { state: TimelineState; at: number }>();
  readonly #scrub: ScrubSender;

  constructor(show: Show, ask: Ask) {
    this.#show = show;
    this.#ask = ask;
    this.#scrub = new ScrubSender({ send: (command) => show.send(command), now: () => performance.now(), later: (run, ms) => setTimeout(run, ms) });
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
    const to = Math.max(0, at);
    const isStanding = !this.stateOf(scene)?.playing;
    void this.#step(scene, { do: "seek", at: to }).then((isDone) => {
      if (isDone && isStanding) this.#scrub.moved(scene, to);
    });
  }

  /** On air it cannot be changed while it is locked. */
  lock(scene: string, locked: boolean): void {
    this.#tell(scene, { do: "lock", locked });
  }

  /** Whether it was told. */
  async #step(scene: string, step: TransportStep): Promise<boolean> {
    const interruption = transportInterruption(this.#show.state, scene, step);
    const isWanted = !interruption || (await this.#ask(interruption));
    if (isWanted) this.#tell(scene, step);
    return isWanted;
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
