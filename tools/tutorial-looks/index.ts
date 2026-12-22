// The audio looks of the showcase (16n and on), in the order they appear in the show. One file per idea; a file may
// hold several looks (variants of one idea). tools/tutorial-show.ts makes a patch of each (audioLook).
import type { Look } from "./look.ts";
import { LOOKS as ripple } from "./ripple.ts";
import { LOOKS as halftoneGlow } from "./halftone-glow.ts";
import { LOOKS as lightTorus } from "./light-torus.ts";
import { LOOKS as lightLetters } from "./light-letters.ts";
import { LOOKS as glass } from "./glass.ts";
import { LOOKS as lightLines } from "./light-lines.ts";
import { LOOKS as tiles } from "./tiles.ts";
import { LOOKS as soundRing } from "./sound-ring.ts";
import { LOOKS as wireframeN } from "./wireframe-n.ts";

export const LOOKS: Look[] = [...ripple, ...halftoneGlow, ...lightTorus, ...lightLetters, ...glass, ...lightLines, ...tiles, ...soundRing, ...wireframeN];
