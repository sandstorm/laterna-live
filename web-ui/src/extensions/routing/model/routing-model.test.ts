import { beforeEach, describe, expect, it, vi } from "vitest";
import type { NewRouting, Outputs, Restart, RouteAnswer, RouteRequest } from "../../../generated/index.ts";
import { MULTIVIEW, outputKey } from "./outputs/output.ts";
import { newMe } from "./mes/me-edits.ts";
import { findMe } from "./plan/mes.ts";
import { findOutput } from "./plan/plan.ts";
import { surfaceKey } from "./plan/surfaces.ts";
import { LOADED_AGAIN, RoutingModel } from "./routing-model.ts";
import { testOutputs } from "./test-outputs.ts";

const WINDOW = "window:1";
const CARD = "decklink:1";

const DONE: RouteAnswer = { is: "applied", saved: true, revision: 4 };

let info: Outputs;
let sent: RouteRequest[];
let reply: () => Promise<RouteAnswer>;
/** what the show says it has to start again for a request */
let restartFor: (routing: NewRouting) => Restart | undefined;
let model: RoutingModel;

beforeEach(async () => {
  info = testOutputs();
  sent = [];
  reply = async () => DONE;
  restartFor = () => undefined;
  model = new RoutingModel({
    load: async () => info,
    send: (request) => {
      sent.push(request);
      const restart = request.do === "apply" || request.do === "check" ? restartFor(request) : undefined;
      return restart ? Promise.resolve({ is: "needsRestart", restart }) : reply();
    },
    retry: async () => ({ ok: true }),
  });
  await model.load();
});

const otherRate = ({ frameRate }: NewRouting) => (frameRate === undefined ? undefined : "show");
const otherMes = ({ mes }: NewRouting) => (mes ? { me: 1 } : undefined);
const revisionOf = (request: RouteRequest) => (request.do === "adjust" ? undefined : request.revision);
const settled = () => vi.waitFor(() => expect(model.isSending).toBe(false));
const draftOf = (key: string) => findOutput(model.draft, key);

/** A new surface on `input` with the output `key` on it, at the show: its number. */
async function onSurface(key: string, input = { me: "LED", feed: "clean" }): Promise<number> {
  model.addSurface(input);
  const id = model.draft.surfaces.at(-1)!.id;
  model.toggleSelected(key);
  model.routeToSurface(id);
  await settled();
  return id;
}

describe("an ME's settings", () => {
  it("are asked of the show, and nothing changes", async () => {
    reply = async () => ({ is: "refused", error: "two MEs are called LED" });
    const stage = findMe(model.draft, "STAGE")!;
    expect(await model.meError("STAGE", { ...stage, name: "LED" })).toBe("two MEs are called LED");
    expect(sent.at(-1)).toMatchObject({ do: "check", mes: [{ was: "STAGE", name: "LED" }, { name: "LED" }] });
    reply = async () => ({ is: "live" });
    expect(await model.meError(null, newMe(model.draft.mes))).toBeNull();
    expect(sent.at(-1)).toMatchObject({ mes: [{}, {}, { was: null, name: "ME 3" }] });
    expect([model.waiting, model.undoSteps]).toEqual([[], 0]);
  });
});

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
    reply = async () => ({ is: "refused", error: "no such display" });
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
    reply = async () => ({ ...DONE, revision: 5 });
    model.change(WINDOW, { name: "Beamer" });
    await settled();
    model.change(WINDOW, { name: "Wall" });
    await settled();
    expect(sent.map(revisionOf)).toEqual([4, 5]);
  });

  it("take the show's routing again when another device changed it", async () => {
    info = testOutputs({ revision: 9, routes: testOutputs().routes.map((route) => ({ ...route, name: "Other" })) });
    reply = async () => ({ is: "stale" });
    model.change(WINDOW, { name: "Beamer" });
    await settled();
    await vi.waitFor(() => expect(model.message).toBe(LOADED_AGAIN));
    expect([draftOf(WINDOW)!.name, model.undoSteps]).toEqual(["Other", 0]);
    reply = async () => ({ ...DONE, revision: 10 });
    model.change(WINDOW, { name: "Beamer" });
    await settled();
    expect(revisionOf(sent.at(-1)!)).toBe(9);
  });

  it("do not check a drag", async () => {
    model.adjust(WINDOW, { trim: 0.5 });
    model.endAdjust();
    await vi.waitFor(() => expect(sent.length).toBeGreaterThan(0));
    expect(sent.every((request) => request.do === "adjust")).toBe(true);
  });
});

describe("what the show starts again for", () => {
  beforeEach(() => {
    restartFor = otherRate;
  });

  it("waits, and all that is edited after it", async () => {
    model.setFrameRate(25);
    await settled();
    model.change(WINDOW, { name: "Beamer" });
    expect([sent.length, model.isSending]).toEqual([1, false]);
    expect(model.waiting).toEqual(["show: 50 → 25 fps", "Window 1: called “Beamer”", "DeckLink 1: 1080p50 fillkey → 1080p25 fillkey"]);
    model.setFrameRate(50);
    expect([sent.length, model.waiting], "the rest is not sent unasked").toEqual([1, ["Window 1: called “Beamer”"]]);
  });

  it("is asked again when it was edited meanwhile", async () => {
    model.setFrameRate(25);
    model.setFrameRate(50);
    model.change(WINDOW, { name: "Beamer" });
    await settled();
    expect([sent.length, model.waiting, findOutput(model.applied, WINDOW)!.name]).toEqual([2, [], "Beamer"]);
  });

  it("is said without a change", async () => {
    expect(await model.check({ ...model.draft, frameRate: 25 })).toEqual({ is: "needsRestart", restart: "show" });
    expect(sent).toMatchObject([{ do: "check", frameRate: 25 }]);
    expect([model.waiting, model.draft.frameRate]).toEqual([[], 50]);
  });

  it("a brightness is live beside it", async () => {
    model.setFrameRate(25);
    await settled();
    model.adjust(WINDOW, { trim: 0.5 });
    model.endAdjust();
    expect(sent.at(-1)).toMatchObject({ do: "adjust", routes: [{ trim: 0.5 }, { decklink: "1:1080p50:fillkey" }, {}] });
    expect(model.waiting).toHaveLength(2);
  });

  it("goes with Apply, as one", async () => {
    reply = async () => ({ is: "restarting" });
    model.setFrameRate(25);
    expect((await model.apply()).is).toBe("restarting");
    expect(sent.slice(1)).toMatchObject([{ do: "applyWithRestart", frameRate: 25, routes: [{}, { decklink: "1:1080p25:fillkey" }, {}] }]);
    expect(model.waiting).toEqual([]);
  });

  it("waits for every change on its way, also one that starts as the one before ends", async () => {
    restartFor = () => undefined;
    const answers: ((answer: RouteAnswer) => void)[] = [];
    reply = () => new Promise((answer) => answers.push(answer));
    model.change(WINDOW, { name: "A" });
    model.change(WINDOW, { name: "B" });
    model.setFrameRate(25);
    const applied = model.apply();
    answers[0](DONE);
    await vi.waitFor(() => expect(sent).toHaveLength(2));
    await new Promise((done) => setTimeout(done, 10));
    expect(sent).toHaveLength(2);
    answers[1](DONE);
    await vi.waitFor(() => expect(sent).toHaveLength(3));
    answers[2]({ is: "restarting" });
    expect((await applied).is).toBe("restarting");
    expect(sent.map((request) => request.do)).toEqual(["apply", "apply", "applyWithRestart"]);
  });

  it("still waits when it is refused", async () => {
    reply = async () => ({ is: "refused", error: "no" });
    restartFor = ({ routes }) => (routes[1].open === false ? "show" : undefined);
    model.switch(CARD, false);
    await model.apply();
    expect([model.message, model.waiting]).toEqual(["not applied: no", ["DeckLink 1: off"]]);
  });

  it("is discarded, or undone, without a word to the show", async () => {
    model.setFrameRate(25);
    await settled();
    model.discard();
    expect([model.draft.frameRate, model.waiting, sent.length]).toEqual([50, [], 1]);
    model.setFrameRate(25);
    await settled();
    model.undo();
    expect([model.draft.frameRate, model.waiting, sent.length]).toEqual([50, [], 2]);
  });
});

describe("the MEs", () => {
  const LED = "syphon:Laterna";
  const section = { x: 512, y: 128, width: 1024, height: 256, angle: 0 };
  const led = () => findMe(model.draft, "LED")!;

  beforeEach(() => {
    restartFor = otherMes;
  });

  it("wait, with the sections made for another size, and go as one, their surfaces along", async () => {
    await onSurface(LED);
    const before = sent.length + 1;
    model.changeMe("LED", { ...led(), width: 1024 });
    await settled();
    model.setSections(new Map([[LED, section]]));
    expect([draftOf(LED)!.section, model.waiting, sent.length]).toEqual([section, ["LED: 768×256 → 1024×256", "Syphon “Laterna”: the whole picture → 1024×256 at 512, 128"], before]);
    model.changeMe("LED", { ...led(), name: "WALL" });
    model.addMe(newMe(model.draft.mes));
    expect(sent).toHaveLength(before);
    reply = async () => ({ is: "restarting" });
    await model.apply();
    const mes = [{ was: "STAGE" }, { was: "LED", name: "WALL", width: 1024 }, { was: null, name: "ME 3" }];
    expect(sent.at(-1)).toMatchObject({ do: "applyWithRestart", mes, surfaces: [{ id: 1, me: "WALL" }], routes: [{ me: "STAGE" }, {}, { me: "WALL", section, surface: 1 }] });
    expect(model.waiting).toEqual([]);
  });

  it("are undone and discarded without a word to the show", async () => {
    model.removeMe("LED");
    await settled();
    expect([draftOf(LED), model.waiting.length]).toEqual([undefined, 2]);
    model.undo();
    expect([draftOf(LED)!.me, model.waiting]).toEqual(["LED", []]);
    await onSurface(LED);
    const before = sent.length + 1;
    model.changeMe("LED", { ...led(), width: 1024 });
    await settled();
    model.setSections(new Map([[LED, section]]));
    model.discard();
    expect([led().width, draftOf(LED)!.section, model.waiting, sent.length]).toEqual([768, undefined, [], before]);
  });

  it("a section dragged on a size that waits, waits too; it is one step to undo", async () => {
    await onSurface(LED);
    const [before, steps] = [sent.length + 1, model.undoSteps];
    model.changeMe("LED", { ...led(), width: 1024 });
    await settled();
    model.adjust(LED, { section });
    model.adjust(LED, { section: { ...section, x: 600 } });
    model.endAdjust();
    expect([sent.length, draftOf(LED)!.section!.x, findOutput(model.applied, LED)!.section, model.undoSteps - steps]).toEqual([before, 600, undefined, 2]);
    model.adjust(LED, { trim: 0.5 });
    model.endAdjust();
    expect(sent.at(-1), "its brightness does not").toMatchObject({ do: "adjust", routes: [{}, {}, { trim: 0.5 }] });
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
    reply = async () => ({ is: "refused", error: "ME LED: no" });
    model.changeMe("LED", { ...led(), dsks: 4 });
    await model.apply();
    expect([model.message, model.waiting]).toEqual(["not applied: ME LED: no", ["LED: 0 DSKs → 4 DSKs"]]);
  });
});

describe("routing by two taps", () => {
  it("gives the chosen output the feed", async () => {
    model.routeTo({ me: "LED", feed: "clean" });
    expect([model.message, sent.length]).toEqual(["first tap “route” at an output or a surface, then the feed", 0]);
    model.toggleSelected(CARD);
    expect(model.message).toBe("now tap a feed or a surface for DeckLink 1");
    model.routeTo({ me: "LED", feed: "clean" });
    await settled();
    expect([draftOf(CARD)!.me, model.selected, model.before(draftOf(CARD)!)?.me]).toEqual(["LED", null, "STAGE"]);
  });

  it("puts the multiview on several outputs; a card waits for Apply", async () => {
    restartFor = ({ routes }) => (routes[1].multiview ? "show" : undefined);
    for (const key of [WINDOW, CARD]) {
      model.toggleSelected(key);
      model.routeTo(MULTIVIEW);
      await settled();
    }
    expect(model.applied.routes).toMatchObject([{ window: { id: 1 }, multiview: true, me: "" }, { decklink: "1:1080p50:fillkey", me: "STAGE" }, {}]);
    expect(draftOf(CARD)).toMatchObject({ multiview: true });
    expect(model.waiting).toHaveLength(1);
  });
});

it("a brightness drag is one step to undo, and not sent for every value", async () => {
  model.adjust(CARD, { trim: 0.9 });
  model.adjust(CARD, { trim: 0.5 });
  expect([model.undoSteps, sent.length]).toEqual([1, 1]);
  model.endAdjust();
  await vi.waitFor(() => expect(sent).toHaveLength(2));
  expect(sent[1]).toMatchObject({ do: "adjust", routes: [{}, { trim: 0.5 }, {}] });
  model.undo();
  await settled();
  expect(draftOf(CARD)!.trim).toBeUndefined();
});

it("sections go to the show, one step to undo", async () => {
  const section = { x: 960, y: 540, width: 1920, height: 1080, angle: 12.5 };
  await onSurface(CARD, { me: "STAGE", feed: "dsks" });
  model.adjust(CARD, { section });
  model.endAdjust();
  expect(sent.at(-1)).toMatchObject({ do: "adjust", routes: [{}, { section }, {}] });
  model.setSections(new Map([[CARD, null]]));
  await settled();
  expect([model.message, draftOf(CARD)!.section]).toEqual(["DeckLink 1: 1920×1080 at 960, 540, 12.5° → the whole picture", undefined]);
  model.undo();
  await settled();
  expect(draftOf(CARD)!.section).toEqual(section);
});

describe("looking again", () => {
  it("follows a window closed at the computer, also where undo goes back to", async () => {
    restartFor = otherRate;
    model.change(CARD, { name: "Keyer" });
    await settled();
    model.setFrameRate(25);
    await settled();
    info = testOutputs({ routes: model.applied.routes.map((route) => (route.window ? { ...route, open: false } : route)) });
    await model.refresh();
    expect([draftOf(WINDOW)!.open, model.waiting.length]).toEqual([false, 2]);
    model.undo();
    expect(model.waiting).toEqual([]);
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

describe("surfaces", () => {
  const LED = "syphon:Laterna";
  const section = { x: 384, y: 128, width: 768, height: 256, angle: 0 };

  it("a new one has the feed it is given, an output tapped onto it that feed", async () => {
    const id = await onSurface(CARD, { me: "STAGE", feed: "program" });
    expect(model.draft.surfaces).toEqual([{ id, name: "Surface 1", me: "STAGE", feed: "program" }]);
    expect(draftOf(CARD)).toMatchObject({ me: "STAGE", feed: "program", surface: id });
    expect(sent.at(-1)).toMatchObject({ surfaces: model.draft.surfaces });
    expect([model.message, model.waiting]).toEqual(["DeckLink 1: STAGE DSKS → surface “Surface 1”", []]);
  });

  it("another feed for it moves all its outputs, while the show runs", async () => {
    const id = await onSurface(LED);
    model.toggleSelected(WINDOW);
    model.routeToSurface(id);
    await settled();
    model.toggleSelected(surfaceKey(id));
    expect(model.message).toBe("now tap the feed for “Surface 1”");
    model.routeTo({ me: "STAGE", feed: "clean" });
    await settled();
    expect([draftOf(LED)!.me, draftOf(WINDOW)!.me, draftOf(WINDOW)!.feed, model.waiting]).toEqual(["STAGE", "STAGE", "clean", []]);
    expect(model.message).toBe("Surface “Surface 1”: LED CLEAN → STAGE CLEAN");
    expect(sent.at(-1)).toMatchObject({ surfaces: [{ id, me: "STAGE", feed: "clean" }], routes: [{ me: "STAGE", feed: "clean" }, { me: "STAGE", feed: "dsks" }, { me: "STAGE", feed: "clean" }] });
  });

  it("removed, its outputs stay on its feed and show all of the picture", async () => {
    const id = await onSurface(LED);
    model.setSections(new Map([[LED, section]]));
    model.removeSurface(id);
    await settled();
    expect([model.draft.surfaces, draftOf(LED)!.surface, draftOf(LED)!.section, draftOf(LED)!.feed]).toEqual([[], undefined, undefined, "clean"]);
    expect(model.message.split(" · ")).toEqual(["Surface “Surface 1”: removed", "Syphon “Laterna”: surface “Surface 1” (no FTB) → LED CLEAN (no FTB), 768×256 at 384, 128 → the whole picture"]);
  });

  it("an output tapped onto a feed leaves its surface, and its section", async () => {
    await onSurface(LED);
    model.setSections(new Map([[LED, section]]));
    model.toggleSelected(LED);
    model.routeTo({ me: "STAGE", feed: "program" });
    await settled();
    expect(draftOf(LED)).toMatchObject({ me: "STAGE", feed: "program", surface: undefined, section: undefined });
  });

  it("go with their ME, and follow its name", async () => {
    await onSurface(LED);
    restartFor = otherMes;
    model.changeMe("LED", { ...findMe(model.draft, "LED")!, name: "WALL" });
    await settled();
    expect([model.draft.surfaces[0].me, model.waiting]).toEqual(["WALL", ["LED: LED → WALL"]]);
    model.removeMe("WALL");
    expect(model.draft.surfaces).toEqual([]);
  });

  it("another device's new surface is taken in, what is edited here stays", async () => {
    const id = await onSurface(LED);
    model.renameSurface(id, "Wall");
    await settled();
    restartFor = otherRate;
    model.setFrameRate(25);
    await settled();
    const floor = { id: 2, name: "Floor", me: "STAGE", feed: "program" };
    info = testOutputs({ surfaces: [...model.applied.surfaces, floor], routes: model.applied.routes.map((route) => (outputKey(route) === WINDOW ? { ...route, surface: 2 } : route)) });
    await model.refresh();
    expect(model.draft.surfaces.map(({ name }) => name)).toEqual(["Wall", "Floor"]);
    expect([draftOf(WINDOW)!.surface, model.draft.frameRate]).toEqual([2, 25]);
  });
});
