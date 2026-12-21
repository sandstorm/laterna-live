import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Outputs, RoutingReply, RoutingRequest } from "../../../generated/index.ts";
import { MULTIVIEW } from "./outputs/output.ts";
import { findOutput } from "./plan/plan.ts";
import { RoutingModel } from "./routing-model.ts";
import { testOutputs } from "./test-outputs.ts";

const WINDOW = "window:1";
const CARD = "decklink:1";

let info: Outputs;
let sent: RoutingRequest[];
let reply: () => Promise<RoutingReply>;
let model: RoutingModel;

beforeEach(async () => {
  info = testOutputs();
  sent = [];
  reply = async () => ({ ok: true });
  model = new RoutingModel({
    load: async () => info,
    send: (request) => (sent.push(request), reply()),
    retry: async () => ({ ok: true }),
  });
  await model.load();
});

const settled = () => vi.waitFor(() => expect(model.isSending).toBe(false));
const draftOf = (key: string) => findOutput(model.draft, key);

describe("an edit", () => {
  it("goes to the show at once, and can be undone", async () => {
    model.change(WINDOW, { name: "Beamer" });
    await settled();
    expect(sent[0].routes[0]).toMatchObject({ window: { id: 1 }, me: "STAGE", name: "Beamer" });
    expect([model.message, model.undoSteps]).toEqual(["Window 1: called “Beamer”", 1]);
    model.undo();
    await settled();
    expect(draftOf(WINDOW)!.name).toBeUndefined();
    expect([model.message, model.undoSteps, sent.length]).toEqual(["undone: Window 1: called “Beamer”", 0, 2]);
  });

  it("is taken back when it is refused, or nobody answers", async () => {
    reply = async () => ({ ok: false, error: "no such display" });
    model.change(WINDOW, { name: "Beamer" });
    await settled();
    expect([draftOf(WINDOW)!.name, model.message, model.undoSteps]).toEqual([undefined, "not changed: no such display", 0]);
    reply = () => Promise.reject(new Error());
    model.remove(WINDOW);
    await settled();
    expect([!!draftOf(WINDOW), model.message]).toEqual([true, "not changed: switcher not reachable"]);
  });

  it("made while another is on its way goes after it", async () => {
    model.change(CARD, { name: "Keyer" });
    model.change(WINDOW, { ftb: false });
    expect(sent).toHaveLength(1);
    await vi.waitFor(() => expect(sent).toHaveLength(2));
    await settled();
    expect([sent[1].routes[0].ftb, sent[1].routes[1].name, model.undoSteps]).toEqual([false, "Keyer", 2]);
  });
});

describe("what the show starts again for", () => {
  it("waits, while other edits go on", async () => {
    model.setFrameRate(25);
    model.change(WINDOW, { name: "Beamer" });
    await settled();
    expect(sent).toHaveLength(1);
    expect(sent[0]).toMatchObject({ routes: [{ name: "Beamer" }, { decklink: "1:1080p50:fillkey" }, {}] });
    expect(sent[0].frameRate).toBeUndefined();
    expect(model.waiting).toEqual(["show: 50 → 25 fps", "DeckLink 1: 1080p50 fillkey → 1080p25 fillkey"]);
  });

  it("goes with Apply, as one", async () => {
    reply = async () => ({ ok: true, restarts: true });
    model.setFrameRate(25);
    expect((await model.apply()).restarts).toBe(true);
    expect(sent).toMatchObject([{ frameRate: 25, restart: true, routes: [{}, { decklink: "1:1080p25:fillkey" }, {}] }]);
    expect(model.waiting).toEqual([]);
  });

  it("still waits when it is refused, and when another edit is", async () => {
    reply = async () => ({ ok: false, error: "no" });
    model.switch(CARD, false);
    await model.apply();
    expect([model.message, model.waiting]).toEqual(["not applied: no", ["DeckLink 1: off"]]);
    model.change(WINDOW, { name: "Beamer" });
    await settled();
    expect([draftOf(WINDOW)!.name, model.waiting, model.undoSteps]).toEqual([undefined, ["DeckLink 1: off"], 1]);
  });

  it("is discarded, or undone, without a word to the show", () => {
    model.remove(CARD);
    model.discard();
    expect([!!draftOf(CARD), model.waiting]).toEqual([true, []]);
    model.setFrameRate(25);
    model.undo();
    expect([model.draft.frameRate, model.waiting, sent.length]).toEqual([50, [], 0]);
  });
});

describe("routing by two taps", () => {
  it("gives the chosen output the feed", async () => {
    model.routeTo({ me: "LED", feed: "clean" });
    expect([model.message, sent.length]).toEqual(["first tap an output (or its “route” button), then the feed", 0]);
    model.toggleSelected(CARD);
    expect(model.message).toBe("now tap the feed for DeckLink 1");
    model.routeTo({ me: "LED", feed: "clean" });
    await settled();
    expect([draftOf(CARD)!.me, model.selected, model.before(draftOf(CARD)!)?.me]).toEqual(["LED", null, "STAGE"]);
  });

  it("puts the multiview on several outputs, a card too", async () => {
    for (const key of [WINDOW, CARD]) {
      model.toggleSelected(key);
      model.routeTo(MULTIVIEW);
      await settled();
    }
    expect(sent[1].routes).toMatchObject([{ window: { id: 1 }, multiview: true, me: "" }, { decklink: "1:1080p50:fillkey", multiview: true, me: "" }, {}]);
  });
});

it("a brightness drag is one step to undo, and not sent for every value", async () => {
  model.adjust(CARD, { trim: 0.9 });
  model.adjust(CARD, { trim: 0.5 });
  expect([model.undoSteps, sent.length]).toEqual([1, 1]);
  model.endAdjust();
  await vi.waitFor(() => expect(sent).toHaveLength(2));
  expect(sent[1]).toMatchObject({ adjust: true, routes: [{}, { trim: 0.5 }, {}] });
  model.undo();
  await settled();
  expect(draftOf(CARD)!.trim).toBeUndefined();
});

it("sections go to the show, one step to undo", async () => {
  const section = { x: 960, y: 540, width: 1920, height: 1080, angle: 12.5 };
  model.adjust(CARD, { section });
  model.endAdjust();
  expect(sent.at(-1)).toMatchObject({ adjust: true, routes: [{}, { section }, {}] });
  model.setSections(new Map([[CARD, null]]));
  await settled();
  expect([model.message, draftOf(CARD)!.section]).toEqual(["DeckLink 1: 1920×1080 at 960, 540, 12.5° → the whole picture", undefined]);
  model.undo();
  await settled();
  expect(draftOf(CARD)!.section).toEqual(section);
});

describe("looking again", () => {
  it("follows a window closed at the computer, also where undo goes back to", async () => {
    model.setFrameRate(25);
    model.change(CARD, { name: "Keyer" });
    await settled();
    info = testOutputs({ routes: model.applied.routes.map((route) => (route.window ? { ...route, open: false } : route)) });
    await model.refresh();
    expect([draftOf(WINDOW)!.open, model.waiting.length]).toEqual([false, 2]);
    model.undo();
    expect(sent.at(-1)!.routes[0].open).toBe(false);
  });

  it("draws only when something changed, and loads another run anew", async () => {
    const drawn = vi.fn();
    model.onDidChange(drawn);
    info = testOutputs();
    await model.refresh();
    expect(drawn).not.toHaveBeenCalled();
    info = testOutputs({ down: [{ output: { decklink: "1:1080p50:fillkey", me: "STAGE", feed: "dsks" }, error: "no card" }] });
    await model.refresh();
    expect([drawn.mock.calls.length, model.errorOf(CARD)]).toEqual([1, "no card"]);
    info = testOutputs({ run: 2, mes: [{ name: "NEW", size: [16, 16], dsks: 0 }] });
    await model.refresh();
    expect(model.info!.mes[0].name).toBe("NEW");
  });
});
