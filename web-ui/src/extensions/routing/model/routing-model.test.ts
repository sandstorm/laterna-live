import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Outputs, RoutingReply, RoutingRequest } from "../../../generated/index.ts";
import { MULTIVIEW } from "./outputs/output.ts";
import { findOutput } from "./plan/plan.ts";
import { RoutingModel } from "./routing-model.ts";
import { testOutputs } from "./test-outputs.ts";

const STAGE = "window:STAGE";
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
    model.change(STAGE, { name: "Beamer" });
    await settled();
    expect(sent[0].routes[0]).toMatchObject({ window: true, me: "STAGE", name: "Beamer" });
    expect([model.message, model.undoSteps]).toEqual(["Floating window STAGE: called “Beamer”", 1]);
    model.undo();
    await settled();
    expect(draftOf(STAGE)!.name).toBeUndefined();
    expect([model.message, model.undoSteps, sent.length]).toEqual(["undone: Floating window STAGE: called “Beamer”", 0, 2]);
  });

  it("is taken back when it is refused, or nobody answers", async () => {
    reply = async () => ({ ok: false, error: "no such display" });
    model.change(STAGE, { display: 7 });
    await settled();
    expect([draftOf(STAGE)!.display, model.message, model.undoSteps]).toEqual([null, "not changed: no such display", 0]);
    reply = () => Promise.reject(new Error());
    model.remove(STAGE);
    await settled();
    expect([!!draftOf(STAGE), model.message]).toEqual([true, "not changed: switcher not reachable"]);
  });

  it("made while another is on its way goes after it", async () => {
    model.switch(CARD, false);
    model.change(STAGE, { ftb: false });
    expect(sent).toHaveLength(1);
    await vi.waitFor(() => expect(sent).toHaveLength(2));
    await settled();
    expect([sent[1].routes[0].ftb, sent[1].routes[1].open, model.undoSteps]).toEqual([false, false, 2]);
  });

  it("sends the frame rate only when that changes", async () => {
    model.switch(CARD, false);
    await settled();
    model.setFrameRate(25);
    await settled();
    expect(sent.map(({ frameRate }) => frameRate)).toEqual([undefined, 25]);
  });
});

describe("routing by two taps", () => {
  it("gives the chosen output the feed", async () => {
    model.routeTo({ me: "LED", feed: "clean" });
    expect([model.message, sent.length]).toEqual(["first tap an output (or its “route” button), then the feed", 0]);
    model.toggleSelected(CARD);
    expect(model.message).toBe("now tap the feed for DeckLink 1");
    model.routeTo(MULTIVIEW);
    expect([model.message.slice(0, 32), sent.length]).toEqual(["the multiview goes to a display ", 0]);
    model.routeTo({ me: "LED", feed: "clean" });
    await settled();
    expect([draftOf(CARD)!.me, model.selected, model.before(draftOf(CARD)!)?.me]).toEqual(["LED", null, "STAGE"]);
  });

  it("puts the multiview on a window in place of an ME", async () => {
    model.toggleSelected(STAGE);
    model.routeTo(MULTIVIEW);
    await settled();
    expect(sent[0].routes[0]).toMatchObject({ window: true, multiview: true, me: "" });
  });
});

it("a brightness drag is one step to undo, and not sent for every value", async () => {
  model.trim(CARD, 0.9);
  model.trim(CARD, 0.5);
  expect([model.undoSteps, sent.length]).toEqual([1, 1]);
  model.endTrim();
  await vi.waitFor(() => expect(sent).toHaveLength(2));
  expect(sent[1]).toMatchObject({ trim: true, routes: [{}, { trim: 0.5 }, {}] });
  model.undo();
  await settled();
  expect(draftOf(CARD)!.trim).toBeUndefined();
});

describe("looking again", () => {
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
