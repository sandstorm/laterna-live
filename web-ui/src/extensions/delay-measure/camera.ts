import { html } from "../../hosts/dom/dom.ts";
import type { CameraFrame } from "./model/video-events.ts";

/** The grid of cells a frame is measured in: a flash on a wall far away still fills a few. */
const GRID = { columns: 32, rows: 18 };

/**
 * A camera of this computer: its picture in `video`, and while it records, every frame's cells (`CameraFrame`).
 *
 * A frame's time is the best the browser says (requestVideoFrameCallback): `captureTime`, when the camera took it (Chrome, and
 * Safari for some cameras), else `expectedDisplayTime`, when it is shown. Both are on the page's clock (performance.now()). Which
 * one is `timing`: a camera's lateness is measured and kept for the one it was measured with, as they differ by a frame or more.
 */
export class Camera {
  readonly video = html<HTMLVideoElement>`<video class="delay-measure__video" autoplay muted playsinline></video>`;
  readonly #canvas = html<HTMLCanvasElement>`<canvas width=${GRID.columns} height=${GRID.rows}></canvas>`;
  readonly #context = this.#canvas.getContext("2d", { willReadFrequently: true })!;
  #stream: MediaStream | null = null;
  #recording: CameraFrame[] | null = null;
  #timing = "expectedDisplayTime";
  /** which opening the frames are of: those of a camera closed since are let go */
  #opened = 0;

  get timing(): string {
    return this.#timing;
  }

  /** The camera with `deviceId` ("": the first) shows its picture; as many frames a second as it has, up to 60. */
  async open(deviceId: string): Promise<void> {
    this.close();
    const video = { deviceId: deviceId ? { exact: deviceId } : undefined, frameRate: { ideal: 60 }, width: { ideal: 640 } };
    this.#stream = await navigator.mediaDevices.getUserMedia({ video });
    this.video.srcObject = this.#stream;
    this.#next(++this.#opened);
  }

  record(): void {
    this.#recording = [];
  }

  /** What it recorded since `record`. */
  stop(): CameraFrame[] {
    const frames = this.#recording ?? [];
    this.#recording = null;
    return frames;
  }

  close(): void {
    this.#stream?.getTracks().forEach((track) => track.stop());
    this.#stream = null;
    this.video.srcObject = null;
  }

  #next(opened: number): void {
    this.video.requestVideoFrameCallback((now, frame) => this.#frame(opened, now, frame));
  }

  #frame(opened: number, now: number, frame: VideoFrameCallbackMetadata): void {
    if (opened !== this.#opened || !this.#stream) return;
    this.#next(opened);
    this.#timing = frame.captureTime !== undefined ? "captureTime" : "expectedDisplayTime";
    if (!this.#recording) return;
    this.#recording.push({ time: frame.captureTime ?? frame.expectedDisplayTime ?? now, cells: this.#cells() });
  }

  /** The mean brightness of each cell (0..255). */
  #cells(): number[] {
    this.#context.drawImage(this.video, 0, 0, GRID.columns, GRID.rows);
    const { data } = this.#context.getImageData(0, 0, GRID.columns, GRID.rows);
    return Array.from({ length: GRID.columns * GRID.rows }, (_, i) => 0.299 * data[i * 4] + 0.587 * data[i * 4 + 1] + 0.114 * data[i * 4 + 2]);
  }
}

/** The cameras and microphones of this computer, by name (once one was allowed: before, browsers give no names). */
export async function devices(kind: MediaDeviceKind): Promise<{ id: string; label: string }[]> {
  const all = await navigator.mediaDevices.enumerateDevices();
  return all.filter((device) => device.kind === kind).map(({ deviceId, label }, i) => ({ id: deviceId, label: label || `${kind === "videoinput" ? "Camera" : "Microphone"} ${i + 1}` }));
}
