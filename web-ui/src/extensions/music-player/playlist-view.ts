import type { MusicPart, MusicSong, MusicSongId } from "../../generated/index.ts";
import { fileName } from "../../core/sound-files/sound-files.ts";
import { classes, html, morphChildren } from "../../hosts/dom/dom.ts";
import { followPointer } from "../../hosts/pointer-drag/pointer-drag.ts";
import { isRunning } from "./model/music-clock.ts";
import { clockText, gainText, movedTo, songAfter } from "./model/playlist.ts";
import type { SendMusic } from "./music-button.ts";
import "./playlist-view.css";

/** So near its edge (px) a dragged song scrolls the list, by this much with each move. */
const EDGE = 30;
const SCROLL = 10;

/** The songs, one under the other: a tap chooses, the grip moves. */
export class PlaylistView {
  readonly element = html`<div class="playlist"></div>`;
  readonly #send: SendMusic;
  #music: MusicPart | null = null;
  /** The order while a song is dragged, and until the show has it. */
  #order: MusicSong[] | null = null;
  #dragged: MusicSongId | null = null;

  constructor(send: SendMusic) {
    this.#send = send;
  }

  draw(music: MusicPart): void {
    if (this.#dragged === null && music !== this.#music) this.#order = null;
    this.#music = music;
    morphChildren(this.element, (this.#order ?? music.songs).map((song) => this.#row(song, music)));
  }

  #row(song: MusicSong, music: MusicPart): HTMLElement {
    const { id, file, error } = song;
    const plays = id === music.current && isRunning(music);
    const look = classes(
      "playlist__song",
      id === music.current && (plays ? "playlist__song--playing" : "playlist__song--current"),
      id === music.next && !plays && "playlist__song--next",
      error && "playlist__song--failed",
      id === this.#dragged && "playlist__song--dragged",
    );
    const name = fileName(file);
    return html`<div class=${look}>
      <span class="playlist__grip" onpointerdown=${(event: PointerEvent) => this.#drag(event, id)}>≡</span>
      <button class="playlist__name" title=${error} onclick=${() => this.#send({ do: "chooseSong", song: id })}>${name}</button>
      <span class="playlist__facts">${facts(song, music)}</span>
      <button class="playlist__remove" aria-label=${`remove ${name}`} disabled=${plays} onclick=${() => this.#send({ do: "dropSong", song: id })}>✕</button>
    </div>`;
  }

  #drag(down: PointerEvent, song: MusicSongId): void {
    down.preventDefault();
    const songs = this.#music?.songs ?? [];
    this.#dragged = song;
    followPointer(down, this.element, {
      move: ({ clientY }) => {
        this.#scroll(clientY);
        const to = this.#placeAt(clientY);
        if (to < 0) return;
        this.#order = movedTo(songs, song, to);
        this.draw(this.#music!);
      },
      done: ({ isDrag, isKept }) => {
        this.#dragged = null;
        const isMoved = isDrag && isKept && this.#order !== null;
        if (isMoved) this.#send({ do: "moveSong", song, before: songAfter(this.#order!, song) });
        else this.#order = null;
        this.draw(this.#music!);
      },
    });
  }

  /** The place in the list at the height `y` of the page; -1: beside it. */
  #placeAt(y: number): number {
    return [...this.element.children].findIndex((row) => {
      const { top, bottom } = row.getBoundingClientRect();
      return y >= top && y < bottom;
    });
  }

  #scroll(y: number): void {
    const { top, bottom } = this.element.getBoundingClientRect();
    if (y < top + EDGE) this.element.scrollTop -= SCROLL;
    if (y > bottom - EDGE) this.element.scrollTop += SCROLL;
  }
}

/** By how much it is matched to the others, and how long it is; or what it waits for. */
function facts({ error, seconds, gain }: MusicSong, { matchLoudness }: MusicPart): (HTMLElement | null)[] | string {
  if (error) return "cannot be read";
  if (seconds === null) return "…";
  const matched: HTMLElement | null = matchLoudness && gain !== null ? html<HTMLElement>`<span class="playlist__gain">${gainText(gain)}</span>` : null;
  return [matched, html<HTMLElement>`<span class="playlist__length">${clockText(seconds)}</span>`];
}
