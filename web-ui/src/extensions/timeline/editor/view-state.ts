import { EventEmitter } from "../../../core/event-emitter/event-emitter.ts";
import { keep, kept } from "../../../hosts/device-storage/device-storage.ts";

/** A keyframe of the selected clip: the value's name, and when it is (seconds after the clip's start). */
export interface SelectedKeyframe {
  readonly name: string;
  readonly at: number;
}

/** What this page alone knows of the screen: nobody else sees it, and undo does not touch it. */
export interface View {
  /** The timeline that is open (its scene; kept on this device). */
  readonly scene: string | null;
  /** The number of the selected clip. */
  readonly clip: number | null;
  /** The number of the selected song: a clip or a song is selected, not both. */
  readonly song: number | null;
  readonly keyframe: SelectedKeyframe | null;
  /** The selected dissolve: the number of the clip after its edit. A clip, a song or a dissolve is selected, one at a time. */
  readonly dissolve: number | null;
  /** The selected clip's keyframes are open as lanes under its track. */
  readonly showsLanes: boolean;
  /** The tracks' scale. */
  readonly pixelsPerSecond: number;
  /** The songs stay as they are while the clips are worked on (kept on this device). */
  readonly locksSongs: boolean;
  /** Edges attract what is dragged. */
  readonly snaps: boolean;
}

const KEPT = "cn-timeline";
const KEPT_LOCK = "cn-timeline-songs-locked";

export class ViewState {
  readonly #changed = new EventEmitter<void>();
  #now: View = { scene: kept(KEPT), clip: null, song: null, keyframe: null, dissolve: null, showsLanes: false, pixelsPerSecond: 20, locksSongs: kept(KEPT_LOCK) !== null, snaps: true };

  readonly onDidChange = this.#changed.event;

  get now(): View {
    return this.#now;
  }

  change(change: Partial<View>): void {
    const names = Object.keys(change) as (keyof View)[];
    if (names.every((name) => change[name] === this.#now[name])) return;
    this.#now = { ...this.#now, ...change };
    this.#changed.fire();
  }

  /** Opens the timeline of `scene`; `forGood`: also the next time the page is opened. */
  open(scene: string | null, forGood: boolean): void {
    if (forGood) keep(KEPT, scene);
    if (scene !== this.#now.scene) this.change({ scene, clip: null, song: null, keyframe: null, dissolve: null });
  }

  lockSongs(locksSongs: boolean): void {
    keep(KEPT_LOCK, locksSongs ? "yes" : null);
    this.change({ locksSongs });
  }

  /** Selects the clip `id` (null: nothing is selected). */
  select(id: number | null): void {
    this.change({ clip: id, song: null, keyframe: null, dissolve: null });
  }

  selectSong(id: number): void {
    this.change({ clip: null, song: id, keyframe: null, dissolve: null });
  }

  /** Selects the dissolve into the clip `id` (null: nothing is selected). */
  selectDissolve(id: number | null): void {
    this.change({ clip: null, song: null, keyframe: null, dissolve: id });
  }
}
