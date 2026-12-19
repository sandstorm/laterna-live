// An ME's settings (name, size, keys, frame rate), a new ME, removing one: the show starts again with them.
import { byId, html, getJson, postJson } from "../common.ts";
import type { FrameRate, MeEdit, Outputs, Reply, SetupMe } from "../generated/index.ts";
import { framesPerSecond } from "./model.ts";
import { setup, info, load, setStatus } from "./state.ts";

const SIZES: [number, number][] = [
  [1920, 1080],
  [3840, 2160],
  [1280, 720],
  [1080, 1920],
];

/** the dialog's inputs, by their names */
interface MeInputs extends HTMLFormControlsCollection {
  name: HTMLInputElement;
  width: HTMLInputElement;
  height: HTMLInputElement;
  keys: HTMLInputElement;
  fps: HTMLInputElement;
}

/** The MEs as they are, to send back with one changed. */
function currentMes(): MeEdit[] {
  return info().mes.map((me) => {
    const configured = info().show?.mes.find((c) => c.name === me.name);
    return { was: me.name, name: me.name, width: me.size[0], height: me.size[1], keys: configured?.keys ?? null, fps: configured?.fps ?? null };
  });
}

/** A number field's number; null when it is empty. */
function numberOf(input: HTMLInputElement): number | null {
  return input.value === "" ? null : Number(input.value);
}

/** The frame rate typed; the one from before when it is that one still (show.json may have it as "60000/1001"). */
function typedFps(input: HTMLInputElement, before: FrameRate | null): FrameRate | null {
  const typed = numberOf(input);
  return before !== null && typed === framesPerSecond(before) ? before : typed;
}

/** Opens the settings of ME `me`, or (null) those of a new ME. Saving sends all MEs; the show starts again. */
export function openMeSettings(me: SetupMe | null): void {
  if (setup.sending) return;
  const dialog = byId<HTMLDialogElement>("me");
  const mes = currentMes();
  const index = me ? info().mes.indexOf(me) : -1;
  const now: MeEdit = me ? mes[index] : { was: null, name: `ME ${mes.length + 1}`, width: 1920, height: 1080, keys: null, fps: null };
  const removable = me !== null && mes.length > 1;

  /** A size button: fills width and height. */
  function setSize(width: number, height: number): void {
    inputs.width.value = String(width);
    inputs.height.value = String(height);
  }
  /** Save (the button or Enter in a field): this ME as typed, with the others unchanged. */
  function save(ev: SubmitEvent): void {
    ev.preventDefault();
    const edited: MeEdit = {
      was: now.was,
      name: inputs.name.value.trim(),
      width: numberOf(inputs.width),
      height: numberOf(inputs.height),
      keys: numberOf(inputs.keys),
      fps: typedFps(inputs.fps, now.fps),
    };
    sendMes(dialog, error, me ? mes.map((m, k) => (k === index ? edited : m)) : [...mes, edited]);
  }
  /** Remove ME: asks once more, then sends the MEs without this one. */
  function remove(ev: Event): void {
    const button = ev.currentTarget as HTMLButtonElement;
    if (button.textContent === "remove ME") button.textContent = `really remove ${me!.name} and its outputs?`;
    else sendMes(dialog, error, mes.filter((_, k) => k !== index));
  }

  const error = html`<div class="err"></div>`;
  const form = html<HTMLFormElement>`<form onsubmit=${save}>
    <h3>${me ? `Settings of ${me.name}` : "New ME"}</h3>
    <label>Name<input name="name" maxlength="24" value=${now.name}></label>
    <label>Width<input name="width" type="number" inputmode="decimal" value=${now.width ?? ""}></label>
    <label>Height<input name="height" type="number" inputmode="decimal" value=${now.height ?? ""}></label>
    <div class="sizes">${SIZES.map(([width, height]) => html`<button type="button" onclick=${() => setSize(width, height)}>${width}×${height}</button>`)}</div>
    <label>Keys<input name="keys" type="number" inputmode="decimal" value=${now.keys ?? 2}></label>
    <label>Frames per second<input name="fps" type="number" inputmode="decimal" placeholder=${`show: ${setup.fps.applied}`} value=${now.fps === null ? "" : framesPerSecond(now.fps)}></label>
    <p>An ME whose settings change starts again: its outputs are black for a moment. Adding or removing an ME restarts
      the switcher: every output is black for some seconds. Program and preview come back, keys start off.</p>
    ${error}
    <div class="btns">
      ${removable ? html`<button type="button" class="rmme" onclick=${remove}>remove ME</button>` : null}
      <button type="button" onclick=${() => dialog.close()}>cancel</button>
      <button type="submit" class="go">save</button>
    </div>
  </form>`;
  const inputs = form.elements as MeInputs;

  dialog.replaceChildren(form);
  dialog.showModal();
}

/** Sends the MEs from now on; the dialog closes and the page waits for the show to start again, or shows the error. */
async function sendMes(dialog: HTMLDialogElement, error: HTMLElement, mes: MeEdit[]): Promise<void> {
  const buttons = dialog.querySelectorAll("button");
  const failed = (text: string) => {
    error.textContent = text;
    for (const button of buttons) button.disabled = false;
  };
  error.textContent = "";
  for (const button of buttons) button.disabled = true;
  try {
    const reply = await postJson<Reply>("/api/mes", { mes });
    if (!reply.ok) return failed(reply.error ?? "");
    dialog.close();
    waitForStart();
  } catch {
    failed("switcher not reachable");
  }
}

/** The show starts again: the page goes on with the new one (a new run), or says it does not come back. */
function waitForStart(): void {
  const run = info().run;
  const since = Date.now();
  const look = async () => {
    try {
      const now = await getJson<Outputs>("/api/outputs");
      if (now.run !== run) {
        setStatus("started again");
        load();
        return;
      }
    } catch {}
    byId("msg").textContent = Date.now() - since < 60000 ? "the switcher starts again…" : "the switcher does not come back: look at the computer";
    setTimeout(look, 700);
  };
  look();
}
