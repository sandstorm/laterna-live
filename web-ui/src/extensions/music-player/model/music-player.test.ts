import { expect, test } from "vitest";
import type { MusicPart, MusicSong } from "../../../generated/index.ts";
import { testState } from "../../../testing/testing.ts";
import { MusicClock } from "./music-clock.ts";
import { overview } from "./overview.ts";
import { clockText, gainText, movedTo, songAfter } from "./playlist.ts";

const songs: MusicSong[] = [1, 2, 3].map((id) => ({ id, file: `${id}.mp3`, error: null, seconds: 100, gain: 0 }));
const music = (more: Partial<MusicPart>): MusicPart => ({ ...testState().music, songs, current: 1, next: 2, ...more });

test("the time goes on from what the show said last, up to the song's end", () => {
  const clock = new MusicClock();
  const playing = music({ state: "playing", position: 10 });
  clock.tell(playing, 1000);
  clock.tell(playing, 3000);
  expect([clock.position(1000), clock.position(3500), clock.position(200_000)]).toEqual([10, 12.5, 100]);
  clock.tell(music({ state: "stopped", position: 40 }), 4000);
  expect(clock.position(9000)).toBe(40);
});

test("a song moves up and down the playlist", () => {
  const order = (list: MusicSong[]) => list.map(({ id }) => id);
  expect(order(movedTo(songs, 1, 2))).toEqual([2, 3, 1]);
  expect(order(movedTo(songs, 3, 0))).toEqual([3, 1, 2]);
  expect([songAfter(songs, 1), songAfter(songs, 3)]).toEqual([2, null]);
});

test("times and dB", () => {
  expect([clockText(0), clockText(65.9), clockText(3600)]).toEqual(["0:00", "1:05", "60:00"]);
  expect([gainText(3.6), gainText(-2.4), gainText(-0.2)]).toEqual(["+4 dB", "−2 dB", "±0 dB"]);
});

test("a long waveform in a few parts", () => {
  expect(overview(new Uint8Array([0, 100, 200, 200]), 2)).toEqual([0.25, 1]);
  expect(overview(new Uint8Array(), 2)).toEqual([0, 0]);
});
