import type { Song } from "../../../generated/index.ts";
import { sameJson } from "../../../core/json/json.ts";
import { svg } from "../../../hosts/dom/dom.ts";
import { barsOf, beatsOf } from "../model/songs/beats.ts";

/** Waveform values per second (song_view.rs). */
const PER_SECOND = 50;
/** Between two bar lines at least (px). */
const BARS_APART = 12;
/** Between two beat lines at least (px); closer than that there are only the bars. */
const BEATS_APART = 10;

/** What a song's picture is made from. */
interface WaveOf {
  readonly song: Song;
  readonly peaks: Uint8Array | null;
  readonly pixelsPerSecond: number;
}

/** The pictures of the songs, each its waveform with the lines of its bars and beats. One is kept until something else is to be seen: while a
 *  song is dragged the tracks are drawn with every frame, and a long song has thousands of points. */
export class Waves {
  #drawn = new Map<number, { of: WaveOf; element: SVGElement }>();

  of(wanted: WaveOf): SVGElement {
    const { id } = wanted.song;
    const last = this.#drawn.get(id);
    if (last && looksSame(last.of, wanted)) return last.element;
    const element = wave(wanted);
    this.#drawn.set(id, { of: wanted, element });
    return element;
  }

  /** Forgets the songs that are not there any more. */
  keepOnly(songs: readonly Song[]): void {
    const ids = new Set(songs.map(({ id }) => id));
    this.#drawn = new Map([...this.#drawn].filter(([id]) => ids.has(id)));
  }
}

function looksSame(a: WaveOf, b: WaveOf): boolean {
  const seen = ({ from, length, grid }: Song) => [from, length, grid];
  return a.peaks === b.peaks && a.pixelsPerSecond === b.pixelsPerSecond && sameJson(seen(a.song), seen(b.song));
}

function wave({ song, peaks, pixelsPerSecond }: WaveOf): SVGElement {
  const lines = (moments: number[]) => moments.map((at) => `M${(at * PER_SECOND).toFixed(2)} 0V2`).join("");
  return svg`<svg class="song__wave" preserveAspectRatio="none" viewBox=${`0 0 ${song.length * PER_SECOND} 2`}>
    ${peaks ? svg`<path class="song__loudness" d=${outline(peaks, song, pixelsPerSecond)}></path>` : null}
    <path class="song__beats" d=${lines(beatsOf(song, BEATS_APART / pixelsPerSecond))}></path>
    <path class="song__bars" d=${lines(barsOf(song, BARS_APART / pixelsPerSecond))}></path>
  </svg>`;
}

/** The outline of what is heard of the file: the loudest value for each pixel or two, above and below the middle. */
function outline(peaks: Uint8Array, { from, length }: Song, pixelsPerSecond: number): string {
  const every = Math.max(1, Math.round((PER_SECOND / pixelsPerSecond) * 1.5));
  // (at the same places of the file wherever the song begins: its picture stands still while it is trimmed)
  const first = Math.floor((from * PER_SECOND) / every) * every;
  const count = Math.ceil((length * PER_SECOND) / every) + 1;
  const points = Array.from({ length: count }, (_, k) => {
    const at = first + k * every;
    return { x: at - from * PER_SECOND, height: Math.max(0, ...peaks.subarray(at, at + every)) / 255 };
  });
  const above = points.map(({ x, height }) => `${x.toFixed(1)} ${(1 - height).toFixed(3)}`);
  const below = points.reverse().map(({ x, height }) => `${x.toFixed(1)} ${(1 + height).toFixed(3)}`);
  return `M${[...above, ...below].join("L")}Z`;
}
