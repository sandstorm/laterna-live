// An ME's settings (name, size, keys, frame rate), a new ME, removing one: the show starts again with them.
import { byId, html, getJson, postJson } from "../common.ts";
import type { Answer, MeSettings, Outputs, SetupMe } from "../types.ts";
import { setup, info, load, setStatus } from "./state.ts";

const SIZES: [number, number][] = [
  [1920, 1080],
  [3840, 2160],
  [1280, 720],
  [1080, 1920],
];

/** The MEs as they are, to send back with one changed. */
function currentMes(): MeSettings[] {
  return info().mes.map((m) => {
    const configured = info().show?.mes.find((c) => c.name === m.name);
    return { was: m.name, name: m.name, width: m.size[0], height: m.size[1], keys: configured?.keys ?? null, fps: configured?.fps ?? null };
  });
}

/** The form's input `name`. */
function inputOf(form: HTMLFormElement, name: string): HTMLInputElement {
  return form.elements.namedItem(name) as HTMLInputElement;
}

/** The number typed into the form's input `name`; null when it is empty. */
function numberIn(form: HTMLFormElement, name: string): number | null {
  const typed = inputOf(form, name).value;
  return typed === "" ? null : Number(typed);
}

/** Opens the settings of ME `me`, or (null) those of a new ME. Saving sends all MEs; the show starts again. */
export function openMeSettings(me: SetupMe | null): void {
  if (setup.sending) return;
  const dialog = byId<HTMLDialogElement>("me");
  const mes = currentMes();
  const index = me ? info().mes.indexOf(me) : -1;
  const now: MeSettings = me ? mes[index] : { was: null, name: `ME ${mes.length + 1}`, width: 1920, height: 1080, keys: null, fps: null };
  const removable = me !== null && mes.length > 1;

  const form: HTMLFormElement = html`<form>
    <h3>${me ? `Settings of ${me.name}` : "New ME"}</h3>
    <label>Name<input name="name" maxlength="24" value=${now.name}></label>
    <label>Width<input name="width" type="number" inputmode="decimal" value=${now.width ?? ""}></label>
    <label>Height<input name="height" type="number" inputmode="decimal" value=${now.height ?? ""}></label>
    <div class="sizes">${SIZES.map(([w, h]) => html`<button type="button" onclick=${() => setSize(w, h)}>${w}×${h}</button>`)}</div>
    <label>Keys<input name="keys" type="number" inputmode="decimal" value=${now.keys ?? 2}></label>
    <label>Frames per second<input name="fps" type="number" inputmode="decimal" placeholder=${`show: ${setup.fps.applied}`} value=${now.fps ?? ""}></label>
    <p>An ME whose settings change starts again: its outputs are black for a moment. Adding or removing an ME restarts
      the switcher: every output is black for some seconds. Program and preview come back, keys start off.</p>
    <div class="err"></div>
    <div class="btns">
      ${removable ? html`<button type="button" class="rmme" onclick=${remove}>remove ME</button>` : null}
      <button type="button" onclick=${() => dialog.close()}>cancel</button>
      <button type="submit" class="go">save</button>
    </div>
  </form>`;
  const error = form.querySelector<HTMLElement>(".err")!;

  /** A size button: fills width and height. */
  function setSize(width: number, height: number): void {
    inputOf(form, "width").value = String(width);
    inputOf(form, "height").value = String(height);
  }
  /** Save (the button or Enter in a field): this ME as typed, with the others unchanged. */
  form.onsubmit = (ev) => {
    ev.preventDefault();
    const edited: MeSettings = {
      was: now.was,
      name: inputOf(form, "name").value.trim(),
      width: numberIn(form, "width"),
      height: numberIn(form, "height"),
      keys: numberIn(form, "keys"),
      fps: numberIn(form, "fps"),
    };
    sendMes(dialog, error, me ? mes.map((m, k) => (k === index ? edited : m)) : [...mes, edited]);
  };
  /** Remove ME: asks once more, then sends the MEs without this one. */
  function remove(ev: Event): void {
    const button = ev.currentTarget as HTMLButtonElement;
    if (button.textContent === "remove ME") button.textContent = `really remove ${me!.name} and its outputs?`;
    else sendMes(dialog, error, mes.filter((_, k) => k !== index));
  }

  dialog.replaceChildren(form);
  dialog.showModal();
}

/** Sends the MEs from now on; the dialog closes and the page waits for the show to start again, or shows the error. */
async function sendMes(dialog: HTMLDialogElement, error: HTMLElement, mes: MeSettings[]): Promise<void> {
  const buttons = dialog.querySelectorAll("button");
  const failed = (text: string) => {
    error.textContent = text;
    for (const b of buttons) b.disabled = false;
  };
  error.textContent = "";
  for (const b of buttons) b.disabled = true;
  try {
    const answer = await postJson<Answer>("/api/mes", { mes });
    if (!answer.ok) return failed(answer.error ?? "");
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
