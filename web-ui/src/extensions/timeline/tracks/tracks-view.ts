import type { TrackTarget } from "../../../generated/index.ts";
import { nameOf } from "../../../core/scenes/scenes.ts";
import { classes, html, svg } from "../../../hosts/dom/dom.ts";
import type { AppWindow } from "../../../hosts/window/window.ts";
import { BuiltFrom } from "../built-from.ts";
import type { Editor } from "../editor/editor.ts";
import { addScene } from "../library/add-scene.ts";
import { clipsOn, endOfAll, sameTarget, targetName } from "../model/tracks/tracks.ts";
import { addSong, type SongAdding } from "../songs/add-song.ts";
import { fileName } from "../../../core/sound-files/sound-files.ts";
import { songBox } from "../songs/song-box.ts";
import { Waves } from "../songs/wave.ts";
import { ValueLanes } from "../value-lanes/value-lanes.ts";
import { clipBox } from "./clip-box.ts";
import { dissolveBox } from "./dissolve-box.ts";
import { showRows } from "./kept-rows.ts";
import { SmartEditMarker } from "./smart-edit-marker.ts";
import { ruler } from "./ruler.ts";
import { TrackGestures } from "./track-gestures.ts";
import { TrackPane } from "./track-pane.ts";
import { followZoomGestures } from "./zoom-gestures.ts";

/** The most pixels a second gets. */
const LARGEST_SCALE = 400;

/** The tracks: the songs, then per ME its keys and its background, the clips on them, the ruler above; under the selected clip's track its keyframes. */
export class TracksView {
  readonly #editor: Editor;
  readonly #window: AppWindow;
  readonly #adding: SongAdding;
  readonly #pane: TrackPane;
  readonly #lanes: ValueLanes;
  readonly #waves = new Waves();
  readonly #from = new BuiltFrom();
  readonly #smart: SmartEditMarker;
  /** The track with the lanes under it (it stays while a clip is dragged to another one). */
  #laneTarget: TrackTarget | null = null;

  constructor(adding: SongAdding) {
    const { editor, window } = adding;
    this.#adding = adding;
    this.#editor = editor;
    this.#window = window;
    this.#pane = new TrackPane(editor);
    this.#smart = new SmartEditMarker(editor);
    this.#lanes = new ValueLanes(editor, this.#pane);
    new TrackGestures({ adding, pane: this.#pane, lanes: this.#lanes });
    followZoomGestures(this.#pane.scroller, ".tracks__ruler", {
      scale: () => this.#pane.pixelsPerSecond,
      zoomTo: (scale, x) => this.#zoomTo(scale, x),
    });
  }

  get element(): HTMLElement {
    return this.#pane.element;
  }

  /** The second under the pointer, if it is on the songs' track. */
  songTimeAt(event: MouseEvent): number | null {
    const isOnSongs = !!(event.target as HTMLElement).closest("[data-songs]");
    return isOnSongs && this.#editor.canEditSongs ? this.#pane.pointAt(event).time : null;
  }

  draw(): void {
    const { show, session, view, targets, selected, songFiles } = this.#editor;
    if (!this.#pane.isDragging) this.#laneTarget = view.now.showsLanes && selected ? selected.target : null;
    const seconds = this.#seconds();
    const scenes = JSON.stringify(show.state.show.scenes.map(({ id, thumbnail, params }) => [id, thumbnail, nameOf(show.state, id), params.length]));
    if (this.#from.isOutdated(session.timeline, view.now, this.#laneTarget, JSON.stringify(targets), session.isEditable, scenes, JSON.stringify(songFiles), JSON.stringify(this.#adding.waiting.here), this.#adding.upload.isRunning, this.#peaks().join(), seconds)) this.#build(targets, seconds);
    this.movePlayhead();
  }

  /** The playhead where the timeline is, and the Smart Indicator; while it plays the tracks scroll along. */
  movePlayhead(): void {
    const { playhead, session } = this.#editor;
    const x = playhead * this.#pane.pixelsPerSecond;
    this.#pane.playhead.style.transform = `translateX(${x.toFixed(1)}px)`;
    this.#smart.place(this.#pane.content, (seconds) => this.#pane.px(seconds));
    this.#lanes.sync();
    if (!session.state?.playing || this.#pane.isDragging) return;
    const { scrollLeft, clientWidth } = this.#pane.scroller;
    if (x < scrollLeft || x > scrollLeft + clientWidth * 0.85) this.#pane.scroller.scrollLeft = x - clientWidth * 0.15;
  }

  /** The selected clip or song fills the view (a little room on both sides): for its keyframes. */
  fitSelected(): void {
    const { selected, selectedSong } = this.#editor;
    const range = selected ? { start: selected.clip.start, length: selected.clip.length } : selectedSong ? { start: selectedSong.start, length: selectedSong.length } : null;
    if (!range || range.length <= 0) return;
    const { scroller } = this.#pane;
    const room = range.length * 0.08;
    const smallest = (scroller.clientWidth || 900) / this.#lengthOfAll();
    const scale = (scroller.clientWidth || 900) / (range.length + 2 * room);
    this.#editor.view.change({ pixelsPerSecond: Math.min(LARGEST_SCALE, Math.max(smallest, scale)) });
    scroller.scrollLeft = (range.start - room) * this.#pane.pixelsPerSecond;
  }

  /** The scale times `factor` (0: all of it in view); the middle stays. */
  zoom(factor: number): void {
    this.#zoomTo(this.#pane.pixelsPerSecond * factor, this.#pane.scroller.clientWidth / 2);
  }

  /** The moment at `x` (px in the window of the tracks) stays there. */
  #zoomTo(scale: number, x: number): void {
    const { scroller, pixelsPerSecond } = this.#pane;
    const at = (scroller.scrollLeft + x) / pixelsPerSecond;
    const smallest = (scroller.clientWidth || 900) / this.#lengthOfAll();
    this.#editor.view.change({ pixelsPerSecond: Math.min(LARGEST_SCALE, Math.max(smallest, scale)) });
    scroller.scrollLeft = at * this.#pane.pixelsPerSecond - x;
  }

  #build(targets: TrackTarget[], seconds: number): void {
    const { heads, content } = this.#pane;
    const lanesAt = this.#laneTarget ? targets.findIndex((target) => sameTarget(target, this.#laneTarget!)) : -1;
    const lanes = lanesAt < 0 ? { heads: [], lanes: [] } : this.#lanes.build();
    heads.replaceChildren(this.#corner(), this.#songsHead(), ...targets.flatMap((target, k) => [this.#head(target), ...(k === lanesAt ? lanes.heads : [])]));
    content.style.width = this.#pane.px(seconds);
    const rows = targets.flatMap((target, k) => [this.#lane(target, k), ...(k === lanesAt ? lanes.lanes : [])]);
    showRows(content, [ruler(seconds, this.#pane.pixelsPerSecond), this.#songsLane(), ...rows, ...this.#pane.overlays, ...this.#smart.elements]);
  }

  /** Over the tracks' names: what is added, at the playhead (a scene on the selected clip's track, else the first). */
  #corner(): HTMLElement {
    const { session, selected, targets, playhead, canEditSongs } = this.#editor;
    const { isRunning } = this.#adding.upload;
    const target = selected?.target ?? targets[0];
    const scene = html<HTMLButtonElement>`<button class="tracks__add" title="Scene at playhead" disabled=${!session.isEditable || !target}
      onclick=${() => target && addScene(this.#editor, this.#window, { anchor: scene, target, time: playhead })}>+ Scene</button>`;
    const song = html<HTMLButtonElement>`<button class="tracks__add" title="Song at playhead" disabled=${!canEditSongs || isRunning}
      onclick=${() => addSong(this.#adding, { anchor: song, time: playhead })}>${isRunning ? "…" : "+ Song"}</button>`;
    return html`<div class="tracks__ruler tracks__corner">${scene}${song}</div>`;
  }

  #songsHead(): HTMLElement {
    const { view } = this.#editor;
    const { locksSongs } = view.now;
    const label = locksSongs ? "Unlock songs" : "Lock songs";
    const lock = html`<button class=${classes("tracks__lock", locksSongs && "tracks__lock--on")} title=${label} aria-label=${label} onclick=${() => view.lockSongs(!locksSongs)}>${padlock(locksSongs)}</button>`;
    return html`<div class="tracks__head tracks__head--songs"><span class="tracks__name">Songs</span>${lock}</div>`;
  }

  #songsLane(): HTMLElement {
    const { session, view, songFiles, peaks } = this.#editor;
    const { pixelsPerSecond } = this.#pane;
    const songs = session.timeline?.songs ?? [];
    this.#waves.keepOnly(songs);
    const boxes = songs.map((song) => {
      const file = songFiles.find((each) => each.file === song.file);
      const wave = this.#waves.of({ song, peaks: file ? peaks.of(view.now.scene!, file) : null, pixelsPerSecond });
      return songBox(song, { isLocked: !this.#editor.canEditSongs, isSelected: song.id === view.now.song, file, wave, pixelsPerSecond, px: (seconds) => this.#pane.px(seconds) });
    });
    const waiting = this.#adding.waiting.here.map(({ files, time }) => html`<div class="song-waiting" style=${`left: ${this.#pane.px(time)}`}>${fileName(files[0])} is read…</div>`);
    return html`<div class="tracks__lane tracks__lane--songs" data-songs>${boxes}${waiting}</div>`;
  }

  /** Of which sound files the waveforms are here. */
  #peaks(): string[] {
    const { view, songFiles, peaks } = this.#editor;
    return songFiles.filter((file) => peaks.of(view.now.scene ?? "", file)).map(({ file }) => file);
  }

  #head(target: TrackTarget): HTMLElement {
    return html`<div class=${classes("tracks__head", target.dsk !== undefined && "tracks__head--key")}><span class="tracks__name" title=${targetName(target)}>${targetName(target)}</span></div>`;
  }

  #lane(target: TrackTarget, k: number): HTMLElement {
    const { show, session, view } = this.#editor;
    const look = { isLocked: !session.isEditable, px: (seconds: number) => this.#pane.px(seconds) };
    const clips = session.timeline ? clipsOn(session.timeline, target) : [];
    return html`<div class=${classes("tracks__lane", target.dsk !== undefined && "tracks__lane--key")} data-lane=${k}>
      ${clips.map((clip) => clipBox(show.state, clip, { ...look, isSelected: clip.id === view.now.clip }))}
      ${clips.filter((clip) => clip.dissolve).map((clip) => dissolveBox(clip, { ...look, isSelected: clip.id === view.now.dissolve }))}
    </div>`;
  }

  /** How long the tracks are drawn: there is always room after the last clip, after the playhead, and to the edge of the window. */
  #seconds(): number {
    const seen = this.#pane.scroller.clientWidth / this.#pane.pixelsPerSecond;
    const played = Math.ceil((this.#editor.playhead + 20) / 60) * 60;
    return Math.max(this.#lengthOfAll(), played, seen);
  }

  #lengthOfAll(): number {
    const { timeline } = this.#editor.session;
    return Math.max(60, timeline ? endOfAll(timeline) + 30 : 0);
  }
}

function padlock(isClosed: boolean): SVGElement {
  const bow = isClosed ? "M5 7V5a3 3 0 0 1 6 0v2" : "M5 7V4a3 3 0 0 1 5.8-1";
  return svg`<svg class="tracks__padlock" viewBox="0 0 16 16" aria-hidden="true"><path d=${bow} fill="none" stroke="currentColor" stroke-width="1.6"></path><rect x="3" y="7" width="10" height="7" fill="currentColor"></rect></svg>`;
}
