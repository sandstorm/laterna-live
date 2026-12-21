import type { MusicPart } from "../../generated/index.ts";
import type { Peaks } from "../../core/peaks/peaks.ts";
import { clamp01 } from "../../core/values/values.ts";
import { html, svg } from "../../hosts/dom/dom.ts";
import { currentSong } from "./model/music-clock.ts";
import { overview } from "./model/overview.ts";
import type { SendMusic } from "./music-button.ts";
import "./song-wave.css";

/** The waveform's bars. */
const BARS = 160;

/** The current song's waveform, blue as far as it is; a tap goes there. */
export class SongWave {
  readonly #all = html`<div class="song-wave__all"></div>`;
  readonly #played = html`<div class="song-wave__played"></div>`;
  readonly element: HTMLElement;
  readonly #peaks: Peaks;
  #shown: Uint8Array | null = null;
  #seconds: number | null = null;

  constructor(send: SendMusic, peaks: Peaks) {
    this.#peaks = peaks;
    const seek = ({ clientX }: MouseEvent) => {
      const { left, width } = this.element.getBoundingClientRect();
      if (this.#seconds !== null) send({ do: "seekMusic", at: clamp01((clientX - left) / width) * this.#seconds });
    };
    this.element = html`<div class="song-wave" onclick=${seek}>${this.#all}${this.#played}<i class="song-wave__here"></i></div>`;
  }

  draw(music: MusicPart): void {
    const song = currentSong(music);
    this.#seconds = song?.seconds ?? null;
    const peaks = song ? this.#peaks.of(null, song) : null;
    if (peaks === this.#shown) return;
    this.#shown = peaks;
    for (const part of [this.#all, this.#played]) part.replaceChildren(...(peaks ? [bars(peaks)] : []));
  }

  showPosition(position: number): void {
    this.element.style.setProperty("--at", String(this.#seconds ? position / this.#seconds : 0));
  }
}

function bars(peaks: Uint8Array): SVGElement {
  const lines = overview(peaks, BARS).map((loud, k) => {
    const half = Math.max(0.01, loud * 0.48);
    return `M${k + 0.5} ${(0.5 - half).toFixed(3)}V${(0.5 + half).toFixed(3)}`;
  });
  return svg`<svg class="song-wave__bars" preserveAspectRatio="none" viewBox=${`0 0 ${BARS} 1`}><path d=${lines.join("")}></path></svg>`;
}
