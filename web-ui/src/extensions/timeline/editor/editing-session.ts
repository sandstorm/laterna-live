import type { Timeline, TimelineContent, TimelineEdit, TimelineState } from "../../../generated/index.ts";
import { EventEmitter } from "../../../core/event-emitter/event-emitter.ts";
import { sameJson } from "../../../core/json/json.ts";
import type { Show } from "../../../core/show/show.ts";
import { withFittingDissolves } from "../model/tracks/dissolves.ts";
import { applied, edits, takingBack } from "../model/tracks/edits.ts";
import { isRight } from "../model/tracks/tracks.ts";
import { History } from "./history.ts";

/** Without a change here for this long (ms) what the show has counts: an edit is there and back by then. */
const SETTLED_MS = 600;

/** What the session needs of the page. */
export interface SessionPorts {
  /** What is in the timeline of `scene` now. */
  fetchContent(scene: string): Promise<TimelineContent>;
  nextFrame(run: () => void): void;
  /** Tells the operator why something did not happen. */
  say(message: string): void;
}

/** Makes one timeline of another; both stay as they are. The same each time it is called (a new clip has its number before). */
export type Change = (before: Timeline) => Timeline;

/** A change that goes on for a while (a drag, a fader in hand), and is one step to undo. */
export interface Gesture {
  /** The timeline is what `change` makes of the one before the gesture, from now on. It says where things go, not by how much:
   *  when others changed the timeline meanwhile it is done again on that. */
  update(change: Change): void;
  /** It is over; `keep` false: as if it had not been. */
  end(keep?: boolean): void;
}

/** The gesture under way. */
interface Running {
  before: Timeline;
  change: Change;
  /** What the show was told of it. */
  readonly sent: TimelineEdit[];
  /** It ended while the show was asked what it has. */
  isOver: boolean;
}

/**
 * The open timeline: what is in it, fetched when the show has another version, changed here at once and told to the show edit by
 * edit. The show takes a list of edits whole or not at all; what it does not take is done again on what it has.
 */
export class EditingSession {
  readonly #show: Show;
  readonly #ports: SessionPorts;
  readonly #changed = new EventEmitter<void>();
  #scene: string | null = null;
  #content: TimelineContent | null = null;
  #history = new History();
  #running: Running | null = null;
  /** As the show was last told. */
  #told: Timeline | null = null;
  #lastSent: TimelineEdit[] = [];
  /** The show did not take these: they are not sent again while the gesture stands still. */
  #refusedEdits: TimelineEdit[] | null = null;
  /** The show's count of refused lists, as far as it was looked into. */
  #refused = 0;
  /** Changed since the content was fetched. */
  #isChanged = false;
  #changedAt = -Infinity;
  #isFetching = false;
  #isRefused = false;
  #isTellingSoon = false;
  #later: ReturnType<typeof setTimeout> | undefined;

  constructor(show: Show, ports: SessionPorts) {
    this.#show = show;
    this.#ports = ports;
  }

  /** After what is in the timeline, or what can be done with it, changed. */
  readonly onDidChange = this.#changed.event;

  /** What is in it (null: not here yet, or none is open). */
  get timeline(): Timeline | null {
    return this.#content?.timeline ?? null;
  }

  /** Where it is, and whether it can be changed. */
  get state(): TimelineState | undefined {
    return this.#show.state.timelines.find((timeline) => timeline.scene === this.#scene);
  }

  get isEditable(): boolean {
    const { state } = this;
    return !!state && !state.locked && !state.error && this.#content !== null;
  }

  get canUndo(): boolean {
    return this.isEditable && this.#history.canUndo;
  }

  get canRedo(): boolean {
    return this.isEditable && this.#history.canRedo;
  }

  /** Follows the timeline of `scene` from now on (with every state: it is fetched when the show has another version). */
  follow(scene: string | null): void {
    if (scene !== this.#scene) this.#open(scene);
    const { state } = this;
    if (!state || this.#isFetching) return;
    if (this.#content && state.refused !== this.#refused) void this.#redo(state);
    else if (!this.#content || this.#isOutdated(state)) void this.#load(state);
  }

  /** Begins a gesture; one still under way ends. null: the timeline cannot be changed now. */
  begin(): Gesture | null {
    this.#end(this.#running, true);
    const before = this.timeline;
    if (!before || !this.isEditable || this.#running) {
      if (this.state?.locked) this.#ports.say("locked: it is on air");
      return null;
    }
    const running: Running = { before, change: (now) => now, sent: [], isOver: false };
    this.#running = running;
    return { update: (change) => this.#update(running, change), end: (keep = true) => this.#end(running, keep) };
  }

  /** Changes the timeline, as one step to undo. */
  change(change: Change): void {
    const gesture = this.begin();
    gesture?.update(change);
    gesture?.end();
  }

  undo(): void {
    this.#step(() => this.#history.undo());
  }

  redo(): void {
    this.#step(() => this.#history.redo());
  }

  #open(scene: string | null): void {
    this.#end(this.#running, true);
    this.#scene = scene;
    this.#content = this.#told = this.#running = null;
    this.#history = new History();
    this.#isChanged = false;
    this.#changed.fire();
  }

  #isOutdated(state: TimelineState): boolean {
    const isSettled = performance.now() - this.#changedAt > SETTLED_MS;
    return !this.#running && isSettled && this.#content?.revision !== state.revision;
  }

  #update(running: Running, change: Change): void {
    if (this.#running !== running || running.isOver) return;
    // (a clip moved away from an edit takes its dissolve along, one made shorter shortens it)
    running.change = (before) => withFittingDissolves(change(before));
    this.#put(running.change(running.before));
    this.#tellSoon();
  }

  #end(running: Running | null, keep: boolean): void {
    if (!running || this.#running !== running || running.isOver) return;
    if (!keep) running.change = (before) => before;
    running.isOver = true;
    if (this.#isRefused) return;
    const after = running.change(running.before);
    this.#running = null;
    this.#history.add(running.before, after);
    if (after !== this.timeline) this.#put(after);
    this.#tell();
  }

  #step(take: () => readonly TimelineEdit[] | null): void {
    const now = this.timeline;
    if (!now || this.#running || !this.isEditable) return;
    const list = take();
    if (!list) return;
    const next = applied(now, list);
    if (!isRight(next)) return this.#ports.say("not possible any more: something else is there now");
    this.#put(next);
    this.#tell();
  }

  /** Shows `timeline` from now on. */
  #put(timeline: Timeline): void {
    this.#content = { ...this.#content!, timeline };
    this.#isChanged = true;
    this.#changedAt = performance.now();
    this.#followLater();
    this.#changed.fire();
  }

  #tellSoon(): void {
    if (this.#isTellingSoon) return;
    this.#isTellingSoon = true;
    this.#ports.nextFrame(() => {
      this.#isTellingSoon = false;
      this.#tell();
    });
  }

  /** Tells the show what is different from what it was last told. */
  #tell(): void {
    if (!this.#content || !this.#told || this.#isRefused) return;
    const list = edits(this.#told, this.#content.timeline);
    if (!list.length || (this.#running && sameJson(list, this.#refusedEdits))) return;
    this.#told = this.#content.timeline;
    this.#lastSent = list;
    this.#running?.sent.push(...list);
    this.#show.send({ timeline: this.#content.scene, do: "edit", edits: list });
  }

  /** Looks again after a while (with no state in between nothing else would). */
  #followLater(): void {
    clearTimeout(this.#later);
    this.#later = setTimeout(() => this.follow(this.#scene), SETTLED_MS + 20);
  }

  async #load(state: TimelineState): Promise<void> {
    const from = performance.now();
    const content = await this.#fetch(state.scene);
    // (changed here meanwhile: this one is older than that)
    if (!content || this.#running || this.#changedAt >= from) return;
    if (!this.#content) this.#refused = state.refused;
    this.#take(content);
    this.#changed.fire();
  }

  /** The show refused a list of edits: what is in hand is done again on what it has; anything else is dropped. */
  async #redo(state: TimelineState): Promise<void> {
    this.#isRefused = true;
    const content = await this.#fetch(state.scene);
    this.#isRefused = false;
    if (!content) return;
    this.#refused = state.refused;
    const { timeline: lost } = this;
    const [wasChanged, running] = [this.#isChanged, this.#running];
    this.#refusedEdits = this.#lastSent;
    this.#take(content);
    if (running && this.isEditable) this.#goOn(running);
    else this.#drop(wasChanged && !!lost && edits(content.timeline, lost).length > 0);
  }

  /** The gesture goes on from what the show has: without what the gesture itself had changed there already, if that is
   *  possible. */
  #goOn(running: Running): void {
    const fresh = this.timeline!;
    const without = applied(fresh, takingBack(running.before, running.sent));
    running.before = isRight(running.change(without)) ? without : fresh;
    this.#put(running.change(running.before));
    if (!running.isOver) return this.#tellSoon();
    running.isOver = false;
    this.#end(running, true);
  }

  /** Shows what the show has; `isLost`: something that was done here is not in there. */
  #drop(isLost: boolean): void {
    this.#running = null;
    if (isLost) {
      this.#history.settle(this.timeline!);
      this.#ports.say(this.state?.locked ? "not changed: it is on air and locked" : "not changed: the timeline is another one by now");
    }
    this.#changed.fire();
  }

  #take(content: TimelineContent): void {
    this.#content = content;
    this.#told = content.timeline;
    this.#isChanged = false;
  }

  /** What is in the timeline (null: the connection is down, or another one is open by now; it is asked for again later). */
  async #fetch(scene: string): Promise<TimelineContent | null> {
    this.#isFetching = true;
    try {
      const content = await this.#ports.fetchContent(scene);
      return content.timeline && scene === this.#scene ? content : null;
    } catch {
      return null;
    } finally {
      this.#isFetching = false;
      this.#followLater();
    }
  }
}
