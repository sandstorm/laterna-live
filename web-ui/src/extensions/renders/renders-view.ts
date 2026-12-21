import type { AudioMeasurement, RenderJobKind, RenderJobView, RenderRequest, Scene, SceneLook, UiState } from "../../generated/index.ts";
import { confirmInterruption } from "../../hosts/dialog/dialog.ts";
import { html, morphChildren } from "../../hosts/dom/dom.ts";
import { changedLooks, gainRows, isRunning, minutes, progressLine, songChoices, startInterruption, type GainBy, type GainRow } from "./model/renders-model.ts";
import "./renders.css";

export interface RendersActions {
  /** The error, if it did not start. */
  start(request: RenderRequest): Promise<string | null>;
  stop(): void;
  /** The scenes get these looks (their new gains). */
  apply(changes: { scene: Scene; look: SceneLook }[]): void;
}

/** In Setup, on the screen "Show": new thumbnails and the audio gains measured, how far that is, and what was found. */
export class RendersView {
  readonly #content = html`<div></div>`;
  readonly element = html`<div class="renders">${this.#content}</div>`;
  /** In the setup bar while a render runs. */
  readonly bar = html`<div class="renders-bar" role="status"></div>`;
  readonly #act: RendersActions;
  #state: UiState | null = null;
  #song = "";
  #by: GainBy = "reaction";
  #message = "";

  constructor(act: RendersActions) {
    this.#act = act;
  }

  /** The setup bar says how far a render is while it runs. */
  drawBar(job: RenderJobView | null): void {
    this.bar.textContent = job && isRunning(job) ? progressLine(job) : "";
  }

  draw(state: UiState): void {
    this.#state = state;
    const job = state.live.renderJob ?? null;
    morphChildren(this.#content, [
      row("Thumbnails", [this.#thumbnails(job)]),
      row("Audio gains", [this.#audio(state, job), ...this.#results(state, job)]),
      ...(job ? [this.#progress(job)] : []),
      html`<div class="renders__message" role="status">${this.#message}</div>`,
    ]);
  }

  #thumbnails(job: RenderJobView | null): HTMLElement {
    return html`<div class="renders__line">
      <span class="renders__hint">Every scene's PVW picture anew.</span>
      <button class="renders__button" disabled=${isRunning(job)} onclick=${() => void this.#start("thumbnails", { job: "thumbnails" })}>render…</button>
    </div>`;
  }

  #audio(state: UiState, job: RenderJobView | null): HTMLElement {
    const songs = songChoices(state.music);
    if (!songs.some(({ file }) => file === this.#song)) this.#song = songs[0]?.file ?? "";
    if (!songs.length) return html`<p class="renders__hint">No song in the music player.</p>`;
    const chosen = (event: Event) => (this.#song = (event.target as HTMLSelectElement).value);
    return html`<div>
      <div class="renders__line">
        <select class="renders__song" aria-label="song to hear" onchange=${chosen}>
          ${songs.map(({ file, label }) => html`<option value=${file} selected=${file === this.#song}>${label}</option>`)}
        </select>
        <button class="renders__button" disabled=${isRunning(job)} onclick=${() => void this.#start("audioGains", { job: "audioGains", song: this.#song })}>measure…</button>
      </div>
      <p class="renders__hint">Each scene that hears sound gets 4 s from 40 % into the song.</p>
    </div>`;
  }

  #progress(job: RenderJobView): HTMLElement {
    const failed = job.failed.map(({ scene, why }) => `${scene}: ${why}`).join("\n");
    return html`<div class="renders__progress">
      <span title=${failed}>${progressLine(job)}</span>
      ${isRunning(job) ? html`<button class="renders__button" onclick=${() => this.#act.stop()}>stop</button>` : null}
    </div>`;
  }

  #results(state: UiState, job: RenderJobView | null): HTMLElement[] {
    const audio: AudioMeasurement | null = job?.kind === "audioGains" ? job.audio : null;
    if (!audio || !job || isRunning(job)) return [];
    const rows = gainRows(audio, state.show.scenes, this.#by);
    const changes = changedLooks(rows, state.show.scenes);
    const by = (value: GainBy, label: string) => html`<button class=${`renders__by${this.#by === value ? " renders__by--on" : ""}`} aria-pressed=${this.#by === value} onclick=${() => this.#choose(value)}>${label}</button>`;
    return [
      html`<div class="renders__line">
        <span class="renders__hint">${audio.song}, ${audio.seconds} s from ${minutes(audio.start)}</span>
        <span class="renders__switch">${by("reaction", "by reaction")}${by("unrest", "by flicker")}</span>
      </div>`,
      table(rows),
      html`<div class="renders__line">
        <span class="renders__hint">${changes.length ? `${changes.length} ${changes.length === 1 ? "gain changes" : "gains change"}` : "Nothing to change."}</span>
        <button class="renders__button" disabled=${!changes.length} onclick=${() => this.#act.apply(changes)}>apply</button>
      </div>`,
    ];
  }

  #choose(by: GainBy): void {
    this.#by = by;
    this.#redraw();
  }

  async #start(kind: RenderJobKind, request: RenderRequest): Promise<void> {
    const state = this.#state;
    if (!state || !(await confirmInterruption(this.element, startInterruption(kind, state.live.mes)))) return;
    this.#message = (await this.#act.start(request)) ?? "";
    this.#redraw();
  }

  #redraw(): void {
    if (this.#state) this.draw(this.#state);
  }
}

function row(label: string, content: HTMLElement[]): HTMLElement {
  return html`<section class="renders__row"><h3 class="renders__label">${label}</h3><div>${content}</div></section>`;
}

function table(rows: readonly GainRow[]): HTMLElement {
  const percent = (value: number) => value.toFixed(2);
  const gain = (value: number) => value.toFixed(2);
  return html`<table class="renders__table">
    <thead><tr><th>Scene</th><th class="renders__number">Reaction %</th><th class="renders__number">Flicker %</th><th class="renders__number">Gain</th></tr></thead>
    <tbody>${rows.map((row) => html`<tr class=${row.new !== null && row.new !== row.old ? "renders__changed" : ""}>
      <td>${row.name}</td>
      <td class="renders__number">${percent(row.reaction)}</td>
      <td class="renders__number">${percent(row.unrest)}</td>
      <td class="renders__number">${row.new === null ? "none" : `${gain(row.old)} → ${gain(row.new)}`}</td>
    </tr>`)}</tbody>
  </table>`;
}
