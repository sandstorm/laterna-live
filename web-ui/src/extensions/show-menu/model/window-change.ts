import type { Interruption } from "../../../core/interruption/interruption.ts";
import type { Command, Me, UiState } from "../../../generated/index.ts";

/** The output window or full screen key of the menu: what it sends, and what it interrupts. */
export interface WindowChange {
  readonly command: Command;
  /** null: nothing on air goes away */
  readonly interruption: Interruption | null;
}

/** The active ME's first window opened or closed. */
export function toggleWindow(state: UiState): WindowChange {
  const me = state.live.mes[state.show.activeMe];
  const command: Command = { do: "showWindow", me: state.show.activeMe, open: !me.windowOpen };
  const interruption = me.windowOpen ? asked(me, `Close the output window of ${me.name}?`, "Its picture is gone from that display.", "close") : null;
  return { command, interruption };
}

/** The active ME's first window full screen on its display (opened if needed), or windowed again. */
export function toggleFullScreen(state: UiState): WindowChange {
  const me = state.live.mes[state.show.activeMe];
  const on = !(me.windowOpen && me.windowFullScreen);
  const command: Command = { do: "fullscreen", me: state.show.activeMe, on };
  const what = on ? "full screen" : "a window";
  const interruption = me.windowOpen ? asked(me, `Output window of ${me.name} as ${what}?`, "Its picture moves on that display; it is black there for a moment.", on ? "full screen" : "window") : null;
  return { command, interruption };
}

/** Asked only when the ME is seen now: a window of a black ME goes without a question. */
function asked(me: Me, question: string, effect: string, confirm: string): Interruption | null {
  if (!isSeen(me)) return null;
  return { question, effects: [effect], onAir: [me.name], confirm };
}

function isSeen(me: Me): boolean {
  return (me.program !== null || me.dsks.some(({ onAir }) => onAir)) && !me.fadeToBlack?.on;
}
