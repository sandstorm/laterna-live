// The APC mini mk2 as Laterna uses it: what each part does, and how it lights in an example. The truth is
// player/crates/laterna-control-apc/src/layout/ (grid.rs, input.rs, leds.rs): change this with it.

/** A part of the device the help explains. */
export interface HelpEntry {
  readonly id: string;
  readonly title: string;
  readonly text: string;
}

/** The colours the APC's pads light in. */
export type PadColour = "red" | "green" | "blue" | "white" | "grey" | "purple" | "orange";

/** A pad's light: off, or a colour at full brightness or dimmed. */
export type PadLight = { readonly colour: PadColour; readonly dim: boolean } | null;

/** What the parts do, in the order the help lists them. */
export const APC_MAP: readonly HelpEntry[] = [
  { id: "bank", title: "Banks", text: "Row 1. Picks the bank the columns play. Red: a scene of it is on air. Green: one comes next. White: else. The bank shown bright, the others dim; an empty one dark." },
  { id: "sel", title: "SEL", text: "Row 2. The scene the faders and presets work on: blue. Again: none. A press in rows 3 to 6 selects too." },
  { id: "dsk1", title: "DSK 1", text: "Row 3. Arms the scene as key 1. Green: comes with the next take. Red: on air. Blinking red: goes with the next take. CUT or AUTO takes it." },
  { id: "dsk2", title: "DSK 2", text: "Row 4. The same for key 2." },
  { id: "pgm", title: "PGM", text: "Row 5. Straight on air. Red: on program." },
  { id: "pvw", title: "PVW", text: "Row 6. Cues on preview. Green: on preview." },
  { id: "presets", title: "Presets", text: "Rows 7 and 8: the SEL scene's presets 1 to 14. Press: recall. Hold 0.6 s, or Shift + press: store (white while held). Blue: holds one." },
  { id: "random", title: "Randomize", text: "Row 7, last pad. New random values for the SEL scene." },
  { id: "reset", title: "Reset", text: "Row 8, last pad. The SEL scene's defaults." },
  { id: "me", title: "ME 1, ME 2", text: "Which ME the APC plays. Lit: this one." },
  { id: "dsk-auto", title: "DSK AUTO", text: "Beside the DSK rows. Mixes the key on or off. Lit: on air. Blinking: goes with the next take." },
  { id: "tap", title: "TAP", text: "Tap tempo. Lit on the beat." },
  { id: "cut", title: "CUT", text: "PVW to program at once. Lit: something on PVW." },
  { id: "auto", title: "AUTO", text: "Mixes PVW to program. Blinks while it mixes." },
  { id: "shift", title: "Shift", text: "Held: columns 9 to 16 of the bank and sliders 9 to 16 of the SEL scene; fader 9 is brightness; a preset pad stores." },
  { id: "modes", title: "Fader modes", text: "Over each fader. Press: its value is fixed, follows the beat, follows the sound, in turn. Dark: fixed. Lit: beat. Blinking: sound." },
  { id: "faders", title: "Faders 1–8", text: "The SEL scene's first eight sliders (Shift: 9 to 16), numbers and colours. A fader takes over once it reaches the value (pickup); the page shows where it stands." },
  { id: "t-bar", title: "Fader 9", text: "T-bar: mixes PVW to program. Shift: the ME's brightness." },
  { id: "free", title: "Unused", text: "Does nothing. No FTB on the APC: a stray press must not black out the show." },
];

/** The rows of pads, top to bottom. */
const ROWS = ["bank", "sel", "dsk1", "dsk2", "pgm", "pvw", "presets", "presets"];
/** The row labels drawn beside the pads. */
export const ROW_LABELS: readonly string[] = ["BANK", "SEL", "DSK 1", "DSK 2", "PGM", "PVW", "PRESET", "PRESET"];

/** The part of the pad in `row` (0 at the top) and `col` (0 at the left). */
export function padPart(row: number, col: number): string {
  if (row === 6 && col === 7) return "random";
  if (row === 7 && col === 7) return "reset";
  return ROWS[row];
}

/** A round button: its part, Laterna's label, the label printed on the device, and whether it is lit in the example. */
export interface ApcButton {
  readonly part: string;
  readonly label: string;
  readonly printed: string;
  readonly lit: boolean;
}

/** The round buttons right of the pads, top to bottom. */
export const SIDE_BUTTONS: readonly ApcButton[] = [
  { part: "me", label: "ME 1", printed: "CLIP STOP", lit: true },
  { part: "me", label: "ME 2", printed: "SOLO", lit: false },
  { part: "dsk-auto", label: "DSK 1 AUTO", printed: "MUTE", lit: true },
  { part: "dsk-auto", label: "DSK 2 AUTO", printed: "REC ARM", lit: false },
  { part: "free", label: "", printed: "SELECT", lit: false },
  { part: "tap", label: "TAP", printed: "DRUM", lit: true },
  { part: "cut", label: "CUT", printed: "NOTE", lit: true },
  { part: "auto", label: "AUTO", printed: "STOP ALL", lit: true },
];

/** The round buttons over the faders 1 to 8, left to right. */
export const MODE_BUTTONS: readonly ApcButton[] = ["VOLUME", "PAN", "SEND", "DEVICE", "▲", "▼", "◀", "▶"].map((printed, k) => ({ part: "modes", label: "", printed, lit: k === 0 }));

/** An example as the device lights: bank 1 shown with its scene 2 on program, 4 on preview, 6 in key 1 on air and 7 armed
 *  for key 2; scene 3 selected, with presets 1 to 3 and 8. Upper case bright, lower case dim; R G B W red, green, blue,
 *  white; - grey; P purple, O orange; . off. */
const EXAMPLE = [
  "Rwwww...",
  "--B-----",
  "-----R--",
  "------G-",
  "-R------",
  "---G----",
  "BBB....P",
  "B......O",
];

const COLOURS: Record<string, PadColour> = { r: "red", g: "green", b: "blue", w: "white", "-": "grey", p: "purple", o: "orange" };

/** How the pad in `row` and `col` lights in the example. */
export function exampleLight(row: number, col: number): PadLight {
  const code = EXAMPLE[row][col];
  const colour = COLOURS[code.toLowerCase()];
  if (!colour) return null;
  return { colour, dim: code !== "-" && code === code.toLowerCase() };
}
