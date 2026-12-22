import type { MusicPart, UiState } from "../../generated/index.ts";
import type { Peaks } from "../../core/peaks/peaks.ts";
import { nameOf } from "../../core/scenes/scenes.ts";
import type { Show } from "../../core/show/show.ts";
import { fileName } from "../../core/sound-files/sound-files.ts";
import { classes, html, morphChildren } from "../../hosts/dom/dom.ts";
import { onSoundFilesDropped } from "../../hosts/sound-files/sound-files.ts";
import { fillTrack, segmented } from "../../hosts/widgets/widgets.ts";
import type { AddSongs } from "./add-songs.ts";
import { currentSong, isRunning } from "./model/music-clock.ts";
import { clockText } from "./model/playlist.ts";
import { showPlaying, type SendMusic } from "./music-button.ts";
import { PlaylistView } from "./playlist-view.ts";
import { SongWave } from "./song-wave.ts";
import "./music-panel.css";

interface PanelParts {
  readonly show: Show;
  readonly send: SendMusic;
  readonly adding: AddSongs;
  readonly peaks: Peaks;
}

/** The player: the song with its waveform and what is done with it, its settings, and the playlist. */
export class MusicPanel {
  readonly #show: Show;
  readonly #send: SendMusic;
  readonly #adding: AddSongs;
  readonly #title = html`<h3 class="music-panel__title"></h3>`;
  readonly #time = html`<span class="music-panel__time"></span>`;
  readonly #wave: SongWave;
  readonly #transport = html`<div class="music-panel__transport"></div>`;
  readonly #held = html`<div class="music-panel__held"></div>`;
  readonly #volume: ReturnType<typeof volumeRow>;
  readonly #settings = html`<div class="music-panel__settings"></div>`;
  readonly #name = html`<h4 class="music-panel__name"></h4>`;
  readonly #add: HTMLElement;
  readonly #playlist: PlaylistView;
  readonly element: HTMLElement;

  constructor({ show, send, adding, peaks }: PanelParts) {
    this.#show = show;
    this.#send = send;
    this.#adding = adding;
    this.#wave = new SongWave(send, peaks);
    this.#volume = volumeRow((volume) => show.sendSoon("music volume", { do: "setMusicVolume", volume }));
    this.#playlist = new PlaylistView(send);
    const toggle = () => {
      adding.toggle();
      const isOpen = !adding.element.hidden;
      this.#add.classList.toggle("opens--open", isOpen);
      this.element.classList.toggle("music-panel--adding", isOpen);
    };
    this.#add = html`<button class="music-panel__add opens" onclick=${toggle}>＋ song</button>`;
    this.element = html`<div class="music-panel">
      ${adding.element}
      <section class="music-panel__player">
        <div class="music-panel__song">${this.#title}${this.#time}</div>
        ${this.#wave.element}${this.#transport}${this.#held}${this.#volume.element}${this.#settings}
      </section>
      <section class="music-panel__list">
        <div class="music-panel__head">${this.#name}${this.#add}</div>
        ${this.#playlist.element}
      </section>
    </div>`;
    onSoundFilesDropped(this.element, {
      light: (on) => this.element.classList.toggle("music-panel--takes-files", on),
      take: (files) => void adding.upload(files),
      say: (message) => adding.say(message),
    });
  }

  draw(): void {
    const { state } = this.#show;
    const { music } = state;
    const song = currentSong(music);
    this.#title.textContent = song ? fileName(song.file) : "no song";
    this.#held.textContent = music.heldBy ? `${nameOf(state, music.heldBy)} is on air with its songs` : "";
    this.#wave.draw(music);
    morphChildren(this.#transport, this.#buttons(music));
    this.#volume.show(music.volume);
    morphChildren(this.#settings, this.#rows(state));
    this.#name.textContent = music.folder ? `Playlist: ${music.folder}` : "Playlist";
    this.#adding.follow();
    this.#playlist.draw(music);
  }

  showPosition(music: MusicPart, position: number): void {
    const seconds = currentSong(music)?.seconds;
    this.#time.textContent = seconds ? `${clockText(position)} / ${clockText(seconds)}` : "";
    this.#wave.showPosition(position);
  }

  #buttons(music: MusicPart): HTMLElement[] {
    const running = isRunning(music);
    const isFading = music.state === "fadingOut";
    const play = html<HTMLButtonElement>`<button class=${classes("music-panel__button", running && "music-panel__button--playing")} disabled=${!currentSong(music)} onclick=${() => this.#send({ do: running ? "pauseMusic" : "playMusic" })}></button>`;
    showPlaying(play, running);
    return [
      play,
      html`<button class="music-panel__button" disabled=${music.next === null} onclick=${() => this.#send({ do: "nextSong" })}>next ⏭</button>`,
      html`<button class=${classes("music-panel__button", isFading && "music-panel__button--fading")} disabled=${!running || isFading} onclick=${() => this.#send({ do: "fadeOutMusic" })}>fade out</button>`,
    ];
  }

  #rows({ music, sound }: UiState): HTMLElement[] {
    const send = this.#send;
    const heard = new Set(music.outputs);
    // (a monitor is for editing: never the music)
    const outputs = sound.settings.outputs.filter(({ role }) => role === "pa").map(({ id, name }) => {
      const others = music.outputs.filter((other) => other !== id);
      return toggle(name, heard.has(id), (on) => send({ do: "setMusicOutputs", outputs: on ? [...others, id] : others }));
    });
    return [
      row("after song", segmented([["keepGoing", "keep going"], ["stop", "stop"]] as const, music.afterSong, (after) => send({ do: "setAfterSong", after }))),
      row("loudness", toggle("match songs", music.matchLoudness, (on) => send({ do: "matchLoudness", on }))),
      row("outputs", outputs.length ? html`<div class="music-panel__outputs">${outputs}</div>` : html`<span>none</span>`),
    ];
  }
}

function row(name: string, content: HTMLElement): HTMLElement {
  return html`<div class="music-panel__row"><span class="music-panel__label">${name}</span>${content}</div>`;
}

function toggle(name: string, isOn: boolean, set: (on: boolean) => void): HTMLElement {
  return html`<button class=${classes("segmented__button", isOn && "segmented__button--chosen")} aria-pressed=${String(isOn)} onclick=${() => set(!isOn)}>${name}</button>`;
}

function volumeRow(set: (volume: number) => void) {
  const label = html`<b class="music-panel__percent"></b>`;
  const draw = () => {
    label.textContent = `${range.value} %`;
    fillTrack(range);
  };
  let isHeld = false;
  const slide = () => {
    draw();
    set(Number(range.value) / 100);
  };
  const range = html<HTMLInputElement>`<input class="music-panel__volume" type="range" min="0" max="100" aria-label="volume" oninput=${slide} onpointerdown=${() => (isHeld = true)}>`;
  for (const end of ["pointerup", "pointercancel"]) addEventListener(end, () => (isHeld = false));
  const show = (volume: number) => {
    if (isHeld) return;
    range.value = String(Math.round(volume * 100));
    draw();
  };
  return { element: row("volume", html`<div class="music-panel__slider">${range}${label}</div>`), show };
}
