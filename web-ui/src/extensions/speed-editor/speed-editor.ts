import type { SpeedEditorInput } from "../../generated/index.ts";
import { Disposable } from "../../core/disposable/disposable.ts";
import type { Show } from "../../core/show/show.ts";
import type { Actions } from "../../hosts/actions/actions.ts";
import { html } from "../../hosts/dom/dom.ts";
import type { Extension } from "../../hosts/extension-host/extension-host.ts";
import { changes } from "./model/input-changes.ts";
import { follow, settle, shuttling, START, wheelOf, type ActionCall, type Deck, type Navigation, type WheelEdit } from "./model/key-map.ts";
import { paced, type Pace } from "./model/wheel-gear.ts";
import { batteryText, isLow } from "./model/battery.ts";
import { lights, type EditingFacts } from "./model/lights.ts";
import "./speed-editor.css";

/** How often the page says that it still edits with the Speed Editor (ms; the show forgets it after 3 s). */
const STILL_HERE_MS = 1000;
/** How often a shuttle moves the playhead, and a waiting press is looked at (ms). */
const TICK_MS = 50;

const WHEEL_NAMES: Record<Navigation | WheelEdit, string> = {
  shuttle: "SHTL",
  jog: "JOG",
  scroll: "SCRL",
  trimIn: "TRIM IN",
  trimOut: "TRIM OUT",
  roll: "ROLL",
  slide: "SLIDE",
  slipSource: "SLIP SRC",
  slipDestination: "SLIP DEST",
  transitionDuration: "TRANS DUR",
  move: "MOVE",
};

/**
 * The Blackmagic Speed Editor on the Timelines screen: the show passes on what its keys and wheel do (`live.speedEditor`), this
 * page runs the timeline's actions for them (see README.md) and says which keys light. Of several pages the one that turned to
 * its Timelines screen last has it.
 */
export const speedEditor: Extension = {
  id: "speed-editor",
  activate({ show, window, actions, subscriptions }) {
    const desk = new SpeedEditorDesk(show, actions);
    const chip = html`<span class="speed-editor" title="Speed Editor" hidden></span>`;
    const draw = () => {
      desk.follow();
      chip.hidden = !desk.isHeld;
      const battery = batteryText(show.state.live.speedEditor.input);
      const { editing, navigation } = desk.deck;
      chip.textContent = desk.isHeld ? [desk.isSource ? "SOURCE" : "TIMELINE", WHEEL_NAMES[editing ?? navigation], battery].filter(Boolean).join(" · ") : "";
      chip.classList.toggle("speed-editor--low", desk.isHeld && isLow(show.state.live.speedEditor.input));
    };
    const take = () => desk.take();
    document.addEventListener("pointerdown", take, true);
    document.addEventListener("keydown", take, true);
    const timers = [setInterval(() => desk.sayStillHere(), STILL_HERE_MS), setInterval(() => desk.tick(TICK_MS / 1000), TICK_MS)];
    subscriptions.push(
      window.addTo("topbar", chip, 70),
      show.onDidChange(["live"], draw),
      window.onDidChangeScreen(() => {
        desk.take();
        draw();
      }),
      new Disposable(() => {
        timers.forEach(clearInterval);
        document.removeEventListener("pointerdown", take, true);
        document.removeEventListener("keydown", take, true);
      }),
    );
    draw();
  },
};

/** The Speed Editor as this page has it: who has it, what was pressed since, how fast its wheel turns, its lights. */
class SpeedEditorDesk {
  readonly #show: Show;
  readonly #actions: Actions;
  /** This page's name for the show: made up once. */
  readonly #page = Math.random().toString(36).slice(2, 12);
  #deck: Deck = START;
  #seen: SpeedEditorInput | null = null;
  #pace: Pace | null = null;
  #lit: string | null = null;

  constructor(show: Show, actions: Actions) {
    this.#show = show;
    this.#actions = actions;
  }

  get deck(): Deck {
    return this.#deck;
  }

  /** The show says that this page has it, and it is connected. */
  get isHeld(): boolean {
    const view = this.#show.state.live.speedEditor;
    return view.page === this.#page && !!view.input.device;
  }

  get isSource(): boolean {
    return !!this.#facts()?.source;
  }

  /** What came from the device since the last state: done, if this page has it and a timeline open. */
  follow(): void {
    const { input, page } = this.#show.state.live.speedEditor;
    const facts = this.#facts();
    if (this.#seen && page === this.#page && facts?.isOpen) this.#take(changes(this.#seen, input), input);
    this.#seen = input;
    this.#light(false);
  }

  /** The operator turned to this page: it takes the Speed Editor, if it has a timeline open. */
  take(): void {
    if (this.#show.state.live.speedEditor.page !== this.#page) this.#light(true);
  }

  sayStillHere(): void {
    this.#lit = null;
    this.#light(false);
  }

  /** `seconds` passed: a press that waited for a second one does its work; while shuttling the playhead goes on by itself. */
  tick(seconds: number): void {
    if (!this.isHeld || !this.#facts()?.isOpen) return;
    this.#apply(settle(this.#deck, performance.now()));
    const speed = shuttling(this.#deck, this.#seen?.shuttle ?? 0);
    if (speed) this.#run([{ action: "timeline.seekBy", args: [speed * seconds] }]);
  }

  #take({ pressed, steps }: ReturnType<typeof changes>, input: SpeedEditorInput): void {
    const at = performance.now();
    if (steps) this.#pace = paced(this.#pace, steps, at);
    this.#apply(follow(this.#deck, { pressed, held: input.held, steps, shuttle: input.shuttle, at, pace: this.#pace }));
  }

  #apply(next: { deck: Deck; run: ActionCall[] }): void {
    this.#deck = next.deck;
    this.#run(next.run);
    this.#light(false);
  }

  /** Runs the actions there are (the dissolves' may not be there yet). */
  #run(calls: readonly ActionCall[]): void {
    for (const { action, args } of calls) if (this.#actions.has(action)) this.#actions.run(action, ...args);
  }

  #facts(): EditingFacts | null {
    let facts: EditingFacts | null = null;
    this.#run([{ action: "timeline.facts", args: [(said: EditingFacts) => (facts = said)] }]);
    return facts;
  }

  /** Tells the show which keys light, when they changed or it is asked to (`take`: from another page). Only while this page has a
   *  timeline open on the Timelines screen, or had until now. */
  #light(take: boolean): void {
    const facts = this.#facts();
    const isMine = this.#show.state.live.speedEditor.page === this.#page;
    const isOpen = !!facts?.isOpen;
    // (a page that closed its timeline darkens the keys once; one that never had it says nothing)
    if (!(isOpen || (isMine && !take))) return;
    const keys = isOpen ? lights(this.#deck, facts) : [];
    const wheel = isOpen ? wheelOf(this.#deck) : "relative";
    const said = JSON.stringify([keys, wheel]);
    if (!take && said === this.#lit) return;
    this.#lit = said;
    this.#show.send({ do: "speedEditorLights", page: this.#page, lights: keys, wheel, take });
  }

}
