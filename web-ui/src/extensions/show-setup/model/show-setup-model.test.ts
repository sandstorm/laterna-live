import { describe, expect, it } from "vitest";
import type { FoundShowView, ShowSetup } from "../../../generated/index.ts";
import { testMe, testState } from "../../../testing/testing.ts";
import { openInterruption } from "./interruptions.ts";
import { ShowSetupModel, type ShowSetupServer } from "./show-setup-model.ts";

const party: FoundShowView = { name: "party", folder: "/shows/party", mes: ["LED", "KEY"], scenes: 1 };

function model(server: Partial<ShowSetupServer>) {
  const loads: number[] = [];
  const load = () => Promise.resolve({ groups: [], loaded: loads.push(1) } as unknown as ShowSetup);
  return { loads, model: new ShowSetupModel({ load, ...server } as ShowSetupServer) };
}

describe("the show's folders", () => {
  it("are loaded again after a change, and an error is said", async () => {
    let error: string | undefined;
    const { model: setup, loads } = model({ editGroups: () => Promise.resolve({ ok: !error, error }) });
    expect(await setup.editGroups({ do: "remove", folder: "led" })).toBe(true);
    error = "a timeline is on air";
    expect(await setup.editGroups({ do: "remove", folder: "lt" })).toBe(false);
    expect([loads.length, setup.message, setup.isBusy]).toEqual([1, "a timeline is on air", false]);
  });
});

describe("another show", () => {
  it("is checked first, and what is wrong with it is said", async () => {
    const { model: setup } = model({ find: (folder) => Promise.resolve(folder === "party" ? { show: party, error: null } : { show: null, error: "there is no show" }) });
    expect([await setup.find("x"), setup.message]).toEqual([null, "there is no show"]);
    expect([await setup.find("party"), setup.message]).toEqual([party, ""]);
  });

  it("is not opened when the switcher does not answer", async () => {
    const { model: setup } = model({ open: () => Promise.reject(new Error("offline")) });
    expect([await setup.open(party), setup.message]).toEqual([false, "the switcher is not reachable"]);
  });
});

describe("what is asked before", () => {
  const state = () => testState();

  it("names the MEs on air when another show opens", () => {
    const show = state();
    show.live.mes.push(testMe("OFF", { program: null }), testMe("BLACK", { fadeToBlack: { on: true, level: 1, rate: 1 } }));
    const { question, onAir, effects } = openInterruption(show, "gig", party);
    expect([question, onAir]).toEqual(["Open party instead of gig?", ["STAGE"]]);
    expect(effects[1]).toContain("2 MEs (LED, KEY) and 1 scene.");
  });
});
