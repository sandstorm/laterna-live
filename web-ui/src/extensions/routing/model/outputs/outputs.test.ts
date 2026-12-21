import { describe, expect, it } from "vitest";
import { testOutputs, windowRoute } from "../test-outputs.ts";
import { appliedPlan } from "../plan/applied.ts";
import { deckLinkNotes, deckLinkText, modeRate, parseDeckLink } from "./decklink.ts";
import { feedLabel, feedsOf } from "./feeds.ts";
import { titleOf } from "./names.ts";
import { MULTIVIEW, outputKey, type OutputRoute } from "./output.ts";
import { testImageRequests } from "./test-image.ts";

const info = testOutputs();
const hdmi = windowRoute(1, { window: { id: 1, display: 1, fullScreen: true, keepAfloat: true } });
const card: OutputRoute = { decklink: "1:1080p50:fillkey", me: "STAGE", feed: "dsks", open: true };

describe("names", () => {
  it("says where a window is", () => {
    expect(titleOf(hdmi, info)).toEqual({ icon: "HDMI", name: "Window 1", what: "full screen on Beamer" });
    expect(titleOf(windowRoute(2), info)).toEqual({ icon: "WIN", name: "Window 2", what: "windowed on LED wall" });
    expect(titleOf(windowRoute(2, { window: { id: 2, display: 4, fullScreen: false, keepAfloat: true } }), info).what).toBe("windowed on display 5 (not connected now), kept afloat");
  });

  it("puts the given name first, and keeps what the device calls itself", () => {
    expect(titleOf({ ...card, name: "Keyer" }, info)).toEqual({ icon: "SDI", name: "Keyer", what: "DeckLink 1 · DeckLink Duo" });
  });

  it("a window keeps its key whatever it shows", () => {
    expect(outputKey(windowRoute(2, MULTIVIEW))).toBe(outputKey(windowRoute(2)));
  });
});

describe("test image", () => {
  const routes = [hdmi, { ...card, name: "Keyer" }, windowRoute(2, { open: false })];

  it("does not flash when only the held output shows it", () => {
    const requests = testImageRequests(routes, info, { all: false, held: outputKey(card), grid: null });
    expect(requests).toEqual([{ route: routes[1], lines: ["Keyer", "DeckLink 1 - DeckLink Duo 1080p50 fillkey"], flash: false, grid: false }]);
  });

  it("flashes on the held one while all outputs show it; one that is off shows none", () => {
    const requests = testImageRequests(routes, info, { all: true, held: outputKey(hdmi), grid: null });
    expect(requests.map(({ lines, flash }) => [lines[0], flash])).toEqual([["Window 1", true], ["Keyer", false]]);
  });
});

describe("DeckLink", () => {
  it("reads and writes a spec", () => {
    expect(parseDeckLink("2:1080i50:key:psf")).toEqual({ device: "2", mode: "1080i50", signal: "key", psf: true });
    expect(deckLinkText(parseDeckLink("2:1080i50:key:psf"))).toBe("2:1080i50:key:psf");
    expect([modeRate("1080i50"), modeRate("1080p59.94"), modeRate("x")]).toEqual([25, 59.94, null]);
  });

  it("notes what does not go together", () => {
    const texts = (route: OutputRoute) => deckLinkNotes(route, appliedPlan(info)).map(({ text }) => text);
    expect(texts(card)).toEqual([]);
    expect(texts({ ...card, feed: "program" })[0]).toMatch(/^a key signal/);
    expect(texts({ ...card, me: "LED" })).toEqual(["runs at 50 fps, and LED with it; the show is at 30", "LED is 768×256: scaled to the mode, with black bars where it does not fill it"]);
    expect(texts({ ...card, ...MULTIVIEW, decklink: "1:1080p25:fill" })).toEqual(["runs at 25 fps; the show is at 50"]);
  });
});

it("has a feed per DSK", () => {
  expect(feedsOf(1).map(({ id }) => id)).toEqual(["program", "clean", "dsk1", "dsks"]);
  expect([feedLabel("dsk8"), feedLabel("other")]).toEqual(["DSK 8", "other"]);
});
