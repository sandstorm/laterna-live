import { describe, expect, it } from "vitest";
import type { AudioMeasurement, MusicPart, RenderJobView } from "../../../generated/index.ts";
import { testMe, testScene, testState } from "../../../testing/testing.ts";
import { changedLooks, gainRows, isRunning, progressLine, songChoices, startInterruption } from "./renders-model.ts";

const job = (more: Partial<RenderJobView>): RenderJobView => ({ kind: "thumbnails", done: 3, of: 12, progress: { state: "running", scene: "led/x" }, failed: [], audio: null, ...more });

describe("how far a render is", () => {
  it("is said in one line", () => {
    expect(progressLine(job({}))).toBe("Thumbnails: 3 of 12 · led/x");
    expect(progressLine(job({ progress: { state: "running", scene: null } }))).toBe("Thumbnails: 3 of 12");
    expect(progressLine(job({ kind: "audioGains", progress: { state: "done" }, failed: [{ scene: "a", why: "black" }] }))).toBe("Audio gains: done, 1 without result");
    expect(progressLine(job({ progress: { state: "stopped" } }))).toBe("Thumbnails: stopped at 3 of 12");
    expect(progressLine(job({ progress: { state: "failed", error: "laterna-render is missing" } }))).toBe("Thumbnails: laterna-render is missing");
    expect([isRunning(job({})), isRunning(job({ progress: { state: "done" } })), isRunning(null)]).toEqual([true, false, false]);
  });
});

describe("the songs to measure with", () => {
  it("are those of the music player that were read", () => {
    const song = (id: number, file: string, seconds: number | null, error: string | null = null) => ({ id, file, seconds, error, gain: null });
    const music = { songs: [song(1, "a.mp3", 185), song(2, "b.mp3", null), song(3, "c.mp3", 60, "broken"), song(4, "a.mp3", 185)] } as unknown as MusicPart;
    expect(songChoices(music)).toEqual([{ file: "a.mp3", label: "a.mp3 · 3:05" }]);
  });
});

describe("what is asked before", () => {
  it("names the MEs on air and that frames may drop", () => {
    const mes = [testMe("STAGE"), testMe("OFF", { program: null }), testMe("BLACK", { fadeToBlack: { on: true, level: 1, rate: 1 } })];
    const { question, onAir, effects, confirm } = startInterruption("audioGains", mes);
    expect([question, onAir, confirm]).toEqual(["Measure the audio gains?", ["STAGE"], "measure"]);
    expect(effects.join(" ")).toContain("may drop frames");
  });
});

describe("the gains found", () => {
  const audio: AudioMeasurement = {
    song: "a.mp3",
    start: 74,
    seconds: 4,
    scenes: [
      { scene: "g/deaf", reaction: 0, unrest: 0, byReaction: null, byUnrest: null },
      { scene: "g/weak", reaction: 1, unrest: 0.5, byReaction: 4, byUnrest: 2 },
      { scene: "g/even", reaction: 2, unrest: 1, byReaction: 1.02, byUnrest: 0.5 },
    ],
  };
  const scenes = [testScene("g/deaf"), testScene("g/weak", { look: { role: "background", name: "Weak one" } }), testScene("g/even", { look: { role: "key", audioGain: 0.6 } })];

  it("show the old gain beside the new one, by reaction or by flicker", () => {
    const rows = gainRows(audio, scenes, "reaction");
    expect(rows.map(({ name, old, new: gain }) => [name, old, gain])).toEqual([["deaf", 1, null], ["Weak one", 1, 4], ["even", 0.6, 1]]);
    expect(gainRows(audio, scenes, "unrest").map((row) => row.new)).toEqual([null, 2, 0.5]);
  });

  it("change only the looks whose gain is another, the rest of the look kept", () => {
    const changes = changedLooks(gainRows(audio, scenes, "reaction"), scenes);
    expect(changes.map(({ scene, look }) => [scene.id, look])).toEqual([
      ["g/weak", { role: "background", name: "Weak one", audioGain: 4 }],
      ["g/even", { role: "key" }],
    ]);
    const applied = testState();
    applied.show.scenes = scenes.map((scene) => ({ ...scene, look: { ...scene.look, audioGain: scene.id === "g/weak" ? 4 : undefined } }));
    expect(changedLooks(gainRows(audio, applied.show.scenes, "reaction"), applied.show.scenes)).toEqual([]);
  });
});
