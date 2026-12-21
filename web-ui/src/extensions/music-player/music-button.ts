import type { MusicCommand, MusicPart } from "../../generated/index.ts";
import { fileName } from "../../core/sound-files/sound-files.ts";
import { html } from "../../hosts/dom/dom.ts";
import { currentSong, isRunning } from "./model/music-clock.ts";
import { clockText } from "./model/playlist.ts";
import "./music-button.css";

export type SendMusic = (command: MusicCommand) => void;

/** The top bar's part: play and pause, the song with the time it has left, how far it is. */
export class MusicButton {
  readonly #title = html`<span class="music-button__title"></span>`;
  readonly #left = html`<span class="music-button__left"></span>`;
  readonly #progress = html`<i class="music-button__progress"></i>`;
  readonly #play: HTMLButtonElement;
  readonly opener: HTMLElement;
  readonly element: HTMLElement;
  #isRunning = false;

  constructor(send: SendMusic, open: () => void) {
    this.#play = html<HTMLButtonElement>`<button class="music-button__play" onclick=${() => send({ do: this.#isRunning ? "pauseMusic" : "playMusic" })}></button>`;
    this.opener = html`<button class="music-button__song opens" aria-label="music" onclick=${open}>${this.#title}${this.#left}${this.#progress}</button>`;
    this.element = html`<div class="music-button">${this.#play}${this.opener}</div>`;
  }

  draw(music: MusicPart): void {
    const song = currentSong(music);
    this.#isRunning = isRunning(music);
    showPlaying(this.#play, this.#isRunning);
    this.#play.disabled = !song;
    this.#title.textContent = song ? fileName(song.file) : "music";
    this.element.classList.toggle("music-button--playing", this.#isRunning);
  }

  showPosition(music: MusicPart, position: number): void {
    const seconds = currentSong(music)?.seconds;
    this.#left.textContent = seconds ? `-${clockText(seconds - position)}` : "";
    this.#progress.style.transform = `scaleX(${seconds ? position / seconds : 0})`;
  }
}

/** `button` pauses while music is running, else it plays. */
export function showPlaying(button: HTMLButtonElement, running: boolean): void {
  button.textContent = running ? "❚❚" : "▶";
  button.ariaLabel = running ? "Pause" : "Play";
}
