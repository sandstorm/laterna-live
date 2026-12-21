import { Disposable } from "../../core/disposable/disposable.ts";
import { html } from "../../hosts/dom/dom.ts";
import type { Extension } from "../../hosts/extension-host/extension-host.ts";
import { SILENT_VIDEO } from "./silent-video.ts";
import "./awake.css";

/**
 * The tablet's display stays on. The browser's wake lock needs https, which this page does not have in the LAN; there a
 * silent black video does it (one with sound: iPadOS ignores a muted one). It may only start with a touch.
 */
export const awake: Extension = {
  id: "awake",
  activate({ subscriptions }) {
    const keeper = new DisplayKeeper();
    const keep = () => void keeper.keepOn();
    document.addEventListener("pointerup", keep);
    document.addEventListener("visibilitychange", keep);
    subscriptions.push(
      keeper,
      new Disposable(() => {
        document.removeEventListener("pointerup", keep);
        document.removeEventListener("visibilitychange", keep);
      }),
    );
  },
};

/** Keeps the display on: with the wake lock where there is one, else (on a touch screen) with the video. */
class DisplayKeeper {
  #lock: WakeLockSentinel | null = null;
  #video: HTMLVideoElement | null = null;

  async keepOn(): Promise<void> {
    if (document.visibilityState === "hidden") return;
    if (await this.#locked()) return;
    if (matchMedia("(pointer: coarse)").matches) this.#play();
  }

  dispose(): void {
    void this.#lock?.release();
    this.#video?.remove();
  }

  /** Whether the wake lock holds the display on; asks for it. (Left out where the page is not served over https.) */
  async #locked(): Promise<boolean> {
    const wakeLock = navigator.wakeLock as WakeLock | undefined;
    if (!wakeLock) return false;
    if (this.#lock && !this.#lock.released) return true;
    try {
      this.#lock = await wakeLock.request("screen");
      return true;
    } catch {
      return false;
    }
  }

  #play(): void {
    this.#video ??= silentVideo();
    if (this.#video.paused) this.#video.play().catch(() => {});
  }
}

/** Out of sight in a corner of the page. */
function silentVideo(): HTMLVideoElement {
  const video = html<HTMLVideoElement>`<video class="awake-video" playsinline loop disableremoteplayback src=${SILENT_VIDEO}></video>`;
  document.body.append(video);
  return video;
}
