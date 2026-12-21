import { showBank } from "../../core/banks/banks.ts";
import { sortedJson } from "../../core/json/json.ts";
import type { Show } from "../../core/show/show.ts";
import type { Extension, ExtensionContext } from "../../hosts/extension-host/extension-host.ts";
import { LIVE } from "../../hosts/window/window.ts";
import { GridView } from "./grid-view.ts";
import { showTally } from "./tally.ts";

/**
 * The grid of the live screen: a column per scene of the bank with the rows of the APC (the banks, SEL, DSK 1..n, PGM,
 * PVW). What is on air and next colours it.
 */
export const grid: Extension = {
  id: "grid",
  activate({ show, window, actions, subscriptions }) {
    const view = new GridView(show);
    let builtFrom = "";
    const draw = () => {
      const from = whatItIsBuiltFrom(show);
      if (from !== builtFrom) {
        builtFrom = from;
        view.build();
        window.fitRows();
      }
      showTally(view.element, show);
      view.showBankTally();
      // (last: it measures the page)
      view.banks.follow();
    };
    subscriptions.push(
      window.addTo("grid", view.element, 0),
      show.onDidChange(["show", "live"], draw),
      window.onDidChangeScreen(draw),
      actions.register("grid.nextBank", (by: number) => showBank(show, show.activeMe.bank + by)),
      ...keys({ window, actions }),
    );
    draw();
  },
};

/** PageDown and PageUp: the banks. */
function keys({ window, actions }: Pick<ExtensionContext, "window" | "actions">) {
  const when = () => window.screen === LIVE || window.screen === "scenes";
  return [
    actions.registerKey({ key: "pagedown", action: "grid.nextBank", args: [1], when }),
    actions.registerKey({ key: "pageup", action: "grid.nextBank", args: [-1], when }),
  ];
}

/** What is on air only colours the buttons: a take never builds the grid again. (It has every bank: another one only
 *  scrolls it.) */
function whatItIsBuiltFrom({ state, activeMe }: Show): string {
  const scenes = state.show.scenes.map((scene) => [scene.id, scene.name, scene.thumbnail, scene.note, scene.look, scene.group]);
  return sortedJson([state.show.activeMe, activeMe.dsks.length, state.show.arrangement, state.show.groups, scenes]);
}
