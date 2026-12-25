import type { MeEdit } from "../../../generated/index.ts";
import { openDialog } from "../../../hosts/dialog/dialog.ts";
import { html } from "../../../hosts/dom/dom.ts";
import { newMe, USUAL_DSKS } from "../model/mes/me-edits.ts";
import type { RoutingModel } from "../model/routing-model.ts";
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

/** The dialog with an ME's settings: name, size, DSKs, frame rate; also to add or remove one. What it saves waits for Apply. */
export class MeSettings {
  readonly #model: RoutingModel;

  constructor(model: RoutingModel) {
    this.#model = model;
  }

  /** For the ME called `name`; null: for a new one. */
  open(host: HTMLElement, name: string | null): void {
    const { mes } = this.#model.draft;
    const now = mes.find((me) => me.name === name) ?? newMe(mes);
    const others = mes.filter((me) => me !== now);
    const error = html`<div class="dialog__error"></div>`;
    const save = async () => {
      const edited = editedMe(form.elements as Inputs, now);
      const wrong = await this.#model.meError(name, edited);
      if (!dialog.open) return;
      if (wrong !== null) return void (error.textContent = wrong);
      dialog.close();
      if (name === null) this.#model.addMe(edited);
      else this.#model.changeMe(name, edited);
    };
    const removeIt = () => {
      dialog.close();
      this.#model.removeMe(now.name);
    };
    const remove = html`<button type="button" class="dialog__button me-settings__remove" onclick=${removeIt}>remove ME</button>`;
    const form = html<HTMLFormElement>`<form onsubmit=${(event: SubmitEvent) => (event.preventDefault(), void save())}>
      <h3 class="dialog__title">${name === null ? "New ME" : `Settings of ${name}`}</h3>
      ${this.#fields(now)}
      ${error}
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
      field("Frames per second", number("frameRate", now.frameRate, `show: ${this.#model.draft.frameRate}`)),
    ];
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
