import type { SpeedEditorKey } from "../../../generated/index.ts";
import type { Deck } from "./key-map.ts";

/** What the Timelines editor shows now, as far as the lights tell it (the timeline extension's `timeline.facts`). */
export interface EditingFacts {
  readonly isOpen: boolean;
  readonly snaps: boolean;
  readonly playing: boolean;
  /** Source mode: the source's column in the bank (null: in another one); null: Timeline mode */
  readonly source: { readonly column: number | null } | null;
  /** how the clip comes in at the cut nearest the playhead */
  readonly cut: "cut" | "dissolve" | null;
}

const CAMS: readonly SpeedEditorKey[] = ["cam1", "cam2", "cam3", "cam4", "cam5", "cam6", "cam7", "cam8", "cam9"];

/** The keys that light: the wheel's way of moving the playhead (none while it edits), SNAP, the cut at the playhead, the source's CAM. */
export function lights(deck: Deck, facts: EditingFacts | null): SpeedEditorKey[] {
  if (!facts?.isOpen) return [];
  const column = facts.source?.column;
  return [
    ...(deck.wheel === deck.navigation ? [deck.navigation] : []),
    ...(facts.snaps ? (["snap"] as const) : []),
    ...(facts.cut ? [facts.cut] : []),
    ...(column != null && column < CAMS.length ? [CAMS[column]] : []),
  ];
}
