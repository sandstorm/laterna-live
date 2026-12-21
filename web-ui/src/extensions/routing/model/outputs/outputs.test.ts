import { describe, expect, it } from "vitest";
import { testOutputs } from "../test-outputs.ts";
import { deckLinkNotes, deckLinkText, modeRate, parseDeckLink } from "./decklink.ts";
import { feedLabel, feedsOf } from "./feeds.ts";
import { titleOf } from "./names.ts";
import { MULTIVIEW, outputKey, type OutputRoute } from "./output.ts";
import { testImageRequests } from "./test-image.ts";

const info = testOutputs();
const hdmi: OutputRoute = { window: true, me: "STAGE", feed: "program", display: 1, open: true };
const card: OutputRoute = { decklink: "1:1080p50:fillkey", me: "STAGE", feed: "dsks", open: true };

describe("names", () => {
  it("calls a window without a display a floating window", () => {
    expect(titleOf(hdmi, info)).toEqual({ icon: "HDMI", name: "HDMI STAGE", what: "Beamer" });
    expect(titleOf({ ...hdmi, display: null }, info).name).toBe("Floating window STAGE");
    expect(titleOf({ window: true, ...MULTIVIEW, display: 0 }, info).name).toBe("HDMI Multiview");
  });

  it("puts the given name first, and keeps what the device calls itself", () => {
    expect(titleOf({ ...card, name: "Keyer" }, info)).toEqual({ icon: "SDI", name: "Keyer", what: "DeckLink 1 · DeckLink Duo" });
  });

  it("gives the multiview's window a key of its own", () => {
    expect(outputKey({ window: true, ...MULTIVIEW })).not.toBe(outputKey({ window: true, me: "multiview" }));
  });
});

describe("test image", () => {
  const routes = [hdmi, { ...card, name: "Keyer" }, { ...hdmi, me: "LED", open: false }];

  it("does not flash when only the held output shows it", () => {
    const requests = testImageRequests(routes, info, { all: false, held: outputKey(card) });
    expect(requests).toEqual([{ route: routes[1], lines: ["Keyer", "DeckLink 1 - DeckLink Duo 1080p50 fillkey"], flash: false }]);
  });

  it("flashes on the held one while all outputs show it; one that is off shows none", () => {
    const requests = testImageRequests(routes, info, { all: true, held: outputKey(hdmi) });
    expect(requests.map(({ lines, flash }) => [lines[0], flash])).toEqual([["HDMI STAGE", true], ["Keyer", false]]);
  });
});

describe("DeckLink", () => {
  it("reads and writes a spec", () => {
    expect(parseDeckLink("2:1080i50:key:psf")).toEqual({ device: "2", mode: "1080i50", signal: "key", psf: true });
    expect(deckLinkText(parseDeckLink("2:1080i50:key:psf"))).toBe("2:1080i50:key:psf");
    expect([modeRate("1080i50"), modeRate("1080p59.94"), modeRate("x")]).toEqual([25, 59.94, null]);
  });

  it("notes what does not go together", () => {
    const texts = (route: OutputRoute) => deckLinkNotes(route, info, 50).map(({ text }) => text);
    expect(texts(card)).toEqual([]);
    expect(texts({ ...card, feed: "program" })[0]).toMatch(/^a key signal/);
    expect(texts({ ...card, me: "LED" })).toEqual(["runs at 50 fps, and LED with it; the show is at 30", "the mode may not fit: LED is 768×256"]);
  });
});

it("has a feed per DSK", () => {
  expect(feedsOf(1).map(({ id }) => id)).toEqual(["program", "clean", "dsk1", "dsks"]);
  expect([feedLabel("dsk8"), feedLabel("other")]).toEqual(["DSK 8", "other"]);
});
