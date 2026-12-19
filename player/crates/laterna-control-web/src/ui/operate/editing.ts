// The control in hand (state updates leave it alone), and values sent at most once a frame per control.
import type { ParamValue } from "../generated/index.ts";
import { message } from "./link.ts";

/** the control being dragged or typed in (its name): state updates leave it alone */
export let editing: string | null = null;
export function stopEditing(): void {
  editing = null;
}
/** Control `name` is being dragged or typed in. */
export function startEditing(name: string): void {
  editing = name;
}
/** Control `name` is let go (another one may be held by then). */
export function doneEditing(name: string): void {
  if (editing === name) editing = null;
}

/** The handlers that mark control `name` as being edited while its input is touched or focused: spread into the
 *  input's template (`<input ${whileEditing(name)}>`). */
export function whileEditing(name: string) {
  const done = () => doneEditing(name);
  const start = () => startEditing(name);
  return { onpointerdown: start, onfocus: start, onpointerup: done, onpointercancel: done, onblur: done };
}

type Sent = Parameters<typeof message>[0];
const pendingValues = new Map<string, Sent>();
let sendFrame = 0;

/** Sends `m` with the next frame; another one for the same `key` before then replaces it. */
export function sendSoon(key: string, m: Sent): void {
  pendingValues.set(key, m);
  if (sendFrame) return;
  sendFrame = requestAnimationFrame(() => {
    sendFrame = 0;
    for (const pending of pendingValues.values()) message(pending);
    pendingValues.clear();
  });
}

/** Sets control `name` of scene `id` to `value` (with the next frame). */
export function setParam(id: string, name: string, value: ParamValue): void {
  sendSoon(id + "\n" + name, { param: { id, name, value } });
}
