// The DaVinci Resolve Speed Editor in the Timelines screen: what its keys do (SPEED_EDITOR_MAP, the one table to change
// when the keys change) and where they are on the device (SPEED_EDITOR_KEYS). A key the map does not name does nothing.

/** What the keys work on: SOURCE or TIMELINE. */
export type SpeedEditorMode = "source" | "timeline";

/** Keys that do one thing: what in each mode (null: nothing there). */
export interface SpeedEditorFunction {
  readonly id: string;
  readonly title: string;
  readonly keys: readonly string[];
  readonly source: string | null;
  readonly timeline: string | null;
}

const BOTH = (text: string) => ({ source: text, timeline: text });
const CAMS = ["CAM1", "CAM2", "CAM3", "CAM4", "CAM5", "CAM6", "CAM7", "CAM8", "CAM9"];

/** The key map, in the order the help lists it: what extensions/speed-editor (model/key-map.ts) does with each key. A key works on the
 *  page that has the Timelines screen with a timeline open; of two such pages the one used last. */
export const SPEED_EDITOR_MAP: readonly SpeedEditorFunction[] = [
  { id: "mode", title: "SOURCE / TIMELINE", keys: ["SOURCE", "TIMELINE"], ...BOTH("SOURCE: the selected clip's scene, else the bank's first, is the source, on PVW. TIMELINE: the timeline back on PVW.") },
  { id: "jog-mode", title: "SHTL / JOG / SCRL", keys: ["SHTL", "JOG", "SCRL"], ...BOTH("What the wheel does. SHTL: runs, faster the further it is turned. JOG: frame by frame. SCRL: fast. Lit: the one on; none while it edits.") },
  { id: "wheel", title: "Wheel", keys: ["WHEEL"], source: "Steps through the active ME's scenes, bank after bank.", timeline: "Moves the playhead. After TRIM, ROLL, SLIP or TRANS DUR: changes that, one undo step per turn." },
  { id: "cams", title: "CAM 1–9", keys: CAMS, source: "The bank's scenes 1 to 9 as the source, on PVW. Again: its next preset. Lit: the source.", timeline: "Picks the source, as in SOURCE." },
  { id: "play", title: "STOP/PLAY", keys: ["STOP/PLAY"], ...BOTH("Plays the timeline from the playhead, or stops. While shuttling: stops the shuttle.") },
  { id: "marks", title: "IN / OUT", keys: ["IN", "OUT"], source: "Pressed while the source plays: In to Out is its clip's length (else 8 s).", timeline: "In and Out at the playhead: the next source fills them." },
  { id: "esc", title: "ESC", keys: ["ESC"], ...BOTH("Clears the marks; the wheel moves the playhead again.") },
  { id: "insert", title: "SMART INSRT", keys: ["SMART INSRT"], source: "Puts the source in at the edit nearest the playhead; later clips move on.", timeline: null },
  { id: "append", title: "APPND", keys: ["APPND"], source: "Puts the source after the last clip of the track.", timeline: null },
  { id: "ripple-overwrite", title: "RIPL O/WR", keys: ["RIPL O/WR"], source: "Replaces the clip at the playhead; later clips move.", timeline: null },
  { id: "source-overwrite", title: "SRC O/WR", keys: ["SRC O/WR"], source: "Puts the source over what is at the playhead (or at In).", timeline: null },
  { id: "place-on-top", title: "PLACE ON TOP", keys: ["PLACE ON TOP"], source: "Puts the source on the ME's first key track, at the playhead.", timeline: null },
  { id: "trim", title: "TRIM IN / TRIM OUT", keys: ["TRIM IN", "TRIM OUT"], source: null, timeline: "Then the wheel moves the start or end of the selected clip (else the one at the playhead); later clips follow. Again: back." },
  { id: "roll", title: "ROLL", keys: ["ROLL"], source: null, timeline: "Then the wheel moves the edit nearest the playhead: one clip ends, the next starts there." },
  { id: "slip", title: "SLIP SRC / SLIP DEST", keys: ["SLIP SRC", "SLIP DEST"], source: null, timeline: "Then the wheel moves the clip's keyframes inside it (SRC), or the clip between its neighbours (DEST)." },
  { id: "split", title: "SPLIT", keys: ["SPLIT"], source: null, timeline: "Cuts the selected clip, else all clips, at the playhead." },
  { id: "ripple-delete", title: "RIPL DEL", keys: ["RIPL DEL"], source: null, timeline: "Deletes the selected clip, else the one at the playhead; the gap closes." },
  { id: "snap", title: "SNAP", keys: ["SNAP"], source: null, timeline: "Edges and beats attract; dissolves count in quarter beats. Lit: on." },
  { id: "full-view", title: "FULL VIEW", keys: ["FULL VIEW"], source: null, timeline: "Fits the whole timeline." },
  { id: "close-up", title: "CLOSE UP", keys: ["CLOSE UP"], source: null, timeline: "Fits the selected clip." },
  { id: "transitions", title: "CUT / DIS / SMTH CUT / TRANS", keys: ["CUT", "DIS", "SMTH CUT", "TRANS"], source: null, timeline: "The selected dissolve, else the edit nearest the playhead: a cut, a dissolve (DIS, TRANS) or a 2-frame one. Lit: CUT or DIS, what it is." },
  { id: "transition-length", title: "TRANS DUR", keys: ["TRANS DUR"], source: null, timeline: "Then the wheel makes that dissolve longer or shorter: quarter beats with SNAP, else frames." },
];

/** What `key` does in `mode`, or null. */
export function keyFunction(key: string, mode: SpeedEditorMode): { id: string; text: string } | null {
  const entry = SPEED_EDITOR_MAP.find(({ keys }) => keys.includes(key));
  const text = entry?.[mode];
  return entry && text ? { id: entry.id, text } : null;
}

/** The entries that do something in `mode`, for the help's list. */
export function entriesFor(mode: SpeedEditorMode): { id: string; title: string; text: string }[] {
  return SPEED_EDITOR_MAP.flatMap(({ id, title, [mode]: text }) => (text ? [{ id, title, text }] : []));
}

/** A key on the device: its place in key widths from the top left of its block. */
export interface SpeedEditorKey {
  readonly key: string;
  readonly block: "edit" | "middle" | "right";
  readonly x: number;
  readonly y: number;
  readonly w?: number;
  readonly h?: number;
  /** It has a light. */
  readonly led?: boolean;
}

function row(block: SpeedEditorKey["block"], y: number, keys: string[], more: Partial<SpeedEditorKey> = {}): SpeedEditorKey[] {
  const w = more.w ?? 1;
  return keys.map((key, k) => ({ key, block, x: k * w, y, ...more }));
}

const LEDS = new Set(["CLOSE UP", "CUT", "DIS", "SMTH CUT", "TRANS", "SNAP", ...CAMS, "LIVE O/WR", "VIDEO ONLY", "AUDIO ONLY", "SHTL", "JOG", "SCRL"]);

/** Every key as on the device: the edit keys on the left, the function and camera keys in the middle, the wheel at the right. */
export const SPEED_EDITOR_KEYS: readonly SpeedEditorKey[] = [
  ...row("edit", 0, ["SMART INSRT", "APPND", "RIPL O/WR"]),
  ...row("edit", 1, ["CLOSE UP", "PLACE ON TOP", "SRC O/WR"]),
  ...row("edit", 2, ["IN", "OUT"], { w: 1.5 }),
  ...row("edit", 3, ["TRIM IN", "TRIM OUT", "ROLL"]),
  ...row("edit", 4, ["SLIP SRC", "SLIP DEST", "TRANS DUR"]),
  ...row("edit", 5, ["CUT", "DIS", "SMTH CUT"], { h: 1.25 }),
  ...row("middle", 0, ["ESC", "SYNC BIN", "AUDIO LEVEL", "FULL VIEW"]),
  ...row("middle", 1, ["TRANS", "SPLIT", "SNAP", "RIPL DEL"]),
  ...row("middle", 2, ["CAM7", "CAM8", "CAM9", "LIVE O/WR"]),
  ...row("middle", 3, ["CAM4", "CAM5", "CAM6", "VIDEO ONLY"]),
  ...row("middle", 4, ["CAM1", "CAM2", "CAM3", "AUDIO ONLY"]),
  ...row("middle", 5, ["STOP/PLAY"], { w: 4, h: 1.25 }),
  ...row("right", 0, ["SOURCE", "TIMELINE"], { w: 1.5 }),
  ...row("right", 1, ["SHTL", "JOG", "SCRL"]),
  { key: "WHEEL", block: "right" as const, x: 0, y: 2, w: 3, h: 3.25 },
].map((key): SpeedEditorKey => (LEDS.has(key.key) ? { ...key, led: true } : key));

/** Lights in the example picture of each mode. */
export const EXAMPLE_LIT: Record<SpeedEditorMode, readonly string[]> = {
  source: ["JOG", "CAM3"],
  timeline: ["JOG", "DIS", "SNAP"],
};

/** A key's label in at most two lines: the last word alone when it has three. */
export function labelLines(label: string): string[] {
  const words = label.split(" ");
  if (words.length < 2) return [label];
  const cut = words.length === 2 ? 1 : words.length - 1;
  return [words.slice(0, cut).join(" "), words.slice(cut).join(" ")];
}
