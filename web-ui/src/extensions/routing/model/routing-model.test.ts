import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Outputs, RoutingReply, RoutingRequest } from "../../../generated/index.ts";
import { MULTIVIEW, outputKey } from "./outputs/output.ts";
import { newMe } from "./mes/me-edits.ts";
import { findMe } from "./plan/mes.ts";
import { findOutput } from "./plan/plan.ts";
import { LOADED_AGAIN, RoutingModel } from "./routing-model.ts";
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

  it("puts the outputs in another order", async () => {
    const keys = model.draft.routes.map(outputKey);
    model.reorder([...keys].reverse());
    await settled();
    expect(sent[0].routes.map(outputKey)).toEqual([...keys].reverse());
    expect([model.message, model.waiting]).toEqual(["outputs: other order", []]);
    model.reorder([...keys].reverse());
    expect([sent.length, model.undoSteps]).toEqual([1, 1]);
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

describe("two devices", () => {
  it("send the routing they edited from, and the next one after their own change", async () => {
    reply = async () => ({ ok: true, revision: 5 });
    model.change(WINDOW, { name: "Beamer" });
    await settled();
    model.change(WINDOW, { name: "Wall" });
    await settled();
    expect(sent.map(({ revision }) => revision)).toEqual([4, 5]);
  });

  it("take the show's routing again when another device changed it", async () => {
    info = testOutputs({ revision: 9, routes: testOutputs().routes.map((route) => ({ ...route, name: "Other" })) });
    reply = async () => ({ ok: false, error: "the routing changed on another device", stale: true });
    model.change(WINDOW, { name: "Beamer" });
    await settled();
    await vi.waitFor(() => expect(model.message).toBe(LOADED_AGAIN));
    expect([draftOf(WINDOW)!.name, model.undoSteps]).toEqual(["Other", 0]);
    reply = async () => ({ ok: true, revision: 10 });
    model.change(WINDOW, { name: "Beamer" });
    await settled();
    expect(sent.at(-1)!.revision).toBe(9);
  });

  it("do not check a drag", async () => {
    model.adjust(WINDOW, { trim: 0.5 });
    model.endAdjust();
    await vi.waitFor(() => expect(sent.length).toBeGreaterThan(0));
    expect(sent.every(({ adjust, revision }) => adjust && revision === undefined)).toBe(true);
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

describe("the MEs", () => {
  const LED = "syphon:Laterna";
  const section = { x: 512, y: 128, width: 1024, height: 256, angle: 0 };
  const led = () => findMe(model.draft, "LED")!;

  it("wait, with the sections made for another size, and go as one", async () => {
    model.arrange("LED", { width: 1024, height: 256 }, new Map([[LED, section]]));
    expect([draftOf(LED)!.section, model.waiting, sent, model.undoSteps]).toEqual([section, ["LED: 768×256 → 1024×256", "Syphon “Laterna”: the whole picture → 1024×256 at 512, 128"], [], 1]);
    model.changeMe("LED", { ...led(), name: "WALL" });
    model.addMe(newMe(model.draft.mes));
    expect(sent).toEqual([]);
    reply = async () => ({ ok: true, restarts: true });
    await model.apply();
    expect(sent).toMatchObject([{ restart: true, mes: [{ was: "STAGE" }, { was: "LED", name: "WALL", width: 1024 }, { was: null, name: "ME 3" }], routes: [{ me: "STAGE" }, {}, { me: "WALL", section }] }]);
    expect(model.waiting).toEqual([]);
  });

  it("stay in the draft while other edits go on, on the names of now", async () => {
    model.changeMe("LED", { ...led(), name: "WALL" });
    model.change(LED, { name: "Wall" });
    await settled();
    expect(sent).toMatchObject([{ routes: [{}, {}, { me: "LED", name: "Wall" }] }]);
    expect([sent[0].mes, draftOf(LED)!.me, model.waiting]).toEqual([undefined, "WALL", ["LED: LED → WALL"]]);
  });

  it("are undone and discarded without a word to the show", () => {
    model.removeMe("LED");
    expect([draftOf(LED), model.waiting.length]).toEqual([undefined, 2]);
    model.undo();
    expect([draftOf(LED)!.me, model.waiting]).toEqual(["LED", []]);
    model.arrange("LED", { width: 1024, height: 256 }, new Map([[LED, section]]));
    model.discard();
    expect([led().width, draftOf(LED)!.section, model.waiting, sent]).toEqual([768, undefined, [], []]);
  });

  it("a section dragged on a size that waits, waits too; it is one step to undo", async () => {
    model.changeMe("LED", { ...led(), width: 1024 });
    model.adjust(LED, { section });
    model.adjust(LED, { section: { ...section, x: 600 } });
    model.endAdjust();
    expect([sent, draftOf(LED)!.section!.x, findOutput(model.applied, LED)!.section, model.undoSteps]).toEqual([[], 600, undefined, 2]);
    model.adjust(LED, { trim: 0.5 });
    model.endAdjust();
    expect(sent.at(-1), "its brightness does not").toMatchObject({ adjust: true, routes: [{}, {}, { trim: 0.5 }] });
    expect(sent.at(-1)!.routes[2].section).toBeUndefined();
  });

  it("only one of them: no new start, taken from the show anew", async () => {
    model.changeMe("LED", { ...led(), name: "WALL" });
    const now = testOutputs();
    info = { ...now, run: 2, mes: [now.mes[0], { ...now.mes[1], name: "WALL" }], routes: now.routes.map((route) => (route.me === "LED" ? { ...route, me: "WALL" } : route)) };
    await model.apply();
    expect([model.message, model.draft.mes[1].was, draftOf(LED)!.me, model.waiting, model.undoSteps]).toEqual(["applied", "WALL", "WALL", [], 0]);
  });

  it("wait on when they are refused", async () => {
    reply = async () => ({ ok: false, error: "ME LED: no" });
    model.changeMe("LED", { ...led(), dsks: 4 });
    await model.apply();
    expect([model.message, model.waiting]).toEqual(["not applied: ME LED: no", ["LED: 0 DSKs → 4 DSKs"]]);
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
