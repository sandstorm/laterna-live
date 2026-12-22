import type { TrackTarget } from "../../../generated/index.ts";
import { sceneIdsInBanks } from "../../../core/banks/banks.ts";
import { sceneToAdd } from "../library/scene-tile.ts";
import { newClip } from "../model/dragging/clip-drag.ts";
import { SourceTape } from "../model/navigation/source-tape.ts";
import { withFittingDissolves } from "../model/tracks/dissolves.ts";
import { endOf } from "../model/tracks/room.ts";
import { freshId } from "../model/tracks/placing.ts";
import { withSourceClip, type SourceEdit } from "../model/tracks/source-edits.ts";
import type { Editor } from "./editor.ts";
import { NO_MARKS, type Source } from "./view-state.ts";

/** How often the source playhead moves on while it plays (ms). */
const PLAY_TICK_MS = 100;

/**
 * Source mode, as in Resolve's cut page: the source tape (`SourceTape`, the ME's scenes 8 s each) with a playhead and In and Out;
 * the scene under the playhead is the source, with a preset, on PVW. An edit puts the clip from In to Out into the timeline at the
 * playhead (or into the timeline's In–Out).
 */
export class SourceDeck {
  readonly #editor: Editor;
  #playing: ReturnType<typeof setInterval> | undefined;

  constructor(editor: Editor) {
    this.#editor = editor;
  }

  get source(): Source | null {
    return this.#editor.view.now.source;
  }

  /** The scenes of the active ME's bank, in its columns (null: an empty one). */
  get bank(): (string | null)[] {
    const { show } = this.#editor;
    return sceneIdsInBanks(show.state, show.activeMe)[show.activeMe.bank] ?? [];
  }

  /** The scenes of all of the active ME's banks, one after the other. */
  get tape(): SourceTape {
    const { show } = this.#editor;
    return new SourceTape(sceneIdsInBanks(show.state, show.activeMe).flat().filter((id): id is string => id !== null));
  }

  get isPlaying(): boolean {
    return this.#playing !== undefined;
  }

  /** Source mode on: the tape at the selected clip's scene, else at the bank's first. Off: the timeline is on PVW again. */
  turn(on: boolean): void {
    if (!on) return this.#off();
    if (this.source) return;
    const { selected } = this.#editor;
    const scene = selected?.clip.scene ?? this.bank.find((id) => id !== null);
    const at = scene ? this.tape.startOf(scene) : null;
    if (at !== null) this.#moveTo(at, { in: null, out: null }, selected?.clip.preset);
  }

  /** The scene in `column` of the bank; the one that is the source already: its next preset. */
  pick(column: number): void {
    const scene = this.bank[column];
    if (!scene) return this.#editor.say(`column ${column + 1}: no scene`);
    const now = this.source;
    if (now?.scene === scene) return this.#editor.view.change({ source: { ...now, preset: this.#nextPreset(now) } });
    const at = this.tape.startOf(scene);
    if (at !== null) this.#moveTo(at, { in: null, out: null });
  }

  /** The source playhead `seconds` on (back: negative). */
  moveBy(seconds: number): void {
    const { source } = this;
    if (source) this.moveTo(source.at + seconds);
  }

  moveTo(at: number): void {
    if (this.source) this.#moveTo(at, this.source, this.source.preset);
  }

  /** In or Out at the source playhead. */
  mark(which: "in" | "out"): void {
    const { source } = this;
    if (source) this.#editor.view.change({ source: { ...source, [which]: source.at } });
  }

  /** In or Out (at the playhead when not set) `seconds` later: TRIM IN / TRIM OUT in Source mode. */
  moveMark(which: "in" | "out", seconds: number): void {
    const { source } = this;
    if (source) this.#editor.view.change({ source: { ...source, [which]: this.tape.clamp((source[which] ?? source.at) + seconds) } });
  }

  clearMarks(): void {
    const { source } = this;
    if (source) this.#editor.view.change({ source: { ...source, in: null, out: null } });
  }

  /** The source playhead runs as the time goes, or stops. */
  playOrStop(): void {
    if (this.#playing !== undefined) return this.#stop();
    this.#playing = setInterval(() => {
      const before = this.source?.at;
      this.moveBy(PLAY_TICK_MS / 1000);
      if (this.source?.at === before) this.#stop();
    }, PLAY_TICK_MS);
  }

  /** The source's clip into the timeline as `edit` says, selected; the playhead after it. */
  put(edit: SourceEdit): void {
    const { source } = this;
    const { session, view, show } = this.#editor;
    const now = session.timeline;
    const clip = source && this.tape.clip(source);
    if (!source || !clip || !now) return;
    const { marks } = view.now;
    const length = marks.in !== null && marks.out !== null && marks.out > marks.in ? marks.out - marks.in : clip.length;
    const preset = clip.scene === source.scene ? source.preset : undefined;
    const place = { ...this.#place(), at: marks.in ?? this.#editor.playhead };
    const id = freshId(now);
    let end = place.at;
    session.change((before) => {
      const made = newClip(before, id, sceneToAdd(show.state, clip.scene, preset));
      const put = withSourceClip(made.timeline, { ...made.clip, length }, edit, place);
      end = endOf(put.clip);
      return withFittingDissolves(put.timeline);
    });
    view.change({ clip: id, song: null, keyframe: null, dissolve: null, marks: NO_MARKS, source: { ...source, in: null, out: null } });
    this.#editor.noteEdit(end);
    this.#editor.seek(end);
  }

  #off(): void {
    this.#stop();
    if (this.source) this.#editor.view.change({ source: null });
    this.#editor.cue();
  }

  #stop(): void {
    clearInterval(this.#playing);
    this.#playing = undefined;
  }

  /** The selected clip's track, else the active ME's background; above it the ME's first key. */
  #place(): { target: TrackTarget; above: TrackTarget | null } {
    const target = this.#editor.editTarget;
    const me = this.#editor.show.state.live.mes.find(({ name }) => name === target.me);
    const above = target.dsk === undefined && me?.dsks.length ? { me: target.me, dsk: 0 } : null;
    return { target, above };
  }

  /** The playhead at `at` with these marks; another scene under it goes on PVW (with its first preset). */
  #moveTo(at: number, marks: { in: number | null; out: number | null }, preset?: number): void {
    const { tape } = this;
    const clamped = tape.clamp(at);
    const scene = tape.sceneAt(clamped);
    if (!scene) return;
    const isOther = scene !== this.source?.scene;
    this.#editor.view.change({ source: { scene, preset: isOther && this.source ? undefined : preset, at: clamped, in: marks.in, out: marks.out } });
    if (!isOther) return;
    const { show } = this.#editor;
    show.send({ me: show.state.show.activeMe, do: "cue", scene });
  }

  #nextPreset(source: Source): number | undefined {
    const { session, show } = this.#editor;
    const own = session.timeline?.presets[source.scene];
    const slots = Object.keys(own ?? sceneToAdd(show.state, source.scene).presets).map(Number).sort((a, b) => a - b);
    if (!slots.length) return undefined;
    return slots[(slots.indexOf(source.preset ?? slots[0]) + 1) % slots.length];
  }
}
