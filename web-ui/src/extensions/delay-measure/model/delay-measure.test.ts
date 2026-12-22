import { describe, expect, it } from "vitest";
import { audioOnsets, joined } from "./audio-onsets.ts";
import { clockOffset, onPageClock } from "./clock.ts";
import { calibrated, FLASHES, measured, outputChoices, flashInterruption, readCalibration, resultLine, type CameraLateness, type Measurement } from "./delay-measure-model.ts";
import { pairedDifferences } from "./pairs.ts";
import { robust } from "./robust.ts";
import { clapTimes, flashTimes, type CameraFrame } from "./video-events.ts";
import type { Me, Route } from "../../../generated/index.ts";

const RATE = 48000;

/** The same numbers every run. */
function random(seed: number): () => number {
  let state = seed;
  return () => {
    state = (state * 1103515245 + 12345) % 2147483648;
    return state / 2147483648;
  };
}

/** `seconds` of a quiet room with a sound at each of `at` (s): the test's click (two tones dying in 5 ms) or a clap (noise). */
function room(seconds: number, at: readonly number[], kind: "click" | "clap", level = 0.3): Float32Array {
  const next = random(7);
  const samples = Float32Array.from({ length: seconds * RATE }, () => (next() - 0.5) * 0.002);
  for (const start of at) {
    const first = Math.round(start * RATE);
    for (let i = 0; i < 0.03 * RATE && first + i < samples.length; i++) {
      const time = i / RATE;
      const sound = kind === "click" ? Math.cos(2 * Math.PI * 2000 * time) : next() - 0.5;
      samples[first + i] += level * sound * Math.exp(-time / (kind === "click" ? 0.0015 : 0.006));
    }
  }
  return samples;
}

/** What a camera sees: frames `period` ms apart, each the mean of `scene` over its exposure (its whole period), stamped `late` ms after
 *  the exposure ends and `jitter` ms off at random; frames in `missing` never come. */
function camera(scene: (ms: number) => number[], options: { from: number; to: number; period: number; late: number; jitter: number; missing?: number[] }): CameraFrame[] {
  const next = random(11);
  const frames: CameraFrame[] = [];
  for (let k = 0, end = options.from; end < options.to; k++, end += options.period) {
    if (options.missing?.includes(k)) continue;
    const exposure = Array.from({ length: Math.round(options.period) }, (_, ms) => scene(end - options.period + ms + 0.5));
    const cells = exposure[0].map((_, c) => exposure.reduce((sum, each) => sum + each[c], 0) / exposure.length);
    frames.push({ time: end + options.late + (next() - 0.5) * 2 * options.jitter, cells });
  }
  return frames;
}

/** A room of 100 cells: a wall in 6 of them, white for `flashMs` from each of `flashes` (ms). */
function wall(flashes: readonly number[], flashMs: number): (ms: number) => number[] {
  return (ms) => {
    const white = flashes.some((at) => ms >= at && ms < at + flashMs);
    return Array.from({ length: 100 }, (_, c) => (c < 6 && white ? 230 : 40 + (c % 7)));
  };
}

/** Hands in 10 of 100 cells: moving faster and faster for 150 ms until they meet at each of `claps` (ms), still for 200 ms, then
 *  slowly apart again. */
function hands(claps: readonly number[]): (ms: number) => number[] {
  return (ms) => {
    const clap = claps.find((at) => ms > at - 150 && ms < at + 700);
    const closing = clap === undefined ? 0 : Math.min(1, ((ms - (clap - 150)) / 150) ** 2, 1 - (ms - clap - 200) / 500);
    return Array.from({ length: 100 }, (_, c) => (c < 10 ? 60 + 120 * closing : 50));
  };
}

const ms = (seconds: readonly number[]) => seconds.map((each) => each * 1000);

describe("sound onsets", () => {
  it("finds clicks to the sample, once each, also when one is heard twice", () => {
    const at = [1.0, 2.0, 3.0003];
    // (the second one twice: an echo 30 ms later)
    const onsets = audioOnsets({ samples: room(4, [...at, 2.03], "click"), rate: RATE, start: 10 });
    expect(onsets.length).toBe(3);
    onsets.forEach((onset, i) => expect(Math.abs(onset - 10 - at[i])).toBeLessThan(0.0002));
  });

  it("finds claps; the room alone has none", () => {
    expect(audioOnsets({ samples: room(2, [], "clap"), rate: RATE, start: 0 })).toEqual([]);
    const onsets = audioOnsets({ samples: room(3, [0.5, 1.5], "clap", 0.5), rate: RATE, start: 0 });
    expect(onsets.map((onset) => Math.round(onset * 1000))).toEqual([500, 1500]);
  });

  it("the sound's clock onto the page's", () => {
    const offset = clockOffset([0, 1, 2, 3, 4].map((k) => ({ context: k, page: 5000 + k * 1000 + (k % 2) * 3 })));
    expect(offset).toBe(5000);
    expect(onPageClock(2.5, offset)).toBe(7500);
  });
});

describe("pictures", () => {
  it("a flash's beginning, between camera frames by how much each saw of it", () => {
    for (const phase of [0, 5, 11, 17, 23, 29]) {
      const flashes = [1000 + phase, 2000 + phase];
      const frames = camera(wall(flashes, 20), { from: 0, to: 3000, period: 1000 / 30, late: 0, jitter: 0 });
      const found = flashTimes(frames, 20);
      expect(found.length).toBe(2);
      // (a camera frame stamped at the end of its exposure: half a frame late on average, never a whole one)
      found.forEach((time, i) => expect(time - flashes[i]).toBeGreaterThan(-12));
      found.forEach((time, i) => expect(time - flashes[i]).toBeLessThan(34));
    }
  });

  it("claps where the hands stop", () => {
    const claps = [1000, 2000, 3000];
    const found = clapTimes(camera(hands(claps), { from: 0, to: 4000, period: 1000 / 30, late: 0, jitter: 0 }));
    expect(found.length).toBe(3);
    // (as a flash's centre is: half a frame late, stamped at the end of the exposure)
    found.forEach((time, i) => expect(Math.abs(time - claps[i] - 20)).toBeLessThan(8));
  });
});

describe("pairs and outliers", () => {
  it("each flash with its click; a missed flash and a cough are left out", () => {
    const seen = [1100, 2100, 4100];
    const heard = [1050, 2050, 2500, 3050, 4050];
    expect(pairedDifferences(seen, heard, { least: -450, most: 450, likely: 0 })).toEqual([50, 50, 50]);
  });

  it("drops what is far off, keeps a camera's frame steps", () => {
    const result = robust([40, 41, 39, 73, 40, 42, 38, -60], 8)!;
    expect([result.value, result.count, result.dropped]).toEqual([40, 6, 2]);
    expect(robust([40, 40, 40, 73, 40, 40], 8)!.dropped).toBe(1);
  });
});

/**
 * The whole measurement on a simulated room: the camera's picture comes 70 ms late in the page and jitters by ±4 ms, the microphone
 * is 15 ms late; the wall shows a flash 42 ms after its click is heard. A frame is missing, a click is heard twice.
 */
describe("a delay test", () => {
  const [cameraLate, microphoneLate, soundEarly] = [70, 15, 42];
  const camera30 = { period: 1000 / 30, late: cameraLate, jitter: 4 };

  function calibration(): CameraLateness {
    const claps = [1013, 2027, 3041, 4009, 5033];
    const frames = camera(hands(claps), { ...camera30, from: 0, to: 6000 });
    const onsets = audioOnsets({ samples: room(6, claps.map((at) => at / 1000), "clap", 0.5), rate: RATE, start: microphoneLate / 1000 });
    const result = calibrated(frames, ms(onsets));
    if ("failed" in result) throw new Error(result.failed);
    return result;
  }

  function test(delay: number, early = soundEarly): Measurement {
    const clicks = Array.from({ length: FLASHES }, (_, k) => 1000 + k * 1000 + (k * 7) % 31);
    const flashes = clicks.map((at) => at + early);
    const frames = camera(wall(flashes, 20), { ...camera30, from: 0, to: 10000, missing: [3 * 30 + 1, 3 * 30 + 2] });
    const heard = [...clicks, clicks[5] + 40].map((at) => at / 1000);
    const onsets = audioOnsets({ samples: room(10, heard, "click"), rate: RATE, start: microphoneLate / 1000 });
    const result = measured(frames, ms(onsets), { camera: calibration(), delay, flashMs: 20 });
    if ("failed" in result) throw new Error(result.failed);
    return result;
  }

  it("calibrates the camera to a few ms", () => {
    // (half a frame late, as flashes are: see clapTimes)
    expect(Math.abs(calibration().late - (cameraLate - microphoneLate) - 17)).toBeLessThan(6);
  });

  it("finds how early the sound is, and the delay that makes it meet the picture", () => {
    const result = test(40);
    expect(Math.abs(result.soundEarly - soundEarly)).toBeLessThan(7);
    expect(result.flashes).toBeGreaterThanOrEqual(FLASHES - 1);
    expect(result.delay).toBe(Math.round(40 + result.soundEarly));
  });

  it("sound late: a smaller delay", () => {
    const result = test(120, -30);
    expect(result.soundEarly).toBeLessThan(-20);
    expect(result.delay).toBeLessThan(100);
    expect(resultLine(result)).toMatch(/^Sound \d+ ms late · ±\d+ ms · \d flashes$/);
  });
});

describe("words", () => {
  it("the result", () => {
    expect(resultLine({ soundEarly: 41.6, spread: 5.7, flashes: 8, delay: 82 })).toBe("Sound 42 ms early · ±6 ms · 8 flashes");
    expect(resultLine({ soundEarly: 0.3, spread: 2, flashes: 7, delay: 40 })).toBe("Sound on time · ±2 ms · 7 flashes");
  });

  it("a kept calibration, or none", () => {
    expect(readCalibration(JSON.stringify({ late: 64, spread: 5, claps: 5 }))).toEqual({ late: 64, spread: 5, claps: 5 });
    expect(readCalibration("{")).toBeNull();
    expect(readCalibration(JSON.stringify({ late: "x" }))).toBeNull();
  });

  it("outputs and who sees the flashes", () => {
    const routes = [
      { syphon: "wall", me: "A", feed: "program" },
      { decklink: "card:1080p50:fill", me: "A", feed: "program", open: false },
      { multiview: true, me: "", feed: "program", window: { id: 1 } },
    ] as Route[];
    const choices = outputChoices(routes);
    expect(choices.map(({ label }) => label)).toEqual(["wall · A program", "Window 1 · multiview"]);
    const me = { name: "A", program: { scene: "x" }, dsks: [], fadeToBlack: { on: false } } as unknown as Me;
    expect(flashInterruption(choices[0], [me]).onAir).toEqual(["A"]);
    expect(flashInterruption(choices[1], [me]).onAir).toEqual([]);
  });
});

describe("the microphone's pieces", () => {
  it("joined at their frames, a gap silent", () => {
    const piece = (frame: number, values: number[]) => ({ frame, samples: Float32Array.from(values) });
    const recording = joined([piece(100, [1, 2]), piece(102, [3]), piece(105, [4, 5]), piece(106, [9, 6])], 10);
    expect([...recording.samples]).toEqual([1, 2, 3, 0, 0, 4, 5, 6]);
    expect(recording.start).toBe(10);
  });
});
