import type { TrackTarget } from "../../../generated/index.ts";
import { sceneIdsInBanks } from "../../../core/banks/banks.ts";
import { sceneToAdd } from "../library/scene-tile.ts";
import { newClip } from "../model/dragging/clip-drag.ts";
import { withFittingDissolves } from "../model/tracks/dissolves.ts";
import { endOf } from "../model/tracks/room.ts";
import { freshId } from "../model/tracks/placing.ts";
import { withSourceClip, type SourceEdit } from "../model/tracks/source-edits.ts";
import type { Editor } from "./editor.ts";
import { NO_MARKS, type Source } from "./view-state.ts";

/** How long a clip from the source is without marks (seconds). */
const NEW_LENGTH = 8;

/**
 * Source mode, as in Resolve's cut page: a scene with a preset is the source, on PVW while it is chosen; In and Out while it plays
 * say how long its clip is; an edit puts it into the timeline at the playhead (or into the timeline's In–Out).
 */
export class SourceDeck {
  readonly #editor: Editor;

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

  /** Source mode on: the selected clip's scene, else the bank's first, is the source. Off: the timeline is on PVW again. */
  turn(on: boolean): void {
    if (!on) {
      if (this.source) this.#editor.view.change({ source: null });
      this.#editor.cue();
      return;
    }
    if (this.source) return;
    const scene = this.#editor.selected?.clip.scene ?? this.bank.find((id) => id !== null);
    if (scene) this.#choose({ scene, preset: this.#editor.selected?.clip.preset, inAt: null, length: null });
  }

  /** The scene in `column` of the bank; the one that is the source already: its next preset. */
  pick(column: number): void {
    const scene = this.bank[column];
    if (!scene) return this.#editor.say(`column ${column + 1}: no scene`);
    const now = this.source;
    if (now?.scene === scene) return this.#editor.view.change({ source: { ...now, preset: this.#nextPreset(now) } });
    this.#choose({ scene, inAt: null, length: null });
  }

  /** The scene `by` places on among those of all banks. */
  step(by: number): void {
    const { show } = this.#editor;
    const all = sceneIdsInBanks(show.state, show.activeMe).flat().filter((id): id is string => id !== null);
    if (!all.length) return;
    const at = Math.max(0, all.indexOf(this.source?.scene ?? ""));
    this.#choose({ scene: all[(((at + by) % all.length) + all.length) % all.length], inAt: null, length: null });
  }

  markIn(): void {
    const { source } = this;
    if (source) this.#editor.view.change({ source: { ...source, inAt: performance.now(), length: null } });
  }

  markOut(): void {
    const { source } = this;
    if (source?.inAt != null) this.#editor.view.change({ source: { ...source, length: Math.max(0.2, (performance.now() - source.inAt) / 1000) } });
  }

  /** The source's clip into the timeline as `edit` says, selected; the playhead after it. */
  put(edit: SourceEdit): void {
    const { source } = this;
    const { session, view, show } = this.#editor;
    const now = session.timeline;
    if (!source || !now) return;
    const { marks } = view.now;
    const length = marks.in !== null && marks.out !== null && marks.out > marks.in ? marks.out - marks.in : (source.length ?? NEW_LENGTH);
    const place = { ...this.#place(), at: marks.in ?? this.#editor.playhead };
    const id = freshId(now);
    let end = place.at;
    session.change((before) => {
      const made = newClip(before, id, sceneToAdd(show.state, source.scene, source.preset));
      const put = withSourceClip(made.timeline, { ...made.clip, length }, edit, place);
      end = endOf(put.clip);
      return withFittingDissolves(put.timeline);
    });
    view.change({ clip: id, song: null, keyframe: null, dissolve: null, marks: NO_MARKS });
    this.#editor.seek(end);
  }

  /** The selected clip's track, else the active ME's background; above it the ME's first key. */
  #place(): { target: TrackTarget; above: TrackTarget | null } {
    const target = this.#editor.editTarget;
    const me = this.#editor.show.state.live.mes.find(({ name }) => name === target.me);
    const above = target.dsk === undefined && me?.dsks.length ? { me: target.me, dsk: 0 } : null;
    return { target, above };
  }

  #choose(source: Source): void {
    this.#editor.view.change({ source });
    const { show } = this.#editor;
    show.send({ me: show.state.show.activeMe, do: "cue", scene: source.scene });
  }

  #nextPreset(source: Source): number | undefined {
    const { session, show } = this.#editor;
    const own = session.timeline?.presets[source.scene];
    const slots = Object.keys(own ?? sceneToAdd(show.state, source.scene).presets).map(Number).sort((a, b) => a - b);
    if (!slots.length) return undefined;
    return slots[(slots.indexOf(source.preset ?? slots[0]) + 1) % slots.length];
  }
}
