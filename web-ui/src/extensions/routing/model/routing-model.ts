import { EventEmitter } from "../../../core/event-emitter/event-emitter.ts";
import { sameJson } from "../../../core/json/json.ts";
import type { Outputs, Reply, RoutingReply, RoutingRequest } from "../../../generated/index.ts";
import { titleOf } from "./outputs/names.ts";
import { outputKey, type OutputRoute, type Source } from "./outputs/output.ts";
import { changesOf } from "./plan/changes.ts";
import { addOutput, changeOutput, findOutput, from, removeOutput, whyNot, withFrameRate, type Plan } from "./plan/plan.ts";
import { appliedPlan, followWindows } from "./plan/windows.ts";
import { TrimSender } from "./trim-sender.ts";

/** How the show is asked and told; a promise fails when it is not reachable. */
export interface RoutingServer {
  load(): Promise<Outputs>;
  send(request: RoutingRequest): Promise<RoutingReply>;
  /** Tries the failed outputs now. */
  retry(): Promise<Reply>;
}

/** The routing before a change, to go back to. */
interface UndoStep {
  readonly plan: Plan;
  /** what the change was, in words */
  readonly what: string;
}

const NOTHING: Plan = { routes: [], frameRate: 0 };
const MOST_STEPS = 50;
/** How long failed outputs get to open before they are looked at (ms). */
const RETRY_MS = 1500;
export const NOT_REACHABLE = "switcher not reachable";

/**
 * The routing: as the show has it (`applied`) and as it is edited here (`draft`). An edit goes to the show at once, one at
 * a time; what is edited meanwhile goes after it. A refused one is taken back.
 */
export class RoutingModel {
  readonly #server: RoutingServer;
  readonly #changed = new EventEmitter<void>();
  readonly #trims = new TrimSender(() => void this.#sendTrims());
  #info: Outputs | null = null;
  #applied = NOTHING;
  #draft = NOTHING;
  #undo: readonly UndoStep[] = [];
  #selected: string | null = null;
  #said = "";
  #retrying = false;
  /** what the change to be sent next takes back; null: it is a new one */
  #undoing: string | null = null;
  #sending: Promise<void> | null = null;
  /** changes sent so far: an answer from before the last one is old */
  #sends = 0;
  /** the output whose brightness is dragged: the drag is one step to undo */
  #dragged: string | null = null;

  constructor(server: RoutingServer) {
    this.#server = server;
  }

  readonly onDidChange = this.#changed.event;

  /** What the show said last; null until it answered. */
  get info(): Outputs | null {
    return this.#info;
  }
  get applied(): Plan {
    return this.#applied;
  }
  get draft(): Plan {
    return this.#draft;
  }
  get isSending(): boolean {
    return this.#sending !== null;
  }
  get isRetrying(): boolean {
    return this.#retrying;
  }
  /** The output (its key) that the next source tapped goes to. */
  get selected(): string | null {
    return this.#selected;
  }
  get undoSteps(): number {
    return this.#undo.length;
  }
  /** The routing that undo goes back to. */
  get undoPlan(): Plan | null {
    return this.#undo.at(-1)?.plan ?? null;
  }

  /** What to do next, what was said, or what the last change was. */
  get message(): string {
    if (this.#said || !this.#info) return this.#said;
    const selected = findOutput(this.#draft, this.#selected);
    if (selected) return `now tap the feed for ${titleOf(selected, this.#info).name}`;
    const last = this.#undo.at(-1);
    if (last) return last.what;
    return this.#info.saves ? "every change is live at once and saved in show.json" : "every change is live at once (no show.json: until the switcher quits)";
  }

  /** Says `text` until the next edit. */
  say(text: string): void {
    if (text === this.#said) return;
    this.#said = text;
    this.#changed.fire();
  }

  /** Takes the routing from the show (again), and forgets what could be undone. */
  async load(): Promise<void> {
    await this.#sending;
    const sends = this.#sends;
    const now = await this.#server.load().catch(() => null);
    if (!now) return this.say(NOT_REACHABLE);
    if (this.#isOld(sends)) return this.load();
    this.#info = now;
    this.#applied = this.#draft = appliedPlan(now);
    this.#undo = [];
    this.#selected = this.#undoing = null;
    this.#said = "";
    this.#changed.fire();
  }

  /** Looks at what changes by itself: outputs that are down, windows opened at the computer, displays, devices. */
  async refresh(): Promise<void> {
    if (!this.#info) return this.load();
    if (this.#sending) return;
    const sends = this.#sends;
    const now = await this.#server.load().catch(() => null);
    if (!now || this.#isOld(sends)) return;
    // (the MEs were started again, perhaps from another device)
    if (now.run !== this.#info.run) return this.load();
    const windows = followWindows(this.#applied, this.#draft, now);
    const isSame = windows.applied === this.#applied && windows.draft === this.#draft && sameJson(now, this.#info);
    this.#info = now;
    this.#applied = windows.applied;
    this.#draft = windows.draft;
    if (!isSame) this.#changed.fire();
  }

  /** Why an output is down; undefined: it is not. */
  errorOf(key: string): string | undefined {
    return this.#info?.down.find(({ output }) => outputKey(output) === key)?.error;
  }

  async retry(): Promise<void> {
    this.#retrying = true;
    this.say("trying…");
    const answer = await this.#server.retry().catch(() => ({ ok: false, error: NOT_REACHABLE }));
    if (answer.ok) await new Promise((done) => setTimeout(done, RETRY_MS));
    this.#retrying = false;
    this.#said = answer.ok ? "" : `not tried: ${answer.error}`;
    this.#changed.fire();
    await this.refresh();
  }

  /** Chooses the output that the next source goes to; the chosen one again: none. */
  toggleSelected(key: string): void {
    this.#edit(this.#draft, this.#selected === key ? null : key);
  }

  /** The chosen output shows `source`. */
  routeTo(source: Source): void {
    const output = findOutput(this.#draft, this.#selected);
    if (!output) return this.say("first tap an output (or its “route” button), then the feed");
    const refused = whyNot(this.#draft, output, source);
    if (refused) this.say(refused);
    else this.#edit(changeOutput(this.#draft, outputKey(output), from(source)));
  }

  /** A new output: on, fading with FTB, and chosen. */
  add(sink: Pick<OutputRoute, "window" | "display" | "decklink" | "syphon">, source: Source): void {
    const route: OutputRoute = { ...sink, ...from(source), ftb: true, open: true };
    this.#edit(addOutput(this.#draft, route), outputKey(route));
  }

  remove(key: string): void {
    this.#edit(removeOutput(this.#draft, key));
  }

  /** On or off; its settings stay. */
  switch(key: string, open: boolean): void {
    this.#edit(changeOutput(this.#draft, key, { open }));
  }

  change(key: string, settings: Pick<OutputRoute, "display" | "decklink" | "ftb" | "name">): void {
    this.#edit(changeOutput(this.#draft, key, settings), this.#selected);
  }

  setFrameRate(rate: number): void {
    if (this.#info) this.#edit(withFrameRate(this.#draft, rate, this.#info));
  }

  /** Back to the routing before the last change. */
  undo(): void {
    const step = this.#undo.at(-1);
    if (!step) return;
    this.#undo = this.#undo.slice(0, -1);
    this.#undoing = step.what;
    this.#edit(step.plan);
  }

  /** What this output showed before the last change (undo goes back to it), if that is something else. */
  before(route: OutputRoute): OutputRoute | null {
    const was = this.undoPlan && findOutput(this.undoPlan, outputKey(route));
    if (!was?.open) return null;
    return !route.open || was.me !== route.me || was.feed !== route.feed ? was : null;
  }

  /** An output's brightness while it is dragged, in effect at once. */
  trim(key: string, trim: number): void {
    const route = findOutput(this.#applied, key);
    const isFirst = this.#dragged !== key;
    if (isFirst && route && this.#info) this.#remember({ plan: this.#applied, what: `${titleOf(route, this.#info).name}: brightness` });
    this.#dragged = key;
    this.#draft = changeOutput(this.#draft, key, { trim });
    this.#applied = changeOutput(this.#applied, key, { trim });
    this.#trims.soon();
    if (isFirst) this.#changed.fire();
  }

  /** Let go: the next drag is another step to undo. */
  endTrim(): void {
    this.#dragged = null;
    this.#trims.now();
  }

  /** Whether something was sent since there were `sends`, or is on its way. */
  #isOld(sends: number): boolean {
    return this.#sending !== null || sends !== this.#sends;
  }

  #edit(draft: Plan, selected: string | null = null): void {
    this.#draft = draft;
    this.#selected = selected;
    this.#said = "";
    this.#sendChanges();
    this.#changed.fire();
  }

  #sendChanges(): void {
    if (this.#sending || !this.#info) return;
    const changes = changesOf(this.#applied, this.#draft, this.#info);
    if (changes.length) this.#sending = this.#send(changes.join(" · "));
    // (an undo that changes nothing: the next change is a new one)
    else this.#undoing = null;
  }

  async #send(what: string): Promise<void> {
    const before = this.#applied;
    const next = this.#draft;
    const undoing = this.#undoing;
    this.#undoing = null;
    const frameRate = next.frameRate === before.frameRate ? {} : { frameRate: next.frameRate };
    const answer = await this.#deliver({ routes: [...next.routes], ...frameRate });
    if (answer.ok || answer.partly) {
      this.#applied = next;
      if (undoing === null) this.#remember({ plan: before, what });
      this.#sayDone(undoing === null ? what : `undone: ${undoing}`, answer);
    } else {
      this.#draft = before;
      this.#selected = null;
      this.#said = `not changed: ${answer.error}`;
    }
    this.#sending = null;
    this.#sends++;
    this.#sendChanges();
    this.#changed.fire();
  }

  #sayDone(what: string, answer: RoutingReply): void {
    if (!answer.ok) this.#said = `${what} · in part: ${answer.error}`;
    // (an output chosen meanwhile: what to do next is said instead)
    else if (this.#selected === null) this.#said = what;
  }

  async #sendTrims(): Promise<void> {
    const answer = await this.#deliver({ routes: [...this.#applied.routes], trim: true });
    if (!answer.ok) this.say(`brightness not applied: ${answer.error}`);
  }

  #deliver(request: RoutingRequest): Promise<RoutingReply> {
    return this.#server.send(request).catch(() => ({ ok: false, error: NOT_REACHABLE }));
  }

  #remember(step: UndoStep): void {
    this.#undo = [...this.#undo, step].slice(-MOST_STEPS);
  }
}
