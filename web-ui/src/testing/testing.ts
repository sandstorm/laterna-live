import type { Me, Scene, UiState } from "../generated/index.ts";

/** A small show: eight scenes "g/s0".."g/s7" in group "g", one ME "STAGE" with two DSKs. */
export function testState(): UiState {
  const scenes = Array.from({ length: 8 }, (_, k) => testScene(`g/s${k}`));
  return {
    show: {
      build: "b", startNote: null, groups: [{ name: "g" }], scenes, arrangement: { order: [], buttons: {}, banks: {} }, selected: null, activeMe: 0,
      editor: false, setupOffAir: false, mode: "setup", editorReload: "preview", windowMode: "windows",
    },
    controls: {},
    live: { mes: [testMe("STAGE")], beat: {}, controller: { device: null, me: "STAGE", bank: 0, firstColumn: 0, selected: null, faders: [] }, renderJob: null, scenes: {} },
    timelines: [],
    sound: {
      settings: { outputs: [{ id: 1, name: "Left", device: "", channel: 1, level: 0, role: "pa" }, { id: 2, name: "Right", device: "", channel: 2, level: 0, role: "pa" }], delay: 0 },
      now: { devices: [], open: null, warnings: [] },
      folders: [],
      songs: {},
    },
    music: { songs: [], folder: null, current: null, next: null, state: "stopped", position: 0, volume: 0.8, afterSong: "keepGoing", matchLoudness: true, outputs: [1, 2], heldBy: null },
    log: [],
  } as unknown as UiState;
}

export function testScene(id: string, more: Partial<Scene> = {}): Scene {
  const name = id.split("/").at(-1)!;
  return { id, name, group: 0, look: { role: "background" }, usuallyRestarts: false, note: null, kind: "cables", params: [], images: null, paramsKnown: true, edit: null, thumbnail: null, ...more } as Scene;
}

export function testMe(name: string, more: Partial<Me> = {}): Me {
  const dsk = { source: null, onAir: false, level: 0, tie: false, rate: 1 };
  return {
    name, size: [1920, 1080], program: { scene: "g/s0" }, preview: { scene: "g/s1" }, transitionPosition: null, transitionRate: 1, brightness: 1, automix: null,
    keepsColors: "off", bank: 0, windowOpen: false, windowFullScreen: false, measuredFps: 50, error: null, warnings: [], loading: [], down: [], displayFit: null, timing: null, dsks: [dsk, dsk], ...more,
  } as unknown as Me;
}
