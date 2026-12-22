import type { Disposable } from "../../core/disposable/disposable.ts";
import type { Actions } from "../../hosts/actions/actions.ts";
import type { Editor } from "./editor/editor.ts";
import type { WheelEdit } from "./editor/wheel-edits.ts";
import type { SourceEdit } from "./model/tracks/source-edits.ts";
import { dissolveOf } from "./model/tracks/dissolves.ts";

/** What the editor shows now, for the lights of a controller (`timeline.facts`). */
export interface EditingFacts {
  /** a timeline is open (and the Timelines screen shown) */
  readonly isOpen: boolean;
  readonly snaps: boolean;
  readonly playing: boolean;
  /** Source mode: the source's column in the active ME's bank (null: it is in another bank); null: Timeline mode */
  readonly source: { readonly column: number | null } | null;
  /** the edit CUT, DIS and SMTH CUT change (the selected dissolve, else the edit nearest the playhead): a cut or a dissolve (null: none) */
  readonly cut: "cut" | "dissolve" | null;
}

/**
 * The actions of a video editor's keyboard (the Speed Editor's, see extensions/speed-editor): the playhead by seconds or by steps of
 * a wheel, marks, edits made while a key is held and the wheel turns, Source mode and its edits, the multiview's full view and the
 * review. `isShown`: whether the Timelines screen is shown.
 */
export function cutActions(actions: Actions, editor: Editor, { isShown, fitAll }: { isShown: () => boolean; fitAll: () => void }): Disposable[] {
  const all: [name: string, act: (...args: never[]) => void][] = [
    ["seekBy", (seconds: number) => editor.seekBy(seconds)],
    ["nudge", (steps: number, coarse: boolean, slow: boolean) => editor.navigation.nudge(steps, coarse, slow)],
    ["markIn", () => editor.mark("in")],
    ["markOut", () => editor.mark("out")],
    ["clearMarks", () => editor.clearMarks()],
    ["clearMark", (which: "in" | "out") => editor.clearMark(which)],
    ["holdWheelEdit", (edit: WheelEdit) => editor.wheel.hold(edit)],
    ["wheelEdit", (edit: WheelEdit, steps: number) => editor.wheel.turn(edit, steps)],
    ["endWheelEdit", () => editor.wheel.end()],
    ["rippleDelete", () => editor.rippleDelete()],
    ["splitOrJoin", () => editor.splitOrJoin()],
    ["fullView", () => editor.toggleFullView()],
    ["review", () => editor.review.start()],
    ["setTransition", () => editor.transitions.setUsual()],
    ["fitAll", fitAll],
    ["sourceMode", (on: boolean) => editor.deck.turn(on)],
    ["pickSource", (column: number) => editor.deck.pick(column)],
    ["putSource", (edit: SourceEdit) => editor.deck.put(edit)],
    ["facts", (reply: (facts: EditingFacts) => void) => reply(facts(editor, isShown()))],
  ];
  return all.map(([name, act]) => actions.register(`timeline.${name}`, act as (...args: unknown[]) => void));
}

function facts(editor: Editor, isShown: boolean): EditingFacts {
  const { view, session, deck } = editor;
  const { timeline } = session;
  const source = view.now.source;
  const edit = timeline && editor.transitions.changed;
  return {
    isOpen: isShown && view.now.scene !== null,
    snaps: view.now.snaps,
    playing: !!session.state?.playing,
    source: source && { column: nullIfMissing(deck.bank.indexOf(source.scene)) },
    cut: edit ? (dissolveOf(edit.clip) > 0 ? "dissolve" : "cut") : null,
  };
}

function nullIfMissing(index: number): number | null {
  return index < 0 ? null : index;
}
