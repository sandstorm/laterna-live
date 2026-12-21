import type { MeEdit } from "../../../generated/index.ts";
import { openDialog } from "../../../hosts/dialog/dialog.ts";
import { html } from "../../../hosts/dom/dom.ts";
import { newMe, USUAL_DSKS } from "../model/mes/me-edits.ts";
import "./me-settings.css";

const SIZES: readonly [width: number, height: number][] = [
  [1920, 1080],
  [3840, 2160],
  [1280, 720],
  [1080, 1920],
];

/** The form's inputs, by their names. */
interface Inputs extends HTMLFormControlsCollection {
  readonly name: HTMLInputElement;
  readonly width: HTMLInputElement;
  readonly height: HTMLInputElement;
  readonly dsks: HTMLInputElement;
  readonly frameRate: HTMLInputElement;
}

/** What the dialog works with. */
interface MeSettingsContext {
  /** the show's MEs */
  readonly mes: MeEdit[];
  readonly showRate: number;
  /** Takes these MEs instead: done (true), cancelled (false), or why it did not work. */
  save(mes: MeEdit[]): Promise<boolean | string>;
}

/** The dialog with an ME's settings: name, size, DSKs, frame rate; also to add or remove one. */
export class MeSettings {
  readonly #context: MeSettingsContext;
  readonly #error = html`<div class="dialog__error"></div>`;

  constructor(context: MeSettingsContext) {
    this.#context = context;
  }

  /** For the ME called `name`; null: for a new one. */
  open(host: HTMLElement, name: string | null): void {
    const { mes } = this.#context;
    const now = mes.find((me) => me.name === name) ?? newMe(mes);
    const others = mes.filter((me) => me !== now);
    const save = (event: SubmitEvent) => {
      event.preventDefault();
      const edited = editedMe(form.elements as Inputs, now);
      void this.#save(dialog, name === null ? [...mes, edited] : mes.map((me) => (me === now ? edited : me)));
    };
    const remove = html`<button type="button" class="dialog__button me-settings__remove" onclick=${() => void this.#save(dialog, others)}>remove ME</button>`;
    const form = html<HTMLFormElement>`<form onsubmit=${save}>
      <h3 class="dialog__title">${name === null ? "New ME" : `Settings of ${name}`}</h3>
      ${this.#fields(now)}
      <p class="me-settings__note">An ME whose settings change starts again: its outputs are black for a moment. Adding or removing an ME restarts
        the switcher: every output is black for some seconds. Program and preview come back, DSKs start off.</p>
      ${this.#error}
      <div class="dialog__buttons me-settings__buttons">
        ${name !== null && others.length ? remove : null}
        <button type="button" class="dialog__button" onclick=${() => dialog.close()}>cancel</button>
        <button type="submit" class="dialog__button dialog__button--go">save</button>
      </div>
    </form>`;
    const dialog = openDialog(host, form, "me-settings");
  }

  #fields(now: MeEdit): HTMLElement[] {
    const number = (name: string, value: number | null, placeholder: string | null = null) =>
      html`<input class="me-settings__input" name=${name} type="number" step="any" inputmode="decimal" placeholder=${placeholder} value=${value ?? ""}>`;
    const field = (label: string, input: HTMLElement) => html`<label class="me-settings__field">${label}${input}</label>`;
    const setSize = (event: Event, [width, height]: readonly [number, number]) => {
      const { elements } = (event.currentTarget as HTMLButtonElement).form!;
      (elements as Inputs).width.value = String(width);
      (elements as Inputs).height.value = String(height);
    };
    return [
      field("Name", html`<input class="me-settings__input" name="name" maxlength="24" value=${now.name}>`),
      field("Width", number("width", now.width)),
      field("Height", number("height", now.height)),
      html`<div class="me-settings__sizes">${SIZES.map((size) => html`<button type="button" class="me-settings__size" onclick=${(event: Event) => setSize(event, size)}>${size[0]}×${size[1]}</button>`)}</div>`,
      field("DSKs", number("dsks", now.dsks ?? USUAL_DSKS)),
      field("Frames per second", number("frameRate", now.frameRate, `show: ${this.#context.showRate}`)),
    ];
  }

  /** Closes when it is done; the buttons wait for the answer. */
  async #save(dialog: HTMLDialogElement, mes: MeEdit[]): Promise<void> {
    const buttons = dialog.querySelectorAll("button");
    this.#error.textContent = "";
    for (const button of buttons) button.disabled = true;
    const result = await this.#context.save(mes);
    for (const button of buttons) button.disabled = false;
    if (result === true) dialog.close();
    else if (typeof result === "string") this.#error.textContent = result;
  }
}

function editedMe(inputs: Inputs, now: MeEdit): MeEdit {
  const dsks = numberOf(inputs.dsks);
  return {
    was: now.was,
    name: inputs.name.value.trim(),
    width: numberOf(inputs.width),
    height: numberOf(inputs.height),
    // (what the field showed for an ME without it: still without it)
    dsks: now.dsks === null && dsks === USUAL_DSKS ? null : dsks,
    frameRate: numberOf(inputs.frameRate),
  };
}

/** A field's number; null when it is empty. */
function numberOf(input: HTMLInputElement): number | null {
  return input.value === "" ? null : Number(input.value);
}
