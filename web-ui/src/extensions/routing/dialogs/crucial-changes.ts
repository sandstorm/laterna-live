import type { Show } from "../../../core/show/show.ts";
import type { MeEdit, Outputs, OutputWindow, Reply, SetupMe } from "../../../generated/index.ts";
import { getJson, postJson } from "../../../hosts/connection/connection.ts";
import { confirmInterruption } from "../../../hosts/dialog/dialog.ts";
import { applyInterruption, mesInterruption, offAirInterruption, type Situation } from "../model/mes/interruption.ts";
import { onAirMes } from "../model/mes/on-air.ts";
import { currentMes } from "../model/mes/me-edits.ts";
import { sameJson } from "../../../core/json/json.ts";
import { appliedPlan } from "../model/plan/applied.ts";
import { changeOutput, removeOutput, type Plan } from "../model/plan/plan.ts";
import { NOT_REACHABLE, type RoutingModel } from "../model/routing-model.ts";
import type { Arrangement } from "../surfaces-screen/geometry/arrange.ts";
import { MeSettings } from "./me-settings.ts";

/** How often a show that starts again is looked for, and how long that may take (ms). */
const LOOK_MS = 700;
const LONGEST_START_MS = 60_000;

/** The changes that interrupt the show: each asks first, and nothing is sent before the answer. */
export class CrucialChanges {
  readonly #model: RoutingModel;
  readonly #show: Show;
  readonly #host: HTMLElement;
  readonly #screen: () => string;

  /** `host`: where the dialogs are put; `screen`: the one shown now; the page opens on it again when a restart loads it anew. */
  constructor(model: RoutingModel, show: Show, { host, screen }: { host: HTMLElement; screen: () => string }) {
    this.#model = model;
    this.#show = show;
    this.#host = host;
    this.#screen = screen;
  }

  /** What waits is applied, and the show starts again for it. */
  async apply(): Promise<void> {
    const situation = this.#situation();
    const { draft } = this.#model;
    if (!situation || !(await confirmInterruption(this.#host, applyInterruption(situation, draft)))) return;
    const { restarts } = await this.#model.apply();
    if (!restarts) return;
    await this.#waitForStart(situation.info.run);
    const { info } = this.#model;
    if (info && sameJson(appliedPlan(info), situation.applied)) this.#model.say("the show did not start with this change: it is as before again");
  }

  async remove(key: string): Promise<void> {
    if (await this.#mayBecome(removeOutput(this.#model.draft, key))) this.#model.remove(key);
  }

  async switch(key: string, open: boolean): Promise<void> {
    if (await this.#mayBecome(changeOutput(this.#model.draft, key, { open }))) this.#model.switch(key, open);
  }

  /** The window with `key` is like this from now on. */
  async changeWindow(key: string, window: OutputWindow): Promise<void> {
    if (await this.#mayBecome(changeOutput(this.#model.draft, key, { window }))) this.#model.change(key, { window });
    // (cancelled: its menus say again what it is)
    else this.#model.redraw();
  }

  /** Back to before the last change. */
  async undo(): Promise<void> {
    const { undoPlan } = this.#model;
    if (undoPlan && (await this.#mayBecome(undoPlan))) this.#model.undo();
  }

  /** The surface of `me` and the sections on it from now on. */
  async arrange(me: string, { size, sections }: Arrangement): Promise<void> {
    const { info } = this.#model;
    if (!info) return;
    const mes = currentMes(info).map((edit) => (edit.name === me ? { ...edit, ...size } : edit));
    const place = async () => {
      this.#model.setSections(sections);
      await this.#model.whenSent();
    };
    // (the same size: nothing starts again)
    if (sameJson(mes, currentMes(info))) return place();
    const saved = await this.#saveMes(mes, place);
    if (typeof saved === "string") this.#model.say(`the surface stays as large as it was: ${saved}`);
  }

  /** The settings of `me`, or of a new one (null). */
  openMeSettings(me: SetupMe | null): void {
    const { info, applied, isSending } = this.#model;
    if (!info || isSending) return;
    const settings = new MeSettings({ mes: currentMes(info), showRate: applied.frameRate, save: (mes) => this.#saveMes(mes) });
    settings.open(this.#host, me?.name ?? null);
  }

  /** Closes what is open; it counts as cancelled. */
  close(): void {
    for (const dialog of this.#host.querySelectorAll("dialog")) dialog.close();
  }

  /** Asks when that takes something off air. */
  async #mayBecome(next: Plan): Promise<boolean> {
    const situation = this.#situation();
    if (!situation) return false;
    const interruption = offAirInterruption(situation, next);
    return !interruption || confirmInterruption(this.#host, interruption);
  }

  /** These MEs from now on, after `first`. The answer: done (true), cancelled (false), or why not. */
  async #saveMes(mes: MeEdit[], first?: () => Promise<void>): Promise<boolean | string> {
    const situation = this.#situation();
    if (!situation) return NOT_REACHABLE;
    const interruption = mesInterruption(situation, currentMes(situation.info), mes);
    // (nothing to change)
    if (!interruption) return true;
    if (!(await confirmInterruption(this.#host, interruption))) return false;
    await first?.();
    const reply = await postJson<Reply>("/api/mes", mes).catch(() => ({ ok: false, error: NOT_REACHABLE }));
    if (!reply.ok) return reply.error ?? "not saved";
    void this.#waitForStart(situation.info.run);
    return true;
  }

  #situation(): Situation | null {
    const { info, applied } = this.#model;
    return info && { info, applied, onAir: onAirMes(this.#show.state.live.mes, applied) };
  }

  /** Until the show is there with another run than `run`; then the page goes on with that one. */
  async #waitForStart(run: number): Promise<void> {
    const address = location.pathname + location.search;
    history.replaceState(null, "", `${address}#${this.#screen()}`);
    const since = Date.now();
    const isAnother = async () => {
      const now = await getJson<Outputs>("/api/outputs").catch(() => null);
      return now !== null && now.run !== run;
    };
    while (!(await isAnother())) {
      this.#model.say(Date.now() - since < LONGEST_START_MS ? "the switcher starts again…" : "the switcher does not come back: look at the computer");
      await new Promise((done) => setTimeout(done, LOOK_MS));
    }
    history.replaceState(null, "", address);
    await this.#model.load();
    this.#model.say("started again");
  }
}
