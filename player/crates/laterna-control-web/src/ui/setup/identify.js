// The test image: the outputs show it as long as it is asked for again and again (all of them, or the one whose
// IDENTIFY is held).
import { $, post } from "../common.js";
import { key } from "./model.js";
import { draft, title } from "./state.js";

/** all outputs show it */
export let testAll = false;
let held = null, testTimer = null; // held: the key of the output whose IDENTIFY is pressed, it flashes
function ask() {
  const rs = draft.filter((r) => r.on && (testAll || key(r) === held));
  const outputs = rs.map((r) => { const [, name, sub] = title(r); return { output: r, lines: [name, r.decklink !== undefined ? `${sub} ${r.decklink.split(":").slice(1).join(" ")}` : sub], flash: key(r) === held }; });
  post("/api/identify", { outputs }).catch(() => {});
}
export function test(all, hold) {
  testAll = all;
  held = hold;
  clearInterval(testTimer);
  if (all || hold !== null) testTimer = setInterval(ask, 600);
  ask();
  $("testall").classList.toggle("on", all);
}
$("testall").onclick = () => test(!testAll, null);
for (const n of ["pointerup", "pointercancel", "blur"]) window.addEventListener(n, () => { if (held !== null) test(testAll, null); });
