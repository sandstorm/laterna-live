// An output's brightness (trim, after the ME's): in effect at once, while dragging too (no apply needed), at most
// every 150 ms.
import { byId, html, classes, postJson } from "../common.ts";
import type { RouteAsked, RoutingReply } from "../generated/index.ts";
import { copyRoutes, outputKey } from "./model.ts";
import { setup, title } from "./state.ts";

/** the output whose brightness is being dragged (its key): the drag is one step to undo */
let trimDragged: string | null = null;
let trimSentAt = 0;
let trimTimer: ReturnType<typeof setTimeout> | undefined;

/** Sends the routing in effect with this trim (other edits stay a draft). */
async function sendTrim(): Promise<void> {
  trimSentAt = Date.now();
  try {
    const answer = await postJson<RoutingReply>("/api/outputs", { routes: setup.applied.map((a) => ({ ...a })), trim: true });
    byId("msg").textContent = answer.ok ? "" : "brightness not applied: " + answer.error;
  } catch {
    byId("msg").textContent = "switcher not reachable";
  }
}

/** A new brightness of output `i` while it is dragged. */
function setTrim(r: RouteAsked, i: number, trim: number): void {
  if (trimDragged !== outputKey(r)) {
    trimDragged = outputKey(r);
    setup.undo.push({ routes: copyRoutes(setup.applied), what: `${title(r)[1]}: brightness` });
    byId<HTMLButtonElement>("undo").disabled = false;
  }
  setup.draft[i].trim = trim;
  const applied = setup.applied.find((x) => outputKey(x) === outputKey(r));
  if (applied) applied.trim = trim;
  clearTimeout(trimTimer);
  const wait = 150 - (Date.now() - trimSentAt);
  if (wait <= 0) sendTrim();
  else trimTimer = setTimeout(sendTrim, wait);
}

/** An output's brightness slider. (Its handlers find the label through the event: a morph keeps the element that is
 *  in the page, not this one.) */
export function brightnessControl(r: RouteAsked, i: number): HTMLElement {
  const trim = r.trim ?? 1;
  const shown = (t: number) => `${Math.round(t * 100)}%`;
  const drag = (ev: Event) => {
    const range = ev.currentTarget as HTMLInputElement;
    const t = Number(range.value);
    range.nextElementSibling!.textContent = shown(t);
    range.parentElement!.classList.toggle("low", t < 0.995);
    setTrim(r, i, t);
  };
  const release = () => {
    clearTimeout(trimTimer);
    trimDragged = null;
    sendTrim();
  };
  return html`<label class=${classes("trim", trim < 0.995 && "low")}>brightness<input type="range" min="0" max="1" step="0.01"
    value=${trim} oninput=${drag} onchange=${release}><b>${shown(trim)}</b></label>`;
}
