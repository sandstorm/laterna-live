import type { Clip, Ease, Keyframe, Song, SongFile, TrackTarget } from "../../../generated/index.ts";
import { Disposable } from "../../../core/disposable/disposable.ts";
import type { Show } from "../../../core/show/show.ts";
import type { Magnet } from "../model/dragging/magnet.ts";
import { withChangedClip } from "../model/dragging/keyframe-drag.ts";
import { nearestBeat } from "../model/songs/beats.ts";
import { findSong, songAt, splitSong, withoutSong } from "../model/songs/songs.ts";
import { split, withoutClip } from "../model/tracks/placing.ts";
import { clipAt, findClip, trackTargets } from "../model/tracks/tracks.ts";
import { rippleDelete } from "../model/tracks/trims.ts";
import { joined, splitAt } from "../model/tracks/moves.ts";
import { smartEdit, type SmartEdit } from "../model/tracks/smart-edit.ts";
import { withFittingDissolves } from "../model/tracks/dissolves.ts";
import { keyframeAt, withEase, withoutKeyframe } from "../model/values/keyframes.ts";
import { Peaks, type FetchPeaks } from "../../../core/peaks/peaks.ts";
import { EditingSession, type SessionPorts } from "./editing-session.ts";
import { Player, type Ask } from "./player.ts";
import { SourceDeck } from "./source-deck.ts";
import { Transitions } from "./transitions.ts";
import { Navigation } from "./navigation.ts";
import { Review } from "./review.ts";
import { CameraKeys } from "./camera-keys.ts";
import { WheelEdits, type ClipEdit } from "./wheel-edits.ts";
import { NO_MARKS, ViewState } from "./view-state.ts";

/** An edge this close (px) attracts. */
const SNAPS_PX = 9;
/** Whole seconds, or a song's beats, attract where they are at least this far apart (px). */
const SECONDS_FROM_PX = 14;
/** Frames per second where the active ME's are not known. */
const FALLBACK_RATE = 50;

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
  /** The playhead moved by a wheel. */
  readonly navigation = new Navigation(this);
  /** The last edit played again (RVW). */
  readonly review = new Review(this);
  /** The keys of a 3D scene's camera (Key camera). */
  readonly cameraKeys = new CameraKeys(this);
  /** Where the last edit by a controller was (seconds; null: none since the page opened): RVW plays it. */
  #lastEdit: number | null = null;

  constructor(show: Show, ports: EditorPorts) {
    this.show = show;
    this.say = (message) => ports.say(message);
    this.peaks = new Peaks(ports.fetchPeaks);
    this.player = new Player(show, ports.ask);
    this.session = new EditingSession(show, ports);
  }

  /** After what is open or selected, what is in the timeline, or a waveform changed. */
  onDidChange(listener: () => void): Disposable {
    return Disposable.from(this.view.onDidChange(listener), this.session.onDidChange(listener), this.peaks.onDidChange(listener), this.wheel.onDidChange(listener));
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

  /** The Smart Indicator: the edit nearest the playhead on the selected clip's track, else on any (null: no clips). */
  get smartEdit(): SmartEdit | null {
    const { timeline } = this.session;
    return timeline && smartEdit(timeline, this.selected ? [this.selected.target] : this.targets, this.playhead);
  }

  /** Frames per second of the active ME: a step of the wheel. */
  get frameRate(): number {
    return this.show.state.live.mes[this.show.state.show.activeMe]?.frameRate || FALLBACK_RATE;
  }

  /** The clip an edit by the wheel changes, as in Resolve's cut page, at the Smart Indicator: TRIM IN the clip that starts there,
   *  TRIM OUT and ROLL the one that ends there, SLIP SRC the one before it, SLIP DEST the one after; SLIDE and MOVE the selected
   *  clip, else the one at the playhead. It is selected. null: there is none. */
  clipToEdit(edit: ClipEdit): number | null {
    const { timeline } = this.session;
    if (!timeline) return null;
    const smart = this.smartEdit;
    const atPlayhead = () => this.selected?.clip ?? clipAt(timeline, this.editTarget, this.playhead) ?? smart?.after;
    const byEdit: Record<ClipEdit, () => Clip | null | undefined> = {
      trimIn: () => smart?.after ?? smart?.before,
      trimOut: () => smart?.before ?? smart?.after,
      roll: () => smart?.before,
      slipSource: () => smart?.before ?? smart?.after,
      slipDestination: () => smart?.after ?? smart?.before,
      slide: atPlayhead,
      move: atPlayhead,
    };
    const clip = byEdit[edit]() ?? null;
    if (clip && clip.id !== this.view.now.clip) this.view.select(clip.id);
    return clip?.id ?? null;
  }

  get lastEdit(): number | null {
    return this.#lastEdit;
  }

  /** A controller edited at `at`: RVW plays it. */
  noteEdit(at: number): void {
    this.#lastEdit = at;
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

  /** Plays or stops; in Source mode the source tape; a review ends. */
  playOrStop(): void {
    if (this.review.isRunning) return this.review.stop();
    if (this.view.now.source) return this.deck.playOrStop();
    const { scene } = this.view.now;
    if (scene) this.player.playOrStop(scene);
  }

  seek(at: number): void {
    const { scene } = this.view.now;
    if (scene) this.player.seek(scene, at);
  }

  /** The playhead `seconds` on (back: negative); in Source mode the source playhead. */
  seekBy(seconds: number): void {
    this.navigation.seekBy(seconds);
  }

  /** The In (`"in"`) or Out mark at the playhead; in Source mode the source's. */
  mark(which: "in" | "out"): void {
    if (this.view.now.source) return this.deck.mark(which);
    this.view.change({ marks: { ...this.view.now.marks, [which]: this.playhead } });
  }

  /** No marks: the timeline's, and the source's. */
  clearMarks(): void {
    this.deck.clearMarks();
    this.view.change({ marks: NO_MARKS });
  }

  /** No In (`"in"`) or no Out mark; in Source mode the source's. */
  clearMark(which: "in" | "out"): void {
    const { source, marks } = this.view.now;
    if (source) this.view.change({ source: { ...source, [which]: null } });
    else this.view.change({ marks: { ...marks, [which]: null } });
  }

  /** The multiview shows the preview whole, or its tiles again (FULL VIEW). */
  toggleFullView(): void {
    this.view.change({ fullView: !this.view.now.fullView });
  }

  /** SPLIT on the Speed Editor: all clips at the playhead in two; where the playhead is at a split, its parts are one again. */
  splitOrJoin(): void {
    const { timeline } = this.session;
    if (!timeline) return;
    const near = 1 / this.frameRate;
    const splits = this.targets.flatMap((target) => splitAt(timeline, target, this.playhead, near) ?? []);
    const at = this.playhead;
    if (splits.length) this.session.change((now) => splits.reduce(joined, now));
    else this.session.change((now) => this.targets.flatMap((target) => clipAt(now, target, at) ?? []).reduce((next, clip) => split(next, clip.id, at), now));
    this.noteEdit(at);
  }

  /** The selected clip goes, else the one at the playhead; the clips after it on its track close the gap. */
  rippleDelete(): void {
    const { timeline } = this.session;
    const clip = this.selected?.clip ?? (timeline && clipAt(timeline, this.editTarget, this.playhead));
    if (!clip) return;
    this.session.change((now) => withFittingDissolves(rippleDelete(now, clip.id)));
    this.view.select(null);
    this.noteEdit(clip.start);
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
