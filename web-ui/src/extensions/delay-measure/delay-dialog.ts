import type { Show } from "../../core/show/show.ts";
import type { Outputs } from "../../generated/index.ts";
import { getJson } from "../../hosts/connection/connection.ts";
import { keep, kept } from "../../hosts/device-storage/device-storage.ts";
import { confirmInterruption, openDialog } from "../../hosts/dialog/dialog.ts";
import { html } from "../../hosts/dom/dom.ts";
import { Camera, devices } from "./camera.ts";
import { Microphone } from "./microphone.ts";
import {
  calibrated,
  calibrationKey,
  cameraLine,
  CLAPS,
  CLAPS_LAST_MS,
  flashInterruption,
  FLASHES_LAST_MS,
  measured,
  outputChoices,
  readCalibration,
  resultLine,
  type CameraLateness,
  type OutputChoice,
} from "./model/delay-measure-model.ts";
import "./delay-measure.css";

/**
 * The sound's delay measured: a camera and a microphone where the audience is see the flashes on an output and hear the clicks on
 * the PA. Claps first say how late this camera's picture is. Browsers give a camera and a microphone only to pages of this
 * computer (localhost) or over HTTPS, so it works on the Laterna Mac only.
 */
export class DelayDialog {
  readonly #show: Show;
  readonly #camera = new Camera();
  readonly #microphone = new Microphone();
  readonly #cameras = html<HTMLSelectElement>`<select class="delay-measure__select" aria-label="camera"></select>`;
  readonly #microphones = html<HTMLSelectElement>`<select class="delay-measure__select" aria-label="microphone"></select>`;
  readonly #outputs = html<HTMLSelectElement>`<select class="delay-measure__select" aria-label="output"></select>`;
  readonly #cameraLine = html`<p class="delay-measure__line">Camera not calibrated.</p>`;
  readonly #result = html`<p class="delay-measure__line" role="status"></p>`;
  readonly #calibrate = html<HTMLButtonElement>`<button class="dialog__button" onclick=${() => void this.#calibrated()}>Calibrate</button>`;
  readonly #measure = html<HTMLButtonElement>`<button class="dialog__button dialog__button--go" onclick=${() => void this.#measured()}>Measure</button>`;
  readonly #apply = html<HTMLButtonElement>`<button class="dialog__button dialog__button--go" hidden></button>`;
  #dialog: HTMLDialogElement | null = null;
  #choices: OutputChoice[] = [];
  #flashMs = 20;
  #busy = false;

  constructor(show: Show) {
    this.#show = show;
  }

  open(host: HTMLElement): void {
    if (!window.isSecureContext || !navigator.mediaDevices) {
      openDialog(host, elsewhere());
      return;
    }
    const dialog = (this.#dialog = openDialog(host, this.#page(), "delay-measure"));
    dialog.addEventListener("close", () => this.#close());
    void this.#start();
  }

  #page(): HTMLElement {
    const label = (text: string, field: HTMLElement) => html`<label class="delay-measure__field"><span class="delay-measure__label">${text}</span>${field}</label>`;
    this.#cameras.onchange = () => void this.#openCamera();
    this.#microphones.onchange = () => void this.#microphone.open(this.#microphones.value);
    return html`<div>
      <h3 class="dialog__title">Sound delay</h3>
      <p class="delay-measure__lead">Stand where the audience is.</p>
      ${label("Camera", this.#cameras)}
      <p class="delay-measure__hint">iPhone as camera (Continuity Camera): iPhone near this Mac, same Apple ID, Wi-Fi and Bluetooth on. It then shows in this list; take its microphone too.</p>
      ${label("Microphone", this.#microphones)}
      ${this.#camera.video}
      <h4 class="delay-measure__step">1 · Camera</h4>
      ${this.#cameraLine}
      <div class="dialog__buttons delay-measure__buttons">${this.#calibrate}</div>
      <h4 class="delay-measure__step">2 · Flashes</h4>
      ${label("Output", this.#outputs)}
      ${this.#result}
      <div class="dialog__buttons delay-measure__buttons">${this.#apply}${this.#measure}</div>
      <div class="dialog__buttons"><button class="dialog__button" onclick=${() => this.#dialog?.close()}>Close</button></div>
    </div>`;
  }

  /** The camera and microphone allowed, their lists filled, the outputs looked up. */
  async #start(): Promise<void> {
    try {
      await this.#camera.open("");
      await this.#microphone.open("");
    } catch (error) {
      this.#say(`Camera or microphone: ${error instanceof Error ? error.message : error}`);
    }
    fill(this.#cameras, await devices("videoinput"));
    fill(this.#microphones, await devices("audioinput"));
    // (allowed with the usual ones: now those chosen in the lists)
    await this.#microphone.open(this.#microphones.value).catch(() => null);
    await this.#openCamera();
    const outputs = await getJson<Outputs>("/api/outputs").catch(() => null);
    this.#choices = outputChoices(outputs?.routes ?? []);
    this.#flashMs = 1000 / (outputs?.frameRate || 50);
    this.#outputs.replaceChildren(...this.#choices.map(({ label }, i) => html`<option value=${i}>${label}</option>`));
    this.#drawButtons();
  }

  async #openCamera(): Promise<void> {
    await this.#camera.open(this.#cameras.value).catch((error) => this.#say(`Camera: ${error instanceof Error ? error.message : error}`));
    this.#drawLateness();
  }

  /** This camera's lateness as kept on this device. */
  #lateness(): CameraLateness | null {
    return readCalibration(kept(this.#key()));
  }

  #key(): string {
    return calibrationKey(this.#cameras.selectedOptions[0]?.textContent ?? "", this.#camera.timing);
  }

  #drawLateness(): void {
    const late = this.#lateness();
    this.#cameraLine.textContent = late ? cameraLine(late) : "Camera not calibrated.";
    this.#drawButtons();
  }

  #drawButtons(): void {
    const setup = this.#show.state.show.mode === "setup";
    this.#calibrate.disabled = this.#busy;
    this.#measure.disabled = this.#busy || !setup || !this.#lateness() || !this.#choices.length;
    this.#measure.title = !setup ? "Setup only" : !this.#lateness() ? "Calibrate first" : "";
  }

  async #calibrated(): Promise<void> {
    this.#apply.hidden = true;
    const recorded = await this.#record(`Clap ${CLAPS}× in front of the camera. Hands still after each.`, CLAPS_LAST_MS, () => {});
    const result = calibrated(recorded.frames, recorded.onsets);
    if ("failed" in result) return this.#say(result.failed);
    keep(this.#key(), JSON.stringify(result));
    this.#say("");
    this.#drawLateness();
  }

  async #measured(): Promise<void> {
    const [choice, camera] = [this.#choices[Number(this.#outputs.value)], this.#lateness()];
    if (!choice || !camera || !this.#dialog) return;
    if (!(await confirmInterruption(this.#dialog, flashInterruption(choice, this.#show.state.live.mes)))) return;
    this.#apply.hidden = true;
    const send = () => this.#show.send({ do: "delayTest", output: choice.route });
    const recorded = await this.#record("Flashes…", FLASHES_LAST_MS, send);
    const delay = this.#show.state.sound.settings.delay;
    const result = measured(recorded.frames, recorded.onsets, { camera, delay, flashMs: this.#flashMs });
    if ("failed" in result) return this.#say(result.failed);
    this.#say(resultLine(result));
    this.#apply.textContent = `Set delay to ${result.delay} ms`;
    this.#apply.hidden = result.delay === Math.round(delay);
    this.#apply.onclick = () => {
      this.#show.send({ do: "setSoundOutputs", outputs: { ...this.#show.state.sound.settings, delay: result.delay } });
      this.#apply.hidden = true;
    };
  }

  /** What the camera saw and the microphone heard for `ms`, saying `doing`; `begin` once both record. */
  async #record(doing: string, ms: number, begin: () => void): Promise<{ frames: ReturnType<Camera["stop"]>; onsets: number[] }> {
    this.#busy = true;
    this.#drawButtons();
    this.#say(doing);
    this.#camera.record();
    this.#microphone.record();
    begin();
    await new Promise((done) => setTimeout(done, ms));
    const recorded = { frames: this.#camera.stop(), onsets: this.#microphone.stop() };
    this.#busy = false;
    this.#drawButtons();
    return recorded;
  }

  #say(text: string): void {
    this.#result.textContent = text;
  }

  #close(): void {
    this.#camera.close();
    this.#microphone.close();
    this.#dialog = null;
  }
}

function fill(select: HTMLSelectElement, choices: { id: string; label: string }[]): void {
  const chosen = select.value;
  select.replaceChildren(...choices.map(({ id, label }) => html`<option value=${id} selected=${id === chosen}>${label}</option>`));
}

/** Opened on another device: camera and microphone are this computer's only. */
function elsewhere(): HTMLElement {
  const close = (event: Event) => (event.target as HTMLElement).closest("dialog")?.close();
  return html`<div>
    <h3 class="dialog__title">Sound delay</h3>
    <p class="delay-measure__lead">On the Laterna Mac only.</p>
    <p class="delay-measure__hint">There: Laterna menu → Open UI (⌘O). A browser gives camera and microphone only to a page of its own computer.</p>
    <div class="dialog__buttons"><button class="dialog__button" autofocus onclick=${close}>Close</button></div>
  </div>`;
}
