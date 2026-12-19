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

/** A labelled field; `number`: a number field. */
function field(label: string, value: string | number | null, number = false): HTMLLabelElement {
  return html`<label>${label}<input type=${number ? "number" : null} inputmode=${number ? "decimal" : null} value=${value ?? ""}></label>`;
}

/** A field's number; null when it is empty. */
function numberOf(label: HTMLLabelElement): number | null {
  const input = label.querySelector("input")!;
  return input.value === "" ? null : Number(input.value);
}

/** Opens the settings of ME `me`, or (null) those of a new ME. Saving sends all MEs; the show starts again. */
export function openMeSettings(me: SetupMe | null): void {
  if (setup.sending) return;
  const dialog = byId<HTMLDialogElement>("me");
  const mes = currentMes();
  const index = me ? info().mes.indexOf(me) : -1;
  const now: MeSettings = me ? mes[index] : { was: null, name: `ME ${mes.length + 1}`, width: 1920, height: 1080, keys: null, fps: null };

  const nameField = field("Name", now.name);
  nameField.querySelector("input")!.maxLength = 24;
  const widthField = field("Width", now.width, true);
  const heightField = field("Height", now.height, true);
  const keysField = field("Keys", now.keys ?? 2, true);
  const fpsField = field("Frames per second", now.fps, true);
  fpsField.querySelector("input")!.placeholder = `show: ${setup.fps.applied}`;
  const error = html`<div class="err"></div>`;

  const setSize = (width: number, height: number) => {
    widthField.querySelector("input")!.value = String(width);
    heightField.querySelector("input")!.value = String(height);
  };
  const save = () => {
    const edited: MeSettings = {
      was: now.was,
      name: nameField.querySelector("input")!.value.trim(),
      width: numberOf(widthField),
      height: numberOf(heightField),
      keys: numberOf(keysField),
      fps: numberOf(fpsField),
    };
    sendMes(dialog, error, me ? mes.map((m, k) => (k === index ? edited : m)) : [...mes, edited]);
  };
  const remove = (ev: Event) => {
    const button = ev.currentTarget as HTMLButtonElement;
    // (asks once more)
    if (button.textContent === "remove ME") button.textContent = `really remove ${me!.name} and its outputs?`;
    else sendMes(dialog, error, mes.filter((_, k) => k !== index));
  };
  const removable = me && mes.length > 1;

  dialog.replaceChildren(html`<h3>${me ? `Settings of ${me.name}` : "New ME"}</h3>`, nameField, widthField, heightField,
    html`<div class="sizes">${SIZES.map(([w, h]) => html`<button onclick=${() => setSize(w, h)}>${w}×${h}</button>`)}</div>`,
    keysField, fpsField,
    html`<p>An ME whose settings change starts again: its outputs are black for a moment. Adding or removing an ME restarts the switcher: every output is black for some seconds. Program and preview come back, keys start off.</p>`,
    error,
    html`<div class="btns">
      ${removable ? html`<button class="rmme" onclick=${remove}>remove ME</button>` : null}
      <button onclick=${() => dialog.close()}>cancel</button>
      <button class="go" onclick=${save}>save</button>
    </div>`);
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
