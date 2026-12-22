import type { Clip, Param } from "../../../generated/index.ts";
import { cameraParams } from "../../../core/camera/camera.ts";
import { sceneById } from "../../../core/scenes/scenes.ts";
import { withChangedClip } from "../model/dragging/keyframe-drag.ts";
import { nearestBeat } from "../model/songs/beats.ts";
import { songAt } from "../model/songs/songs.ts";
import { clipAt } from "../model/tracks/tracks.ts";
import { cameraKeyNear, cameraKeyTimes, withCameraKey, withoutCameraKey } from "../model/values/camera-keys.ts";
import type { Editor } from "./editor.ts";

/** A camera key is this near the playhead (frames) to be the one there. */
const NEAR_FRAMES = 2;

/** The keys of a 3D scene's camera in a clip: all eight values at a moment, a smooth path through them (Key camera, K). */
export class CameraKeys {
  readonly #editor: Editor;

  constructor(editor: Editor) {
    this.#editor = editor;
  }

  /** The clip whose camera the keys are of: the selected one, else the one at the playhead; null: none, or its scene has no camera. */
  get clip(): { clip: Clip; camera: readonly Param[] } | null {
    const editor = this.#editor;
    const { timeline } = editor.session;
    const clip = editor.selected?.clip ?? (timeline && clipAt(timeline, editor.editTarget, editor.playhead));
    const scene = clip && sceneById(editor.show.state, clip.scene);
    const camera = scene?.camera ? cameraParams(scene.params) : null;
    return clip && camera ? { clip, camera } : null;
  }

  /** The camera keys of that clip, in the timeline's seconds. */
  get times(): number[] {
    const found = this.clip;
    return found ? cameraKeyTimes(found.clip, found.camera).map((at) => found.clip.start + at) : [];
  }

  /** A key of the camera as it is at the playhead (with SNAP on the nearest beat of the song there). One undo step. */
  key(): void {
    const editor = this.#editor;
    const found = this.clip;
    if (!found || !editor.session.isEditable) return editor.say(found ? "The timeline is locked: it is on air." : "No clip with a 3D camera here.");
    const { clip, camera } = found;
    const at = Math.min(clip.length, Math.max(0, this.#snapped(editor.playhead) - clip.start));
    editor.session.change((now) => withChangedClip(now, clip.id, (changed) => withCameraKey(now, changed, { at, camera })));
    editor.view.change({ clip: clip.id, keyframe: { name: camera[0].name, at } });
    editor.noteEdit(clip.start + at);
  }

  /** To the next camera key (`by` 1) or the one before. */
  go(by: 1 | -1): void {
    const editor = this.#editor;
    const now = editor.playhead;
    const next = this.times.filter((time) => (time - now) * by > 0.01).sort((a, b) => (a - b) * by)[0];
    if (next !== undefined) editor.seek(next);
  }

  /** The camera key at the playhead goes. */
  remove(): void {
    const editor = this.#editor;
    const found = this.clip;
    if (!found || !editor.session.isEditable) return;
    const at = cameraKeyNear(found.clip, editor.playhead - found.clip.start, NEAR_FRAMES / editor.frameRate, found.camera);
    if (at === null) return editor.say("No camera key at the playhead.");
    editor.session.change((now) => withChangedClip(now, found.clip.id, (clip) => withoutCameraKey(clip, at, found.camera)));
    editor.view.change({ keyframe: null });
  }

  #snapped(time: number): number {
    const { timeline } = this.#editor.session;
    const song = this.#editor.view.now.snaps && timeline ? songAt(timeline, time) : undefined;
    return song ? nearestBeat(song, time) : time;
  }
}
