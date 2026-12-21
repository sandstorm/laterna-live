import type { UiState } from "../../../generated/index.ts";

/** What is wrong now, in lines; a fade to black and the DeckLink wizard first, the songs' outputs and the sound input last, and
 *  what the start before said (an Apply that did not start), until this device has seen it (`noteSeen`). */
export function alarmLines(state: UiState, noteSeen = false): string[] {
  const { mes, beat } = state.live;
  const black = mes[fadedToBlack(state) ?? -1];
  const problems = mes.flatMap((me) => [...(me.error ? [`stopped: ${me.error}`] : []), ...me.warnings].map((problem) => `${me.name}: ${problem}`));
  const deaf = beat.input && (beat.error || beat.silent);
  return [
    ...(black ? [`${black.name} is faded to black (FTB)`] : []),
    ...(state.show.setupOffAir ? ["the DeckLink wizard is running (Routing): the DeckLink outputs are off air until it ends"] : []),
    ...problems,
    ...state.sound.now.warnings,
    ...(deaf ? [`no sound from “${beat.input}”`] : []),
    ...(state.show.startNote && !noteSeen ? [state.show.startNote] : []),
  ];
}

/** What tells the start note of this run apart from that of another, for "seen". */
export function startNoteKey({ show }: UiState): string | null {
  return show.startNote ? `${show.build}\n${show.startNote}` : null;
}

/** The ME that is black, or on its way there or back (null: none). */
export function fadedToBlack(state: UiState): number | null {
  return indexOrNull(state.live.mes.findIndex((me) => me.fadeToBlack.on || me.fadeToBlack.level > 0));
}

/** An ME whose display does not fit its frame rate: `fps` the ME's, `hz` the display's (null: none). */
export function wrongRate(state: UiState): { me: number; fps: number; hz: number } | null {
  const index = state.live.mes.findIndex((me) => me.displayFit);
  const me = state.live.mes[index];
  return me?.displayFit ? { me: index, fps: Number(me.frameRate.toFixed(2)), hz: Math.round(me.displayFit.hz) } : null;
}

/** In how many seconds failed outputs are tried again, the soonest (0: now; null: none failed). */
export function secondsToRetry(state: UiState): number | null {
  const waits = state.live.mes.filter((me) => me.down.length).map((me) => (me.retryIn === "now" ? 0 : me.retryIn.after));
  return waits.length ? Math.min(...waits) : null;
}

function indexOrNull(index: number): number | null {
  return index < 0 ? null : index;
}
