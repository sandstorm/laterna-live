// The test image: the outputs show it as long as it is asked for again and again (all of them, or the one whose
// IDENTIFY is held).
import { byId, post } from "../common.ts";
import type { IdentifyRequestJson } from "../generated/index.ts";
import { outputKey } from "./model.ts";
import { setup } from "./state.ts";
import { title } from "./words.ts";

/** all outputs show it */
let allOutputs = false;
/** the key of the output whose IDENTIFY is held: it flashes */
let held: string | null = null;
let askAgain: ReturnType<typeof setInterval> | undefined;

export function testingAll(): boolean {
  return allOutputs;
}

/** Asks the outputs that show the test image (once; it fades unless asked again). */
function ask(): void {
  const shown = setup.draft.filter((r) => r.open && (allOutputs || outputKey(r) === held));
  const outputs: IdentifyRequestJson["outputs"] = shown.map((r) => {
    const [, name, sub] = title(r);
    const connection = r.decklink !== undefined ? `${sub} ${r.decklink.split(":").slice(1).join(" ")}` : sub;
    return { output: r, lines: [name, connection], flash: outputKey(r) === held };
  });
  post("/api/identify", { outputs } satisfies IdentifyRequestJson).catch(() => {});
}

/** The test image on all outputs (`all`) and/or the one with key `hold`, from now on. */
export function identify(all: boolean, hold: string | null): void {
  allOutputs = all;
  held = hold;
  clearInterval(askAgain);
  if (all || hold !== null) askAgain = setInterval(ask, 600);
  ask();
  byId("testall").classList.toggle("on", all);
}

byId("testall").onclick = () => identify(!allOutputs, null);
for (const name of ["pointerup", "pointercancel", "blur"]) {
  window.addEventListener(name, () => {
    if (held !== null) identify(allOutputs, null);
  });
}
