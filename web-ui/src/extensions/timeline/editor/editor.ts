import type { Clip, Ease, Keyframe, TrackTarget } from "../../../generated/index.ts";
import { Disposable } from "../../../core/disposable/disposable.ts";
import type { Show } from "../../../core/show/show.ts";
import type { Magnet } from "../model/dragging/magnet.ts";
import { withChangedClip } from "../model/dragging/keyframe-drag.ts";
import { split, withoutClip } from "../model/tracks/placing.ts";
import { clipAt, findClip, trackTargets } from "../model/tracks/tracks.ts";
import { keyframeAt, withEase, withoutKeyframe } from "../model/values/keyframes.ts";
import { EditingSession, type SessionPorts } from "./editing-session.ts";
import { Player } from "./player.ts";
import { ViewState } from "./view-state.ts";

/** An edge this close (px) attracts. */
const SNAPS_PX = 9;
/** Whole seconds attract where they are at least this far apart (px). */
const SECONDS_FROM_PX = 14;

/** The editor of the timelines: what is open and selected, and what a key or a button does with it. The views draw it. */
export class Editor {
  readonly show: Show;
  readonly view = new ViewState();
  readonly player: Player;
  readonly session: EditingSession;

  constructor(show: Show, ports: SessionPorts) {
    this.show = show;
    this.player = new Player(show);
    this.session = new EditingSession(show, ports);
  }

  /** After what is open or selected, or what is in the timeline, changed. */
  onDidChange(listener: () => void): Disposable {
    return Disposable.from(this.view.onDidChange(listener), this.session.onDidChange(listener));
  }

  /** The playhead of the open timeline (seconds). */
  get playhead(): number {
    return this.player.positionOf(this.view.now.scene);
  }

  get targets(): TrackTarget[] {
    return trackTargets(this.show.state.live.mes, this.session.timeline);
  }

  /** The selected clip and its track. */
  get selected(): { clip: Clip; target: TrackTarget } | null {
    const { timeline } = this.session;
    return timeline && findClip(timeline, this.view.now.clip);
  }

  get selectedKeyframe(): Keyframe | undefined {
    const { keyframe } = this.view.now;
    const { selected } = this;
    return keyframe && selected ? keyframeAt(selected.clip, keyframe.name, keyframe.at) : undefined;
  }

  /** What attracts a dragged edge at this scale. */
  get magnet(): Magnet {
    const { snaps, pixelsPerSecond } = this.view.now;
    return { reach: snaps ? SNAPS_PX / pixelsPerSecond : 0, playhead: this.playhead, seconds: pixelsPerSecond >= SECONDS_FROM_PX };
  }

  playOrStop(): void {
    const { scene } = this.view.now;
    if (scene) this.player.playOrStop(scene);
  }

  seek(at: number): void {
    const { scene } = this.view.now;
    if (scene) this.player.seek(scene, at);
  }

  /** To the next whole second (`by` 1) or the one before (-1). */
  step(by: 1 | -1): void {
    const at = this.playhead;
    this.seek(by > 0 ? Math.floor(at + 0.02) + 1 : Math.ceil(at - 0.02) - 1);
  }

  /** On the preview of the MEs it has clips for (the show puts it on all of them). It goes on air on the live screen. */
  cue(): void {
    const { scene } = this.view.now;
    if (!scene) return;
    const { activeMe } = this.show.state.show;
    const { mes } = this.show.state.live;
    const plays = (name: string) => this.session.timeline?.tracks.some(({ target, clips }) => target.me === name && clips.length);
    const me = plays(mes[activeMe].name) ? activeMe : Math.max(0, mes.findIndex(({ name }) => plays(name)));
    this.show.send({ me, do: "cue", scene });
  }

  /** The selected clip in two at the playhead; without one, all that are there. */
  split(): void {
    const { selected, playhead, targets } = this;
    this.session.change((now) => {
      const clips = selected ? [selected.clip] : targets.flatMap((target) => clipAt(now, target, playhead) ?? []);
      return clips.reduce((next, clip) => split(next, clip.id, playhead), now);
    });
  }

  /** The selected keyframe goes; without one, the selected clip. */
  remove(): void {
    const { clip: id, keyframe } = this.view.now;
    if (id === null || !this.selected || !this.session.isEditable) return;
    if (this.selectedKeyframe && keyframe) this.session.change((now) => withChangedClip(now, id, (clip) => withoutKeyframe(clip, keyframe.name, keyframe.at)));
    else this.session.change((now) => withoutClip(now, id));
    this.view.select(keyframe ? id : null);
  }

  /** Another way from the selected keyframe to the next one. */
  ease(ease: Ease): void {
    const { clip: id, keyframe } = this.view.now;
    if (id !== null && keyframe) this.session.change((now) => withChangedClip(now, id, (clip) => withEase(clip, keyframe.name, keyframe.at, ease)));
  }

  /** Nothing is selected: first no keyframe, then no clip. */
  deselect(): void {
    this.view.select(this.view.now.keyframe ? this.view.now.clip : null);
  }

  toggleSnaps(): void {
    this.view.change({ snaps: !this.view.now.snaps });
  }

  toggleLanes(): void {
    this.view.change({ showsLanes: !this.view.now.showsLanes, keyframe: null });
  }
}
