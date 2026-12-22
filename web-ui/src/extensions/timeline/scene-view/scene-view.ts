import type { CameraView, Clip, Param, SceneViewRequest } from "../../../generated/index.ts";
import { dragged, isCameraName, twoFingered, viewOf, wheeled, type Camera } from "../../../core/camera/camera.ts";
import { Disposable } from "../../../core/disposable/disposable.ts";
import { cameraGestures } from "../../../hosts/camera-gestures/camera-gestures.ts";
import { keep, kept } from "../../../hosts/device-storage/device-storage.ts";
import { html } from "../../../hosts/dom/dom.ts";
import type { Editor } from "../editor/editor.ts";
import type { Gesture } from "../editor/editing-session.ts";
import { withChangedClip } from "../model/dragging/keyframe-drag.ts";
import { cameraAt, cameraKeysOf, framing, inPicturePlane, keyNear, withKeyMoved, type CameraKey, type KeyPart } from "../model/values/camera-path.ts";
import "./scene-view.css";

/** The show forgets the request after 2 s (laterna-core's VIEWED_FOR). */
const SAY_AGAIN_MS = 700;
/** Pictures a second at most (as the show renders them). */
const FPS = 15;
/** A key dot is hit this near (pixels). */
const REACH_PX = 14;
/** Before the first Frame: up and in front of the subject. */
const FIRST_EYE: Camera = { pos: [5, 3.5, 8], target: [0, 0, 0], roll: 0, fov: 40 };
const KEPT = "cn-timeline-3d";

/** A key in hand: which, which of its points, and the gesture that moves it. */
interface Held {
  readonly key: CameraKey;
  readonly clip: Clip;
  readonly camera: readonly Param[];
  readonly gesture: Gesture;
  part: KeyPart | null;
  dx: number;
  dy: number;
}

/** The 3D view of the camera clip: its scene seen from an editor camera, rendered by the show (laterna-switcher's scene_view) with the
 *  shot camera, its path and its keys drawn in. Drag orbits, Shift or two fingers pan, wheel or pinch go nearer; a key dot is selected
 *  (and the playhead goes to it) and dragged in the picture's plane, with Alt its target. 0 looks through the shot camera, F frames. */
export class SceneView {
  readonly element: HTMLElement;
  /** The 3D button, for the clip panel's head. */
  readonly toggle = html<HTMLButtonElement>`<button class="scene-view__toggle" title="3D view">3D</button>`;
  readonly #editor: Editor;
  readonly #picture = html<HTMLImageElement>`<img class="scene-view__picture scene-view__picture--waiting" alt="" draggable="false">`;
  readonly #through = html<HTMLButtonElement>`<button title="Shot camera (0)">Shot</button>`;
  readonly #grid = html<HTMLButtonElement>`<button title="Ground grid">Grid</button>`;
  #isOn = kept(KEPT) !== null;
  #eye: Camera | null = null;
  #isThrough = false;
  #hasGrid = true;
  #held: Held | null = null;
  #said = "";
  #sayAgain: ReturnType<typeof setInterval> | undefined;
  #loading = false;
  readonly #gestures: Disposable;

  constructor(editor: Editor) {
    this.#editor = editor;
    const frame = html<HTMLButtonElement>`<button title="Frame (F)">Frame</button>`;
    frame.onclick = () => this.frame();
    this.#through.onclick = () => this.lookThrough();
    this.#grid.onclick = () => this.#set(() => (this.#hasGrid = !this.#hasGrid));
    this.toggle.onclick = () => this.#set(() => keep(KEPT, (this.#isOn = !this.#isOn) ? "on" : null));
    this.element = html`<div class="scene-view">
      <div class="scene-view__bar">${frame}${this.#through}${this.#grid}</div>
      <div class="scene-view__place">${this.#picture}</div>
    </div>`;
    this.#picture.onload = () => {
      this.#picture.classList.remove("scene-view__picture--waiting");
      this.#next();
    };
    this.#picture.onerror = () => {
      this.#picture.classList.add("scene-view__picture--waiting");
      this.#next();
    };
    this.#gestures = cameraGestures(this.#picture, {
      begin: (at) => this.#begin(at),
      drag: (move) => (this.#held ? this.#dragKey(this.#held, move) : this.#steer((eye) => dragged(eye, "orbit", move))),
      twoFingers: (move) => this.#steer((eye) => twoFingered(eye, "orbit", move)),
      wheel: (steps) => this.#steer((eye) => wheeled(eye, "orbit", steps)),
      end: () => this.#endKey(),
    });
  }

  /** Whether it is shown: on, and a clip with a camera is selected or under the playhead. */
  get isShown(): boolean {
    return this.#isOn && !!this.#editor.cameraKeys.clip && this.#editor.view.now.scene !== null;
  }

  draw(isScreenShown: boolean): void {
    const found = this.#editor.cameraKeys.clip;
    this.toggle.hidden = !found;
    this.toggle.classList.toggle("scene-view__toggle--on", this.#isOn);
    const isShown = isScreenShown && this.isShown;
    this.element.hidden = !isShown;
    this.#through.classList.toggle("scene-view__on", this.#isThrough);
    this.#grid.classList.toggle("scene-view__on", this.#hasGrid);
    if (isShown && found) this.#say(this.#request(found.clip, found.camera));
    else this.#stop();
  }

  /** The eye turned to see the whole path. */
  frame(): void {
    const found = this.#editor.cameraKeys.clip;
    const { timeline } = this.#editor.session;
    if (!found || !timeline) return;
    const keys = cameraKeysOf(timeline, found.clip, found.camera);
    const shot = cameraAt(timeline, found.clip, found.camera, this.#at(found.clip));
    this.#isThrough = false;
    this.#eye = framing([...keys.map((key) => key.camera.pos), shot.pos], this.#eye ?? FIRST_EYE);
    this.#redraw();
  }

  /** Through the shot camera, or back to the eye. */
  lookThrough(): void {
    this.#set(() => (this.#isThrough = !this.#isThrough));
  }

  dispose(): void {
    this.#stop();
    this.#gestures.dispose();
  }

  #set(change: () => void): void {
    change();
    this.#redraw();
  }

  #redraw(): void {
    this.draw(true);
  }

  #at(clip: Clip): number {
    return Math.min(clip.length, Math.max(0, this.#editor.playhead - clip.start));
  }

  #request(clip: Clip, params: readonly Param[]): SceneViewRequest {
    const { view } = this.#editor;
    const keyframe = view.now.keyframe;
    const selected = keyframe && view.now.clip === clip.id && isCameraName(keyframe.name) ? keyframe.at : null;
    const eye = this.#isThrough ? null : this.#eyeOr(clip, params);
    return { timeline: view.now.scene ?? "", clip: clip.id, at: this.#editor.playhead, eye: eye && asView(eye), selected, grid: this.#hasGrid };
  }

  /** The eye; framed on the path the first time. */
  #eyeOr(clip: Clip, params: readonly Param[]): Camera {
    const { timeline } = this.#editor.session;
    if (!this.#eye && timeline) this.#eye = framing(cameraKeysOf(timeline, clip, params).map((key) => key.camera.pos), FIRST_EYE);
    return this.#eye ?? FIRST_EYE;
  }

  /** Tells the show what to render, now and again while it is shown; the pictures come as they are rendered. */
  #say(request: SceneViewRequest): void {
    const text = JSON.stringify(request);
    const say = () => this.#editor.show.send({ do: "viewScene", view: request });
    if (text !== this.#said) say();
    if (text !== this.#said || this.#sayAgain === undefined) {
      clearInterval(this.#sayAgain);
      this.#sayAgain = setInterval(say, SAY_AGAIN_MS);
    }
    this.#said = text;
    if (!this.#loading) this.#next();
  }

  #stop(): void {
    clearInterval(this.#sayAgain);
    this.#sayAgain = undefined;
    this.#said = "";
  }

  /** The next picture, a frame's time after the last (one at a time). */
  #next(): void {
    this.#loading = this.#sayAgain !== undefined;
    if (!this.#loading) return;
    setTimeout(() => {
      if (this.#sayAgain === undefined) return void (this.#loading = false);
      this.#picture.src = `/api/scene-view?n=${Date.now()}`;
    }, 1000 / FPS);
  }

  /** A pointer went down: on a key dot it selects that key (the playhead goes there) and takes it in hand. */
  #begin(at: { x: number; y: number }): void {
    const editor = this.#editor;
    const found = editor.cameraKeys.clip;
    const { timeline } = editor.session;
    if (!found || !timeline || this.#isThrough || !this.#eye) return;
    const height = this.#picture.getBoundingClientRect().height || 1;
    const keys = cameraKeysOf(timeline, found.clip, found.camera);
    const key = keyNear(viewOf(this.#eye), keys, [2 * at.x, 2 * at.y], (2 * REACH_PX) / height);
    if (!key) return;
    editor.view.change({ clip: found.clip.id, keyframe: { name: found.camera[0].name, at: key.at } });
    editor.seek(found.clip.start + key.at);
    const gesture = editor.session.isEditable ? editor.session.begin() : null;
    if (gesture) this.#held = { key, clip: found.clip, camera: found.camera, gesture, part: null, dx: 0, dy: 0 };
  }

  /** The key in hand follows the pointer in the picture's plane (Alt: its target). */
  #dragKey(held: Held, { dx, dy, alt }: { dx: number; dy: number; alt: boolean }): void {
    held.part ??= alt ? "target" : "pos";
    held.dx += dx;
    held.dy += dy;
    const view = viewOf(this.#eye ?? FIRST_EYE);
    const by = inPicturePlane(view, held.key.camera[held.part], held.dx, held.dy);
    const { key, camera, part } = held;
    held.gesture.update((before) => withChangedClip(before, held.clip.id, (clip) => withKeyMoved(before, clip, { at: key.at, camera, part, by })));
  }

  #endKey(): void {
    this.#held?.gesture.end();
    if (this.#held) this.#editor.noteEdit(this.#held.clip.start + this.#held.key.at);
    this.#held = null;
  }

  /** The eye moved (from the shot camera, if it looked through it). */
  #steer(move: (eye: Camera) => Camera): void {
    const found = this.#editor.cameraKeys.clip;
    const { timeline } = this.#editor.session;
    const from = this.#isThrough && found && timeline ? cameraAt(timeline, found.clip, found.camera, this.#at(found.clip)) : this.#eye;
    if (!from) return;
    this.#isThrough = false;
    this.#eye = move(from);
    this.#redraw();
  }
}

function asView(camera: Camera): CameraView {
  return { pos: [...camera.pos], target: [...camera.target], roll: camera.roll, fov: camera.fov };
}
