// An output's brightness (trim, after the ME's): in effect at once, while dragging too (no apply needed), at most
// every 150 ms.
import { byId, html, classes, postJson } from "../common.ts";
import type { SetupRoute, RoutingReply, RoutingRequest } from "../generated/index.ts";
import { copyRoutes, outputKey } from "./model.ts";
import { setup } from "./state.ts";
import { title } from "./words.ts";

/** the output whose brightness is being dragged (its key): the drag is one step to undo */
let trimDragged: string | null = null;
let trimSentAt = 0;
let trimTimer: ReturnType<typeof setTimeout> | undefined;

/** Sends the routing in effect with this trim (other edits stay a draft). */
async function sendTrim(): Promise<void> {
  trimSentAt = Date.now();
  try {
    const answer = await postJson<RoutingReply>("/api/outputs", { routes: setup.applied.map((a) => ({ ...a })), trim: true } satisfies RoutingRequest);
    byId("msg").textContent = answer.ok ? "" : "brightness not applied: " + answer.error;
  } catch {
    byId("msg").textContent = "switcher not reachable";
  }
}

/** A new brightness of output `i` while it is dragged. */
function setTrim(output: SetupRoute, i: number, trim: number): void {
  if (trimDragged !== outputKey(output)) {
    trimDragged = outputKey(output);
    setup.undo.push({ routes: copyRoutes(setup.applied), what: `${title(output)[1]}: brightness` });
    byId<HTMLButtonElement>("undo").disabled = false;
  }
  setup.draft[i].trim = trim;
  const applied = setup.applied.find((x) => outputKey(x) === outputKey(output));
  if (applied) applied.trim = trim;
  clearTimeout(trimTimer);
  const wait = 150 - (Date.now() - trimSentAt);
  if (wait <= 0) sendTrim();
  else trimTimer = setTimeout(sendTrim, wait);
}

/** An output's brightness slider. (Its handlers find the label through the event: a morph keeps the element that is
 *  in the page, not this one.) */
export function brightnessControl(output: SetupRoute, i: number): HTMLElement {
  const trim = output.trim ?? 1;
  const shown = (brightness: number) => `${Math.round(brightness * 100)}%`;
  /** Dragged: the percentage beside it, and the brightness into effect. */
  const drag = (ev: Event) => {
    const slider = ev.currentTarget as HTMLInputElement;
    const brightness = Number(slider.value);
    slider.nextElementSibling!.textContent = shown(brightness);
    slider.parentElement!.classList.toggle("low", brightness < 0.995);
    setTrim(output, i, brightness);
  };
  /** Let go: one last send; the next drag is another step to undo. */
  const release = () => {
    clearTimeout(trimTimer);
    trimDragged = null;
    sendTrim();
  };
  return html`<label class=${classes("trim", trim < 0.995 && "low")}>brightness<input type="range" min="0" max="1" step="0.01"
    value=${trim} oninput=${drag} onchange=${release}><b>${shown(trim)}</b></label>`;
}
