import type { SpeedEditorInput } from "../../../generated/index.ts";

/** Below this it says so in red (it lasts a while, but a show is long). */
const LOW_BATTERY = 15;

/** Over Bluetooth: its battery ("80 %", "80 % ⚡" while charging); over a cable nothing. */
export function batteryText({ link, battery }: SpeedEditorInput): string {
  if (link !== "bluetooth" || !battery) return "";
  return `${battery.level} %${battery.charging ? " ⚡" : ""}`;
}

export function isLow({ link, battery }: SpeedEditorInput): boolean {
  return link === "bluetooth" && !!battery && !battery.charging && battery.level < LOW_BATTERY;
}
