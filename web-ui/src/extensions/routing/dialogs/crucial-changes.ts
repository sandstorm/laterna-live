import type { Interruption } from "../../../core/interruption/interruption.ts";
import type { Show } from "../../../core/show/show.ts";
import type { Outputs, OutputWindow } from "../../../generated/index.ts";
import { getJson } from "../../../hosts/connection/connection.ts";
import { confirmInterruption } from "../../../hosts/dialog/dialog.ts";
import { applyInterruption, offAirInterruption, type Situation } from "../model/mes/interruption.ts";
import { onAirMes } from "../model/mes/on-air.ts";
import { changeOutput, removeOutput, type Plan } from "../model/plan/plan.ts";
import type { RoutingModel } from "../model/routing-model.ts";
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

  /** What waits is applied, and the show or an ME starts again for it. */
  async apply(): Promise<void> {
    const situation = this.#situation();
    const { draft } = this.#model;
    if (!situation) return;
    const checked = await this.#model.check(draft);
    if (checked.is === "refused") return this.#model.say(`not applied: ${checked.error}`);
    const restart = checked.is === "needsRestart" ? checked.restart : undefined;
    if (!(await this.#confirmed(applyInterruption(situation, draft, restart)))) return;
    const answer = await this.#model.apply();
    if (answer.is !== "restarting") return;
    await this.#waitForStart(situation.info.run);
    // (the page often loads anew first: the alarms say it on every screen)
    const { startNote } = this.#show.state.show;
    if (startNote) this.#model.say(startNote);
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

  /** The settings of the ME called `name`, or of a new one (null). They wait for Apply. */
  openMeSettings(name: string | null): void {
    new MeSettings(this.#model).open(this.#host, name);
  }

  /** Closes what is open; it counts as cancelled. */
  close(): void {
    for (const dialog of this.#host.querySelectorAll("dialog")) dialog.close();
  }

  /** Asks when that takes something off air at once; what waits for Apply is asked there. */
  async #mayBecome(next: Plan): Promise<boolean> {
    const situation = this.#situation();
    if (!situation) return false;
    const interruption = this.#model.waiting.length ? null : offAirInterruption(situation, next);
    if (!interruption) return true;
    const checked = await this.#model.check(next);
    if (checked.is === "refused") this.#model.say(`not changed: ${checked.error}`);
    return checked.is !== "refused" && (checked.is === "needsRestart" || this.#confirmed(interruption));
  }

  async #confirmed(interruption: Interruption | null): Promise<boolean> {
    return !interruption || confirmInterruption(this.#host, interruption);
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
