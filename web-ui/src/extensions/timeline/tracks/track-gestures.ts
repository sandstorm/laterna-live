import type { Timeline } from "../../../generated/index.ts";
import { sceneById } from "../../../core/scenes/scenes.ts";
import type { AppWindow } from "../../../hosts/window/window.ts";
import type { Editor } from "../editor/editor.ts";
import type { Gesture } from "../editor/editing-session.ts";
import { addScene } from "../library/add-scene.ts";
import { draggedClip, gripOf, type ClipPart, type Dragged } from "../model/dragging/clip-drag.ts";
import { draggedKeyframe, withChangedClip } from "../model/dragging/keyframe-drag.ts";
import { draggedSong, songGrip, type SongPartHeld } from "../model/songs/song-drag.ts";
import { findSong } from "../model/songs/songs.ts";
import { editOf } from "../model/tracks/dissolves.ts";
import { findClip } from "../model/tracks/tracks.ts";
import { keyframeAt, withKeyframe } from "../model/values/keyframes.ts";
import { valueOf } from "../model/values/clip-values.ts";
import { addSong, type SongAdding } from "../songs/add-song.ts";
import type { ValueLanes } from "../value-lanes/value-lanes.ts";
import { followPointer } from "../../../hosts/pointer-drag/pointer-drag.ts";
import type { TrackPane } from "./track-pane.ts";

/** What the tracks are made of, for the gestures on them. */
export interface TrackParts {
  readonly adding: SongAdding;
  readonly pane: TrackPane;
  readonly lanes: ValueLanes;
}

/** What a pointer does on the tracks: it selects and drags clips, songs, dissolves and keyframes, seeks on the ruler. */
export class TrackGestures {
  readonly #editor: Editor;
  readonly #window: AppWindow;
  readonly #adding: SongAdding;
  readonly #pane: TrackPane;
  readonly #lanes: ValueLanes;

  constructor({ adding, pane, lanes }: TrackParts) {
    this.#adding = adding;
    this.#editor = adding.editor;
    this.#window = adding.window;
    this.#pane = pane;
    this.#lanes = lanes;
    pane.content.addEventListener("pointerdown", (event) => event.button === 0 && event.isPrimary && this.#press(event, event.target as HTMLElement));
    pane.content.addEventListener("click", (event) => this.#click(event.target as HTMLElement));
    pane.content.addEventListener("dblclick", (event) => this.#doubleClick(event, event.target as HTMLElement));
  }

  #press(event: PointerEvent, pressed: HTMLElement): void {
    if (pressed.closest(".tracks__ruler")) return this.#seek(event);
    const { point } = pressed.dataset;
    if (point !== undefined) return this.#dragKeyframe(event, pressed.closest<HTMLElement>("[data-value]")!.dataset.value!, Number(point));
    const song = pressed.closest<HTMLElement>("[data-song]");
    if (song) return this.#dragSong(event, Number(song.dataset.song), (pressed.dataset.part ?? "body") as SongPartHeld);
    const dissolve = pressed.closest<HTMLElement>("[data-dissolve]");
    if (dissolve) return pressed.dataset.part ? this.#dragDissolve(event, Number(dissolve.dataset.dissolve)) : undefined;
    const clip = pressed.closest<HTMLElement>("[data-clip]");
    if (clip) this.#dragClip(event, Number(clip.dataset.clip), (pressed.dataset.part ?? "body") as ClipPart);
  }

  #click(pressed: HTMLElement): void {
    if (pressed.closest(".tracks__ruler, .value-lane")) return;
    const song = pressed.closest<HTMLElement>("[data-song]");
    if (song) return this.#editor.view.selectSong(Number(song.dataset.song));
    const dissolve = pressed.closest<HTMLElement>("[data-dissolve]");
    if (dissolve) return this.#editor.view.selectDissolve(Number(dissolve.dataset.dissolve));
    const clip = pressed.closest<HTMLElement>("[data-clip]");
    this.#editor.view.select(clip ? Number(clip.dataset.clip) : null);
  }

  #doubleClick(event: MouseEvent, pressed: HTMLElement): void {
    const value = pressed.closest<HTMLElement>("[data-value]")?.dataset.value;
    if (value !== undefined) {
      if (pressed.dataset.point === undefined) this.#addKeyframe(value, this.#pane.timeAt(event));
      return;
    }
    if (this.#editor.session.isEditable && !pressed.closest("[data-clip], [data-song]")) this.#addAt(event, pressed);
  }

  /** The list of what can be added opens where a track is empty. */
  #addAt(event: MouseEvent, pressed: HTMLElement): void {
    const lane = pressed.closest<HTMLElement>("[data-songs], [data-lane]");
    if (!lane) return;
    const { time, target } = this.#pane.pointAt(event);
    if (lane.dataset.songs !== undefined) {
      if (this.#editor.canEditSongs) addSong(this.#adding, { anchor: lane, time, x: event.clientX });
    } else if (target) addScene(this.#editor, this.#window, { anchor: lane, target, time, x: event.clientX });
  }

  /** The playhead goes where the pointer is, and along with it. */
  #seek(down: PointerEvent): void {
    const seek = (event: PointerEvent) => this.#editor.seek(this.#pane.timeAt(event));
    seek(down);
    followPointer(down, this.#pane.element, { move: seek, done: () => {} });
  }

  #dragClip(down: PointerEvent, id: number, part: ClipPart): void {
    const { session, view } = this.#editor;
    // (a finger moves only what is selected, else it scrolls)
    if (down.pointerType === "touch" && view.now.clip !== id) return;
    const clip = session.timeline && findClip(session.timeline, id)?.clip;
    if (!clip) return;
    const grip = gripOf(clip, part, this.#pane.timeAt(down));
    view.select(id);
    this.#follow(down, {
      move: (event, gesture) => {
        const to = this.#pane.pointAt(event);
        const { magnet } = this.#editor;
        return this.#drag(gesture, (before) => draggedClip(before, grip, to, magnet));
      },
    });
  }

  /** An end of the dissolve into the clip `id`: both ends move, the edit stays in its middle. */
  #dragDissolve(down: PointerEvent, id: number): void {
    const { session, view, transitions } = this.#editor;
    if (down.pointerType === "touch" && view.now.dissolve !== id) return;
    const edit = session.timeline && editOf(session.timeline, id);
    if (!edit) return;
    view.selectDissolve(id);
    this.#follow(down, {
      move: (event, gesture) => {
        const length = 2 * Math.abs(this.#pane.timeAt(event) - edit.clip.start);
        return this.#drag(gesture, (before) => ({ timeline: transitions.dragged(before, edit, length), line: null }));
      },
    });
  }

  #dragSong(down: PointerEvent, id: number, part: SongPartHeld): void {
    const { session, view, songFiles } = this.#editor;
    if (down.pointerType === "touch" && view.now.song !== id) return;
    const song = session.timeline && findSong(session.timeline, id);
    if (!song) return;
    if (!this.#editor.canEditSongs) return view.selectSong(id);
    const file = songFiles.find((each) => each.file === song.file);
    const grip = songGrip(song, part, this.#pane.timeAt(down), file?.seconds ?? null);
    view.selectSong(id);
    this.#follow(down, {
      move: (event, gesture) => this.#drag(gesture, (before) => draggedSong(before, grip, this.#pane.timeAt(event), this.#editor.magnet)),
    });
  }

  #dragKeyframe(down: PointerEvent, name: string, from: number): void {
    const { view, selected } = this.#editor;
    if (!selected) return;
    const { clip } = selected;
    view.change({ keyframe: { name, at: from } });
    const offset = this.#pane.timeAt(down) - clip.start - from;
    const valueAt = this.#lanes.valueDrag(name, keyframeAt(clip, name, from), down.clientY);
    this.#follow(down, {
      move: (event, gesture) => {
        const to = { time: this.#pane.timeAt(event) - offset, value: valueAt(event.clientY) };
        const { magnet } = this.#editor;
        let at = from;
        const line = this.#drag(gesture, (before) => {
          const dragged = draggedKeyframe(before, { clip: clip.id, name, from }, to, magnet);
          at = dragged.at;
          return dragged;
        });
        view.change({ keyframe: { name, at } });
        return line;
      },
      done: (isKept) => {
        if (!isKept) view.change({ keyframe: { name, at: from } });
        return isKept;
      },
    });
  }

  /** A keyframe on the way of the value, where the lane was double clicked. */
  #addKeyframe(name: string, time: number): void {
    const { session, selected, show, view } = this.#editor;
    const param = selected && sceneById(show.state, selected.clip.scene)?.params.find((each) => each.name === name);
    if (!selected || !param || !session.timeline || !session.isEditable) return;
    const { clip } = selected;
    const at = Math.min(clip.length, Math.max(0, time - clip.start));
    const value = valueOf(session.timeline, clip, param, at);
    session.change((before) => withChangedClip(before, clip.id, (now) => withKeyframe(now, name, at, value)));
    view.change({ keyframe: { name, at } });
  }

  /** The timeline is what `how` makes of it; the edge that attracts what is dragged. */
  #drag(gesture: Gesture, how: (before: Timeline) => Dragged): number | null {
    let line: number | null = null;
    gesture.update((before) => {
      const dragged = how(before);
      line = dragged.line;
      return dragged.timeline;
    });
    return line;
  }

  /** Follows the pointer; the gesture begins once it is a drag, and is one step to undo. */
  #follow(down: PointerEvent, drag: TrackDrag): void {
    let gesture: Gesture | null = null;
    let isRefused = false;
    const move = (event: PointerEvent) => {
      if (isRefused) return;
      if (!gesture) {
        gesture = this.#editor.session.begin();
        if (!gesture) return void (isRefused = true);
        this.#pane.isDragging = true;
        drag.begin?.();
      }
      this.#pane.scrollAtEdge(event);
      this.#pane.showLine(drag.move(event, gesture));
    };
    const done = ({ isDrag, isKept }: { isDrag: boolean; isKept: boolean }) => {
      this.#pane.isDragging = false;
      this.#pane.showLine(null);
      if (!isDrag) return drag.click?.();
      gesture?.end(drag.done?.(isKept) ?? isKept);
    };
    followPointer(down, this.#pane.element, { move, done });
  }
}

/** A drag that changes the timeline. */
interface TrackDrag {
  begin?(): void;
  /** Gives the edge that attracts what is dragged (null: none). */
  move(event: PointerEvent, gesture: Gesture): number | null;
  /** Whether what was done stays; left out: it does when the drag ended well. */
  done?(isKept: boolean): boolean;
  click?(): void;
}
