import { EventEmitter } from "../../../core/event-emitter/event-emitter.ts";
import { sameJson } from "../../../core/json/json.ts";
import type { MeEdit, NewRouting, Outputs, OutputWindow, Reply, RouteAnswer, RouteRequest, Section } from "../../../generated/index.ts";
import { titleOf } from "./outputs/names.ts";
import { outputKey, type OutputRoute, type Source } from "./outputs/output.ts";
import { changesOf } from "./plan/changes.ts";
import { appliedPlan, asApplied, followShow } from "./plan/applied.ts";
import { addMe, changeMe, removeMe } from "./plan/mes.ts";
import { addOutput, changeOutput, findOutput, freeWindowId, from, removeOutput, reorderOutputs, withFrameRate, type Plan } from "./plan/plan.ts";
import { addSurface, changeSurface, findSurface, freeSurfaceId, freeSurfaceName, isPictureWaiting, putOnSource, putOnSurface, removeSurface, surfaceOfKey, type SurfaceInput } from "./plan/surfaces.ts";
import { AdjustmentSender } from "./adjustment-sender.ts";

/** How the show is asked and told; a promise fails when it is not reachable. */
export interface RoutingServer {
  load(): Promise<Outputs>;
  send(request: RouteRequest): Promise<RouteAnswer>;
  /** Tries the failed outputs now. */
  retry(): Promise<Reply>;
}

/** The routing as it was edited before a change, to go back to. */
interface UndoStep {
  readonly plan: Plan;
  /** what the change was, in words */
  readonly what: string;
}

/** What was edited, and how to go back. */
interface Edits {
  readonly draft: Plan;
  readonly undo: readonly UndoStep[];
}

const NOTHING: Plan = { mes: [], surfaces: [], routes: [], frameRate: 0 };
const MOST_STEPS = 50;
/** How long failed outputs get to open before they are looked at (ms). */
const RETRY_MS = 1500;
export const NOT_REACHABLE = "switcher not reachable";
export const LOADED_AGAIN = "changed on another device: loaded again";

/**
 * The routing: as the show has it (`applied`) and as it is edited here (`draft`). An edit goes to the show at once, one at a time;
 * what is edited meanwhile goes after it, a refused one is taken back. One that the show or an ME has to start again for (the show
 * says so) waits for `apply` or `discard`, and with it all that is edited after it.
 */
export class RoutingModel {
  readonly #server: RoutingServer;
  readonly #changed = new EventEmitter<void>();
  readonly #adjustments = new AdjustmentSender(() => void this.#sendAdjustments());
  #info: Outputs | null = null;
  #applied = NOTHING;
  #draft = NOTHING;
  #undo: readonly UndoStep[] = [];
  #selected: string | null = null;
  #said = "";
  /** the last change was an undo: what it says */
  #undone: string | null = null;
  #retrying = false;
  /** the edits up to which the show has said yes: a refusal goes back to them */
  #accepted: Edits = { draft: NOTHING, undo: [] };
  #sending: Promise<void> | null = null;
  /** changes sent so far: an answer from before the last one is old */
  #sends = 0;
  /** the show would have to start again for the draft: it waits for `apply` */
  #waits = false;
  /** the output whose brightness or section is dragged: the drag is one step to undo */
  #dragged: string | null = null;
  /** what is dragged waits for `apply`: a section of a picture that waits */
  #dragWaits = false;
  /** which routing `applied` is, as the show counts them: a change edited from an older one is refused */
  #revision: number | undefined;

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
  /** The output or surface (its key, `surfaceKey`) that the next source tapped goes to. */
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

  /** What waits for `apply`, in words. */
  get waiting(): string[] {
    return this.#waits ? this.#changes : [];
  }

  /** What to do next, what was said, or what the last change was. */
  get message(): string {
    if (this.#said || !this.#info) return this.#said;
    const selected = findOutput(this.#draft, this.#selected);
    if (selected) return `now tap a feed or a surface for ${titleOf(selected, this.#info).name}`;
    const surface = findSurface(this.#draft, surfaceOfKey(this.#selected));
    if (surface) return `now tap the feed for “${surface.name}”`;
    const last = this.#undo.at(-1);
    // (what waits is said beside Apply)
    if (last) return this.waiting.length ? "" : last.what;
    return this.#info.saves ? "" : "no show.json: changes last until the switcher quits";
  }

  /** Says `text` until the next edit. */
  say(text: string): void {
    if (text === this.#said) return;
    this.#said = text;
    this.#changed.fire();
  }

  /** Draws again what someone typed or chose, but that is not to be. */
  redraw(): void {
    this.#changed.fire();
  }

  /** Takes the routing from the show (again), and forgets what could be undone. */
  async load(): Promise<void> {
    await this.#nothingOnItsWay();
    const sends = this.#sends;
    const now = await this.#server.load().catch(() => null);
    if (!now) return this.say(NOT_REACHABLE);
    if (this.#isOld(sends)) return this.load();
    this.#info = now;
    this.#revision = now.revision;
    this.#applied = this.#draft = appliedPlan(now);
    this.#undo = [];
    this.#waits = false;
    this.#acceptAll();
    this.#selected = null;
    this.#said = "";
    this.#changed.fire();
  }

  /** Looks at what changes by itself: outputs that are down, windows opened at the computer, another device's changes, displays,
   *  devices. */
  async refresh(): Promise<void> {
    if (!this.#info) return this.load();
    if (this.#sending || this.#dragged !== null) return;
    const sends = this.#sends;
    const now = await this.#server.load().catch(() => null);
    if (!now || this.#isOld(sends)) return;
    // (the MEs were started again, perhaps from another device)
    if (now.run !== this.#info.run) return this.load();
    const isSame = sameJson(now, this.#info);
    this.#info = now;
    this.#follow(appliedPlan(now));
    this.#revision = now.revision;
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

  /** Chooses the output or surface (`surfaceKey`) that the next source goes to; the chosen one again: none. */
  toggleSelected(key: string): void {
    this.#edit(this.#draft, this.#selected === key ? null : key);
  }

  /** The chosen output shows `source`, off any surface; or the chosen surface takes it in, with all its outputs. */
  routeTo(source: Source): void {
    const surface = findSurface(this.#draft, surfaceOfKey(this.#selected));
    if (surface && !source.multiview) return this.#edit(changeSurface(this.#draft, surface.id, { me: source.me, feed: source.feed }));
    if (surface) return this.say("a surface shows an ME's feed");
    const output = findOutput(this.#draft, this.#selected);
    if (!output) return this.say("first tap “route” at an output or a surface, then the feed");
    this.#edit(putOnSource(this.#draft, outputKey(output), from(source)));
  }

  /** The chosen output goes onto the surface. */
  routeToSurface(id: number): void {
    const output = findOutput(this.#draft, this.#selected);
    if (output) this.#edit(putOnSurface(this.#draft, outputKey(output), id));
  }

  /** A new surface, on `input` at once. */
  addSurface(input: SurfaceInput): void {
    const id = freeSurfaceId([this.#applied, this.#draft]);
    this.#edit(addSurface(this.#draft, { id, name: freeSurfaceName(this.#draft), ...input }));
  }

  renameSurface(id: number, name: string): void {
    const surface = findSurface(this.#draft, id);
    if (surface && name && name !== surface.name) this.#edit(changeSurface(this.#draft, id, { name }));
    else this.redraw();
  }

  /** Its outputs stay on its feed, and show all of the picture. */
  removeSurface(id: number): void {
    this.#edit(removeSurface(this.#draft, id));
  }

  /** A new output: on, fading with FTB, and chosen. */
  add(sink: Pick<OutputRoute, "decklink" | "syphon" | "window">, source: Source): void {
    const route: OutputRoute = { ...sink, ...from(source), ftb: true, open: true };
    this.#edit(addOutput(this.#draft, route), outputKey(route));
  }

  /** A new window, on this display. */
  addWindow(window: Omit<OutputWindow, "id">, source: Source): void {
    this.add({ window: { id: freeWindowId([this.#applied, this.#draft]), ...window } }, source);
  }

  remove(key: string): void {
    this.#edit(removeOutput(this.#draft, key));
  }

  /** The outputs in the order of `keys`: all there are. */
  reorder(keys: readonly string[]): void {
    this.#edit(reorderOutputs(this.#draft, keys), this.#selected);
  }

  /** On or off; its settings stay. */
  switch(key: string, open: boolean): void {
    this.#edit(changeOutput(this.#draft, key, { open }));
  }

  change(key: string, settings: Pick<OutputRoute, "window" | "decklink" | "ftb" | "name">): void {
    this.#edit(changeOutput(this.#draft, key, settings), this.#selected);
  }

  /** These outputs show these sections of their ME's picture (null: all of it): one change. */
  setSections(sections: ReadonlyMap<string, Section | null>): void {
    this.#edit(withSections(this.#draft, sections));
  }

  addMe(me: MeEdit): void {
    this.#edit(addMe(this.#draft, me));
  }

  /** The ME called `name` has these settings. */
  changeMe(name: string, me: MeEdit): void {
    this.#edit(changeMe(this.#draft, name, me));
  }

  /** Its outputs go with it. */
  removeMe(name: string): void {
    this.#edit(removeMe(this.#draft, name));
  }

  setFrameRate(rate: number): void {
    if (this.#info) this.#edit(withFrameRate(this.#draft, rate, this.#info));
  }

  /** Back to the routing before the last change. */
  undo(): void {
    const step = this.#undo.at(-1);
    if (!step) return;
    this.#undo = this.#undo.slice(0, -1);
    this.#draft = step.plan;
    this.#selected = null;
    this.#said = this.#undone = `undone: ${step.what}`;
    this.#sendChanges();
    this.#changed.fire();
  }

  /** Asks the show what `plan` takes (`live`, `needsRestart`), or why it is refused; nothing changes. */
  check(plan: Plan): Promise<RouteAnswer> {
    // (from an older routing: that is found when it is sent)
    return this.#deliver({ do: "check", ...this.#routing(plan), revision: undefined });
  }

  /** Why the show would not take `me` for the ME called `name` (null: as a new one); null: it does. */
  async meError(name: string | null, me: MeEdit): Promise<string | null> {
    return errorOf(await this.check(name === null ? addMe(this.#draft, me) : changeMe(this.#draft, name, me))) ?? null;
  }

  /** What waits is applied, as one: the show starts again for it (the answer says so), or one ME. */
  async apply(): Promise<RouteAnswer> {
    await this.#nothingOnItsWay();
    const next = this.#draft;
    const hasOtherMes = !sameJson(next.mes, this.#applied.mes);
    const work = this.#deliver({ do: "applyWithRestart", ...this.#routing(next) });
    this.#sending = work.then(() => {});
    const answer = await work;
    this.#sending = null;
    this.#sends++;
    if (answer.is === "stale") return this.#loadAgain(answer);
    if (answer.is === "applied" || answer.is === "partly" || answer.is === "restarting") {
      if (answer.is !== "restarting") this.#revision = answer.revision;
      this.#applied = asApplied(next);
      // (what was edited meanwhile waits on)
      if (this.#draft === next) {
        this.#draft = this.#applied;
        this.#waits = false;
      }
      this.#acceptAll();
      // (undo knows the MEs as they were)
      if (hasOtherMes && answer.is !== "restarting") await this.load();
    }
    this.#said = howItWent(answer);
    this.#changed.fire();
    return answer;
  }

  /** What waits is not wanted any more. */
  discard(): void {
    this.#edit(this.#applied);
  }

  /** What this output showed before the last change (undo goes back to it), if that is something else. */
  before(route: OutputRoute): OutputRoute | null {
    const was = this.undoPlan && findOutput(this.undoPlan, outputKey(route));
    if (!was?.open) return null;
    return !route.open || was.me !== route.me || was.feed !== route.feed || was.surface !== route.surface ? was : null;
  }

  /** An output's brightness or section while it is dragged, in effect at once, whatever waits; a section
   *  only when the picture it is of does not wait. */
  adjust(key: string, change: Pick<OutputRoute, "trim"> | Pick<OutputRoute, "section">): void {
    const route = findOutput(this.#draft, key);
    const isFirst = this.#dragged !== key;
    if (isFirst && route && this.#info) this.#remember({ plan: this.#draft, what: `${titleOf(route, this.#info).name}: ${"section" in change ? "section" : "brightness"}` });
    this.#dragged = key;
    this.#draft = changeOutput(this.#draft, key, change);
    this.#dragWaits = "section" in change && isPictureWaiting(this.#applied, this.#draft, key);
    if (!this.#dragWaits) {
      this.#applied = changeOutput(this.#applied, key, change);
      this.#adjustments.soon();
    }
    // (a slider moves by itself)
    if (isFirst || "section" in change) this.#changed.fire();
  }

  /** Let go: the next drag is another step to undo. */
  endAdjust(): void {
    this.#dragged = null;
    this.#acceptAll();
    if (!this.#dragWaits) this.#adjustments.now();
  }

  /** What `draft` changes in the show, in words. */
  get #changes(): string[] {
    return this.#info ? changesOf(this.#applied, this.#draft, this.#info) : [];
  }

  /** Until no change is on its way (one that ends may send the next). */
  async #nothingOnItsWay(): Promise<void> {
    while (this.#sending) await this.#sending;
  }

  /** Whether something was sent since there were `sends`, or is on its way. */
  #isOld(sends: number): boolean {
    return this.#sending !== null || sends !== this.#sends;
  }

  #edit(draft: Plan, selected: string | null = null): void {
    const changes = this.#info ? changesOf(this.#draft, draft, this.#info) : [];
    if (changes.length) this.#remember({ plan: this.#draft, what: changes.join(" · ") });
    this.#draft = draft;
    this.#selected = selected;
    this.#said = "";
    this.#undone = null;
    this.#sendChanges();
    this.#changed.fire();
  }

  #sendChanges(): void {
    if (this.#sending || !this.#info) return;
    const changes = this.#changes;
    if (!changes.length) this.#waits = false;
    if (changes.length && !this.#waits) this.#sending = this.#send(this.#draft, changes.join(" · "));
    else this.#acceptAll();
  }

  async #send(next: Plan, what: string): Promise<void> {
    const edits: Edits = { draft: this.#draft, undo: this.#undo };
    const answer = await this.#deliver({ do: "apply", ...this.#routing(next) });
    if (answer.is === "stale") return void this.#loadAgain(answer);
    if (answer.is === "applied" || answer.is === "partly") {
      this.#revision = answer.revision;
      this.#applied = next;
      this.#accepted = edits;
      this.#sayDone(what, answer);
    } else if (answer.is === "needsRestart") {
      this.#accepted = edits;
      // (edited meanwhile: the show is asked again)
      this.#waits = this.#draft === next;
    } else {
      this.#draft = this.#accepted.draft;
      this.#undo = this.#accepted.undo;
      this.#selected = null;
      this.#said = `not changed: ${errorOf(answer)}`;
    }
    this.#sending = null;
    this.#sends++;
    this.#sendChanges();
    this.#changed.fire();
  }

  /** Another device changed the routing since: what is edited here is dropped, the show's is taken. */
  async #loadAgain(answer: RouteAnswer): Promise<RouteAnswer> {
    this.#sending = null;
    this.#sends++;
    await this.load();
    this.say(LOADED_AGAIN);
    return answer;
  }

  #sayDone(what: string, answer: RouteAnswer): void {
    if (answer.is === "partly") this.#said = `${what} · in part: ${answer.error}`;
    // (an output chosen meanwhile: what to do next is said instead)
    else if (this.#selected === null) this.#said = this.#undone ?? what;
  }

  #acceptAll(): void {
    this.#accepted = { draft: this.#draft, undo: this.#undo };
  }

  /** The show went to `now` by itself: what is edited here, and what undo goes back to, goes along. */
  #follow(now: Plan): void {
    const before = this.#applied;
    if (sameJson(before, now)) return;
    this.#draft = followShow(this.#draft, before, now);
    this.#undo = this.#undo.map((step) => ({ ...step, plan: followShow(step.plan, before, now) }));
    this.#applied = now;
    if (!this.#changes.length) this.#waits = false;
    this.#acceptAll();
  }

  async #sendAdjustments(): Promise<void> {
    this.#sends++;
    const answer = await this.#deliver({ do: "adjust", routes: [...this.#applied.routes] });
    const error = errorOf(answer);
    if (error !== undefined) this.say(`not applied: ${error}`);
  }

  #routing({ routes, surfaces, frameRate, mes }: Plan): NewRouting {
    const isSameRate = frameRate === this.#applied.frameRate;
    const revision = this.#revision === undefined ? {} : { revision: this.#revision };
    return { routes: [...routes], surfaces: [...surfaces], ...(isSameRate ? {} : { frameRate }), ...(sameJson(mes, this.#applied.mes) ? {} : { mes: [...mes] }), ...revision };
  }

  #deliver(request: RouteRequest): Promise<RouteAnswer> {
    return this.#server.send(request).catch(() => ({ is: "refused", error: NOT_REACHABLE }));
  }

  #remember(step: UndoStep): void {
    this.#undo = [...this.#undo, step].slice(-MOST_STEPS);
  }
}

/** Why it is not done, or only in part; undefined: nothing went wrong. */
function errorOf(answer: RouteAnswer): string | undefined {
  return "error" in answer ? answer.error : undefined;
}

function howItWent(answer: RouteAnswer): string {
  const error = errorOf(answer);
  return error === undefined ? "applied" : `${answer.is === "partly" ? "applied in part" : "not applied"}: ${error}`;
}

function withSections(plan: Plan, sections: ReadonlyMap<string, Section | null>): Plan {
  return [...sections].reduce((sofar, [key, section]) => changeOutput(sofar, key, { section: section ?? undefined }), plan);
}
