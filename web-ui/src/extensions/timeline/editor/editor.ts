import type { Clip, Ease, Keyframe, Song, SongFile, TrackTarget } from "../../../generated/index.ts";
import { Disposable } from "../../../core/disposable/disposable.ts";
import type { Show } from "../../../core/show/show.ts";
import type { Magnet } from "../model/dragging/magnet.ts";
import { withChangedClip } from "../model/dragging/keyframe-drag.ts";
import { nearestBeat } from "../model/songs/beats.ts";
import { findSong, songAt, splitSong, withoutSong } from "../model/songs/songs.ts";
import { split, withoutClip } from "../model/tracks/placing.ts";
import { clipAt, clipsOn, findClip, trackTargets } from "../model/tracks/tracks.ts";
import { endOf, ROUNDING } from "../model/tracks/room.ts";
import { cutNear, rippleDelete } from "../model/tracks/trims.ts";
import { withFittingDissolves } from "../model/tracks/dissolves.ts";
import { keyframeAt, withEase, withoutKeyframe } from "../model/values/keyframes.ts";
import { Peaks, type FetchPeaks } from "../../../core/peaks/peaks.ts";
import { EditingSession, type SessionPorts } from "./editing-session.ts";
import { Player, type Ask } from "./player.ts";
import { SourceDeck } from "./source-deck.ts";
import { Transitions } from "./transitions.ts";
import { WheelEdits } from "./wheel-edits.ts";
import { NO_MARKS, ViewState } from "./view-state.ts";

/** An edge this close (px) attracts. */
const SNAPS_PX = 9;
/** Whole seconds, or a song's beats, attract where they are at least this far apart (px). */
const SECONDS_FROM_PX = 14;

export interface EditorPorts extends SessionPorts {
  readonly fetchPeaks: FetchPeaks;
  /** asks before what interrupts the show */
  readonly ask: Ask;
}

/** The editor of the timelines: what is open and selected, and what a key or a button does with it. The views draw it. */
export class Editor {
  readonly show: Show;
  readonly view = new ViewState();
  readonly player: Player;
  readonly session: EditingSession;
  readonly peaks: Peaks;
  /** The dissolves between clips. */
  readonly transitions = new Transitions(this);
  /** Tells the operator something. */
  readonly say: (message: string) => void;
  /** Edits made by turning a wheel (the Speed Editor's). */
  readonly wheel = new WheelEdits(this);
  /** Source mode: a scene to put into the timeline. */
  readonly deck = new SourceDeck(this);

  constructor(show: Show, ports: EditorPorts) {
    this.show = show;
    this.say = (message) => ports.say(message);
    this.peaks = new Peaks(ports.fetchPeaks);
    this.player = new Player(show, ports.ask);
    this.session = new EditingSession(show, ports);
  }

  /** After what is open or selected, what is in the timeline, or a waveform changed. */
  onDidChange(listener: () => void): Disposable {
    return Disposable.from(this.view.onDidChange(listener), this.session.onDidChange(listener), this.peaks.onDidChange(listener));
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

  get selectedSong(): Song | undefined {
    const { timeline } = this.session;
    return timeline ? findSong(timeline, this.view.now.song) : undefined;
  }

  /** The track an edit without a selected clip is made on: the selected clip's, else the active ME's background. */
  get editTarget(): TrackTarget {
    return this.selected?.target ?? { me: this.show.activeMe.name };
  }

  /** The clip an edit by the wheel changes: the selected one, else the one at the playhead on `editTarget` (it is selected). `cut`:
   *  the clip that ends at the cut nearest the playhead (a roll moves that cut). null: there is none. */
  clipToEdit(what: "clip" | "cut"): number | null {
    const { timeline } = this.session;
    if (!timeline) return null;
    const target = this.editTarget;
    const cut = cutNear(timeline, target, this.playhead);
    const ending = cut && clipsOn(timeline, target).find((clip) => Math.abs(endOf(clip) - cut.at) <= ROUNDING);
    const clip = what === "cut" ? ending : (this.selected?.clip ?? clipAt(timeline, target, this.playhead));
    if (clip && clip.id !== this.view.now.clip) this.view.select(clip.id);
    return clip?.id ?? null;
  }

  /** Whether the songs can be changed now: not while their track is locked. */
  get canEditSongs(): boolean {
    return this.session.isEditable && !this.view.now.locksSongs;
  }

  /** The sound files beside the open timeline. */
  get songFiles(): SongFile[] {
    return this.show.state.sound.songs[this.view.now.scene ?? ""] ?? [];
  }

  get selectedKeyframe(): Keyframe | undefined {
    const { keyframe } = this.view.now;
    const { selected } = this;
    return keyframe && selected ? keyframeAt(selected.clip, keyframe.name, keyframe.at) : undefined;
  }

  /** What attracts a dragged edge at this scale. */
  get magnet(): Magnet {
    const { snaps, pixelsPerSecond } = this.view.now;
    return { reach: snaps ? SNAPS_PX / pixelsPerSecond : 0, playhead: this.playhead, seconds: pixelsPerSecond >= SECONDS_FROM_PX, beat: (time) => this.#beatNear(time) };
  }

  /** The nearest beat of the song at `time`, where beats are far enough apart. */
  #beatNear(time: number): number | null {
    const { timeline } = this.session;
    const song = timeline && songAt(timeline, time);
    const isFine = !!song && (60 / song.grid.bpm) * this.view.now.pixelsPerSecond >= SECONDS_FROM_PX;
    return isFine ? nearestBeat(song, time) : null;
  }

  playOrStop(): void {
    const { scene } = this.view.now;
    if (scene) this.player.playOrStop(scene);
  }

  seek(at: number): void {
    const { scene } = this.view.now;
    if (scene) this.player.seek(scene, at);
  }

  /** The playhead `seconds` on (back: negative). */
  seekBy(seconds: number): void {
    this.seek(this.playhead + seconds);
  }

  /** The In (`"in"`) or Out mark at the playhead; in Source mode the source's. */
  mark(which: "in" | "out"): void {
    if (this.view.now.source) return which === "in" ? this.deck.markIn() : this.deck.markOut();
    this.view.change({ marks: { ...this.view.now.marks, [which]: this.playhead } });
  }

  clearMarks(): void {
    this.view.change({ marks: NO_MARKS });
  }

  /** The selected clip goes, else the one at the playhead; the clips after it on its track close the gap. */
  rippleDelete(): void {
    const { timeline } = this.session;
    const clip = this.selected?.clip ?? (timeline && clipAt(timeline, this.editTarget, this.playhead));
    if (!clip) return;
    this.session.change((now) => withFittingDissolves(rippleDelete(now, clip.id)));
    this.view.select(null);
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

  /** The selected clip or song in two at the playhead; without one, all clips that are there. */
  split(): void {
    const { selected, selectedSong: song, playhead, targets } = this;
    if (song) return this.canEditSongs ? this.session.change((now) => splitSong(now, song.id, playhead)) : undefined;
    this.session.change((now) => {
      const clips = selected ? [selected.clip] : targets.flatMap((target) => clipAt(now, target, playhead) ?? []);
      return clips.reduce((next, clip) => split(next, clip.id, playhead), now);
    });
  }

  /** The selected keyframe goes; without one, the selected clip, song or dissolve (a cut then). */
  remove(): void {
    if (this.transitions.selected) return this.#removeDissolve();
    if (this.selectedSong) return this.#removeSong(this.selectedSong.id);
    const { clip: id, keyframe } = this.view.now;
    if (id === null || !this.selected || !this.session.isEditable) return;
    if (this.selectedKeyframe && keyframe) this.session.change((now) => withChangedClip(now, id, (clip) => withoutKeyframe(clip, keyframe.name, keyframe.at)));
    else this.session.change((now) => withoutClip(now, id));
    this.view.select(keyframe ? id : null);
  }

  #removeDissolve(): void {
    this.transitions.cut();
    this.view.select(null);
  }

  #removeSong(id: number): void {
    if (!this.canEditSongs) return;
    this.session.change((now) => withoutSong(now, id));
    this.view.select(null);
  }

  /** Another way from the selected keyframe to the next one. */
  ease(ease: Ease): void {
    const { clip: id, keyframe } = this.view.now;
    if (id !== null && keyframe) this.session.change((now) => withChangedClip(now, id, (clip) => withEase(clip, keyframe.name, keyframe.at, ease)));
  }

  /** Nothing is selected: first no keyframe, then no clip, song or dissolve. */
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
