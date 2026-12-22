import type { SpeedEditorInput, SpeedEditorKey } from "../../generated/index.ts";
import { Disposable } from "../../core/disposable/disposable.ts";
import type { Show } from "../../core/show/show.ts";
import type { Actions } from "../../hosts/actions/actions.ts";
import { html } from "../../hosts/dom/dom.ts";
import type { Extension } from "../../hosts/extension-host/extension-host.ts";
import { changes } from "./model/input-changes.ts";
import { press, shuttleSpeed, START, turn, type ActionCall, type Deck, type Wheel } from "./model/key-map.ts";
import { batteryText, isLow } from "./model/battery.ts";
import { lights, type EditingFacts } from "./model/lights.ts";
import "./speed-editor.css";

/** How often the page says that it still edits with the Speed Editor (ms; the show forgets it after 3 s). */
const STILL_HERE_MS = 1000;
/** How often a shuttle moves the playhead (ms). */
const SHUTTLE_MS = 100;

const WHEEL_NAMES: Record<Wheel, string> = {
  shuttle: "SHTL",
  jog: "JOG",
  scroll: "SCRL",
  trimIn: "TRIM IN",
  trimOut: "TRIM OUT",
  roll: "ROLL",
  slipSource: "SLIP SRC",
  slipDestination: "SLIP DEST",
  transitionDuration: "TRANS DUR",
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
      chip.textContent = desk.isHeld ? [desk.isSource ? "SOURCE" : "TIMELINE", WHEEL_NAMES[desk.deck.wheel], battery].filter(Boolean).join(" · ") : "";
      chip.classList.toggle("speed-editor--low", desk.isHeld && isLow(show.state.live.speedEditor.input));
    };
    const take = () => desk.take();
    document.addEventListener("pointerdown", take, true);
    document.addEventListener("keydown", take, true);
    const timers = [setInterval(() => desk.sayStillHere(), STILL_HERE_MS), setInterval(() => desk.shuttle(SHUTTLE_MS / 1000), SHUTTLE_MS)];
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

/** The Speed Editor as this page has it: who has it, what was pressed since, its wheel, its lights. */
class SpeedEditorDesk {
  readonly #show: Show;
  readonly #actions: Actions;
  /** This page's name for the show: made up once. */
  readonly #page = Math.random().toString(36).slice(2, 12);
  #deck: Deck = START;
  #seen: SpeedEditorInput | null = null;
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
    if (this.#seen && page === this.#page && facts?.isOpen) this.#take(changes(this.#seen, input), input.jog, facts);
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

  /** While shuttling the playhead goes on by itself; `seconds` passed. */
  shuttle(seconds: number): void {
    const speed = shuttleSpeed(this.#deck, this.#seen?.jog ?? 0);
    const facts = this.#facts();
    if (speed && facts?.isOpen && this.isHeld) this.#run([{ action: "timeline.seekBy", args: [speed * seconds] }]);
  }

  #take({ pressed, steps }: ReturnType<typeof changes>, jog: number, facts: EditingFacts): void {
    for (const key of pressed) this.#press(key, jog);
    if (!steps) return;
    // (a key pressed meanwhile may have changed the mode)
    const next = turn(this.#deck, steps, (pressed.length ? this.#facts() : facts)?.source ? "source" : "timeline");
    this.#deck = next.deck;
    this.#run(next.run);
  }

  #press(key: SpeedEditorKey, jog: number): void {
    const next = press(this.#deck, key, jog);
    this.#deck = next.deck;
    this.#run(next.run);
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
    const said = JSON.stringify(keys);
    if (!take && said === this.#lit) return;
    this.#lit = said;
    this.#show.send({ do: "speedEditorLights", page: this.#page, lights: keys, take });
  }

}
