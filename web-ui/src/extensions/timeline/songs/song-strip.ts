import type { BeatGrid, Song, SongFile } from "../../../generated/index.ts";
import { classes, html, morphChildren } from "../../../hosts/dom/dom.ts";
import { BuiltFrom } from "../built-from.ts";
import type { Editor } from "../editor/editor.ts";
import { scaled, withFirstBeat, withTempo } from "../model/songs/beats.ts";
import { outputsOf, songOutputs, toggled, type ChannelOutputs } from "../model/songs/channel-outputs.ts";
import { songAt, withChangedSong } from "../model/songs/songs.ts";
import { timeText } from "../model/transport/time-text.ts";
import { fileName } from "../../../core/sound-files/sound-files.ts";
import { songProblem } from "./song-box.ts";
import "./song-strip.css";

/** How far a tap moves the first beat (seconds). */
const NUDGE = 0.01;

/** The selected song: its beat, to be corrected, and the outputs its channels are heard on. */
export class SongStrip {
  readonly element = html`<div class="song-strip" hidden></div>`;
  readonly #editor: Editor;
  readonly #from = new BuiltFrom();

  constructor(editor: Editor) {
    this.#editor = editor;
  }

  draw(): void {
    const { selectedSong: song, canEditSongs, songFiles } = this.#editor;
    this.element.hidden = !song;
    if (!song) return;
    if (!this.#from.isOutdated(song, JSON.stringify(songFiles), this.#editor.show.state.sound.settings, canEditSongs)) return;
    const file = songFiles.find((each) => each.file === song.file);
    const problem = songProblem(file);
    this.element.classList.toggle("song-strip--locked", !canEditSongs);
    morphChildren(this.element, [
      html`<div class="song-strip__title">${fileName(song.file)}<span class="song-strip__kind">song · ${timeText(song.length)}${song.from > 0 ? ` from ${timeText(song.from)} of the file` : ""}</span></div>`,
      ...(problem ? [html`<p class="song-strip__problem">It is not heard: ${problem}.</p>`] : []),
      row("Tempo", this.#tempo(song, file)),
      row("First beat", this.#firstBeat(song)),
      ...(file?.channels ? [row("Heard on", this.#outputs(song, file.channels))] : []),
    ]);
  }

  #tempo(song: Song, file: SongFile | undefined): HTMLElement[] {
    const { grid } = song;
    const found = file?.beat;
    const isFound = !!found && Math.abs(found.bpm - grid.bpm) < 0.005 && Math.abs(found.first - grid.first) < 0.0005;
    const setGrid = (change: (grid: BeatGrid) => BeatGrid) => () => this.#setGrid(song, change);
    return [
      this.#number(grid.bpm, 2, { label: "beats per minute", save: (bpm) => this.#setGrid(song, (now) => withTempo(now, bpm)) }),
      html`<span class="song-strip__unit">bpm</span>`,
      button("÷ 2", "half as many beats", setGrid((now) => scaled(now, 0.5))),
      button("× 2", "twice as many beats", setGrid((now) => scaled(now, 2))),
      ...(found && !isFound ? [button(`as found: ${found.bpm.toFixed(2)}`, "the tempo and first beat found in the sound", setGrid(() => ({ ...found, pins: [] })))] : []),
    ];
  }

  #firstBeat(song: Song): HTMLElement[] {
    const { first } = song.grid;
    const setFirst = (at: (first: number) => number) => () => this.#setGrid(song, (now) => withFirstBeat(now, at(now.first)));
    const here = button("at the playhead", "a bar begins where the playhead is", () => this.#firstAtPlayhead(song));
    return [
      this.#number(first, 3, { label: "first beat, seconds in the file", save: (at) => this.#setGrid(song, (now) => withFirstBeat(now, at)) }),
      html`<span class="song-strip__unit">s</span>`,
      button("−10 ms", "earlier", setFirst((at) => at - NUDGE)),
      button("+10 ms", "later", setFirst((at) => at + NUDGE)),
      here,
    ];
  }

  #firstAtPlayhead(song: Song): void {
    const { playhead, session } = this.#editor;
    const isThere = session.timeline && songAt(session.timeline, playhead)?.id === song.id;
    if (!isThere) return this.#editor.say("put the playhead on the first beat of a bar in this song");
    this.#setGrid(song, (now) => withFirstBeat(now, playhead - song.start + song.from));
  }

  /** A line per channel of the file, a button per output. */
  #outputs(song: Song, channels: number): HTMLElement[] {
    const { settings } = this.#editor.show.state.sound;
    const heard = outputsOf(settings, channels, song.outputs);
    const line = (ids: number[], channel: number) => html`<div class="song-strip__channel">
      <span class="song-strip__unit">channel ${channel + 1}</span>
      ${songOutputs(settings).map(({ id, name }) => {
        const isOn = ids.includes(id);
        return html`<button class=${classes("song-strip__button", isOn && "song-strip__button--on")} aria-pressed=${String(isOn)} onclick=${() => this.#setOutputs(song, toggled(heard, channel, id))}>${name || `output ${id}`}</button>`;
      })}
      ${ids.length ? null : html`<span class="song-strip__silent">not heard</span>`}
    </div>`;
    const usual = song.outputs ? [button("as usual", "the channels on the first outputs, in order", () => this.#setOutputs(song))] : [];
    return [html`<div class="song-strip__channels">${heard.map(line)}${usual}</div>`];
  }

  #setOutputs(song: Song, outputs?: ChannelOutputs): void {
    this.#editor.session.change((now) => withChangedSong(now, song.id, ({ outputs: _before, ...others }) => (outputs ? { ...others, outputs } : others)));
  }

  #setGrid(song: Song, change: (grid: BeatGrid) => BeatGrid): void {
    this.#editor.session.change((now) => withChangedSong(now, song.id, (before) => ({ ...before, grid: change(before.grid) })));
  }

  /** A field whose number counts when it is left, or with Enter. */
  #number(value: number, digits: number, { label, save }: { label: string; save(value: number): void }): HTMLElement {
    const changed = (event: Event) => {
      const input = event.target as HTMLInputElement;
      const typed = parseFloat(input.value.replace(",", "."));
      if (Number.isFinite(typed)) save(typed);
      else input.value = value.toFixed(digits);
    };
    const leaveOnEnter = (event: KeyboardEvent) => {
      if (event.key === "Enter") (event.target as HTMLInputElement).blur();
    };
    return html`<input class="field song-strip__number" inputmode="decimal" aria-label=${label} value=${value.toFixed(digits)} onchange=${changed} onkeydown=${leaveOnEnter}>`;
  }
}

function row(label: string, content: HTMLElement[]): HTMLElement {
  return html`<div class="song-strip__row"><span class="song-strip__label">${label}</span><div class="song-strip__content">${content}</div></div>`;
}

function button(label: string, hint: string, act: () => void): HTMLElement {
  return html`<button class="song-strip__button" title=${hint} onclick=${act}>${label}</button>`;
}
