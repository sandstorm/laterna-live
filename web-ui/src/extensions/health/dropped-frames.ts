import type { Me } from "../../generated/index.ts";
import { svg } from "../../hosts/dom/dom.ts";
import { secondsAgo, sparkline, withTip } from "./sparkline.ts";

const FEW = "#e8c547";
const MANY = "#ff6a60";
const HINT = "a dropped frame: the display had no new picture, the one before it stayed for one more. Smooth: none in the last 10 seconds";

/** A bar per second with drops; a fifth of the second's frames fills the height. */
export function droppedFrames(me: Me): HTMLElement {
  const { recent, dropped, paceMs } = me.health;
  const full = Math.max(1, 200 / (paceMs || 20));
  const bars = recent.flatMap((drops, i) => {
    if (!drops) return [];
    const height = Math.max(6, Math.min(1, drops / full) * 28);
    const bar = svg`<rect x=${i * 4} width="3" y=${30 - height} height=${height} rx="1" fill=${drops < full / 2 ? FEW : MANY} />`;
    return [withTip(bar, `${secondsAgo(59 - i)}: ${drops} dropped`)];
  });
  return sparkline({
    title: "Dropped frames · last minute",
    hint: HINT,
    marks: [svg`<line x1="0" x2="240" y1="29" y2="29" stroke="#3a3a3a" />`, ...bars],
    value: verdict(me),
    note: dropped ? `${dropped} dropped` : "none dropped",
  });
}

function verdict({ error, health, displayFit }: Me): string {
  if (error) return "✕ stopped";
  if (health.smooth) return "✓ smooth";
  const droppedLately = health.recent.slice(-10).some((drops) => drops > 0);
  return displayFit?.fit === "uneven" && !droppedLately ? "✕ uneven" : "✕ stutters";
}
