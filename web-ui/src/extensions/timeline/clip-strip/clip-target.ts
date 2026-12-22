import type { Clip, Param, ParamValue, Scene } from "../../../generated/index.ts";
import type { ControlTarget } from "../../../hosts/controls/controls.ts";
import type { Editor } from "../editor/editor.ts";
import type { Gesture } from "../editor/editing-session.ts";
import { withChangedClip } from "../model/dragging/keyframe-drag.ts";
import { findClip } from "../model/tracks/tracks.ts";
import { isInside, keyframesOf } from "../model/values/keyframes.ts";
import { valueOf, withValue } from "../model/values/clip-values.ts";

/** What the controls of a clip change: its values at the playhead. */
export class ClipTarget implements ControlTarget {
  readonly scene: Scene;
  readonly size: readonly [number, number];
  readonly clipId: number;
  readonly #editor: Editor;
  /** The control in hand: `at` is where the clip was when it was touched, so that a movement while the time goes on stays one
   *  value. */
  #held: { name: string; at: number; gesture: Gesture } | null = null;

  constructor(editor: Editor, clipId: number, { scene, size }: { scene: Scene; size: readonly [number, number] }) {
    this.#editor = editor;
    this.clipId = clipId;
    this.scene = scene;
    this.size = size;
  }

  readonly onDidChange = (listener: () => void) => this.#editor.onDidChange(listener);

  get isHeld(): boolean {
    return this.#held !== null;
  }

  get movedNote(): string {
    return this.#editor.session.isEditable ? "It has keyframes: set it with the playhead in the clip." : "The timeline is locked: it is on air.";
  }

  /** The playhead, in seconds after the clip's start; beside the clip: at its nearer end. */
  get at(): number {
    const clip = this.#clip;
    return clip ? Math.min(clip.length, Math.max(0, this.#editor.playhead - clip.start)) : 0;
  }

  /** The playhead is in the clip. */
  get isAtPlayhead(): boolean {
    const clip = this.#clip;
    return !!clip && isInside(clip, this.#editor.playhead - clip.start);
  }

  isShown(): boolean {
    return this.#editor.view.now.clip === this.clipId && !!this.#clip;
  }

  valueOf(param: Param): ParamValue {
    const { timeline } = this.#editor.session;
    const clip = this.#clip;
    if (!timeline || !clip) return param.default;
    return valueOf(timeline, clip, param, this.#heldAt(param) ?? this.at);
  }

  /** (A value that moves has its keyframes in the clip: with the playhead beside it there is none to change.) */
  isMoved(param: Param): boolean {
    if (!this.#editor.session.isEditable) return true;
    const clip = this.#clip;
    return !!clip && keyframesOf(clip, param.name).length > 0 && !this.isAtPlayhead && this.#heldAt(param) === undefined;
  }

  hold(param: Param, held: boolean): void {
    if (!held) return this.release();
    if (this.#held?.name === param.name || this.isMoved(param)) return;
    this.release();
    const gesture = this.#editor.session.begin();
    if (gesture) this.#held = { name: param.name, at: this.at, gesture };
  }

  /** The control in hand is let go. */
  release(): void {
    const held = this.#held;
    this.#held = null;
    held?.gesture.end();
  }

  set(param: Param, value: ParamValue): void {
    if (this.isMoved(param)) return;
    const at = this.#heldAt(param) ?? this.at;
    this.change((clip) => withValue(clip, param.name, at, value), param);
  }

  /** Several values at once (a camera's eight): one change, at the moment the first of them was taken in hand. */
  setGroup(values: readonly (readonly [Param, ParamValue])[]): void {
    const settable = values.filter(([param]) => !this.isMoved(param));
    const held = settable.find(([param]) => this.#heldAt(param) !== undefined)?.[0];
    const at = (held && this.#heldAt(held)) ?? this.at;
    this.change((clip) => settable.reduce((next, [param, value]) => withValue(next, param.name, at, value), clip), held);
  }

  /** Changes the clip; while `param` is in hand it is part of that change. */
  change(how: (clip: Clip) => Clip, param?: Param): void {
    const changed = (now: Parameters<typeof withChangedClip>[0]) => withChangedClip(now, this.clipId, how);
    if (param && this.#held?.name === param.name) this.#held.gesture.update(changed);
    else this.#editor.session.change(changed);
  }

  /** What is half typed would be on air. */
  waitsForEnter(): boolean {
    return !!this.#editor.session.state?.onAir;
  }

  get #clip(): Clip | undefined {
    const { timeline } = this.#editor.session;
    return (timeline && findClip(timeline, this.clipId)?.clip) ?? undefined;
  }

  #heldAt(param: Param): number | undefined {
    return this.#held?.name === param.name ? this.#held.at : undefined;
  }
}
