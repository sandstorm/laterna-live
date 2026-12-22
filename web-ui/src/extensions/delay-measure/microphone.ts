import { audioOnsets, joined, type SoundChunk } from "./model/audio-onsets.ts";
import { clockOffset, onPageClock, type ClockPair } from "./model/clock.ts";

/**
 * Passes the microphone's samples on in pieces of about 85 ms, each with the sound clock's frame it begins at: an AudioWorklet
 * hears every sample, and knows when (an AnalyserNode is only looked at now and then).
 */
const TAP = `registerProcessor("delay-measure-tap", class extends AudioWorkletProcessor {
  constructor() { super(); this.piece = new Float32Array(4096); this.filled = 0; this.frame = 0; }
  process(inputs) {
    const input = inputs[0] && inputs[0][0];
    if (!input) return true;
    if (!this.filled) this.frame = currentFrame;
    this.piece.set(input, this.filled);
    this.filled += input.length;
    if (this.filled > this.piece.length - 128) {
      this.port.postMessage({ frame: this.frame, samples: this.piece.slice(0, this.filled) });
      this.filled = 0;
    }
    return true;
  }
});`;

/** How often the sound's clock is read beside the page's (ms). */
const CLOCK_EVERY = 50;

/**
 * A microphone of this computer, as it is: without echo cancelling, noise suppression and gain control (they hide a click and
 * add their own lag). While it records, its pieces and the sound clock beside the page's; `stop` gives the onsets heard, on the
 * page's clock (ms).
 */
export class Microphone {
  #context: AudioContext | null = null;
  #stream: MediaStream | null = null;
  #chunks: SoundChunk[] | null = null;
  #pairs: ClockPair[] = [];
  #clock: ReturnType<typeof setInterval> | undefined;

  async open(deviceId: string): Promise<void> {
    this.close();
    const audio = { deviceId: deviceId ? { exact: deviceId } : undefined, echoCancellation: false, noiseSuppression: false, autoGainControl: false, channelCount: 1 };
    this.#stream = await navigator.mediaDevices.getUserMedia({ audio });
    const context = (this.#context = new AudioContext({ latencyHint: "interactive" }));
    const module = URL.createObjectURL(new Blob([TAP], { type: "text/javascript" }));
    await context.audioWorklet.addModule(module);
    URL.revokeObjectURL(module);
    const tap = new AudioWorkletNode(context, "delay-measure-tap");
    tap.port.onmessage = ({ data }: MessageEvent<SoundChunk>) => this.#chunks?.push(data);
    // (silent, but connected: a node that leads nowhere may not be run)
    const silent = new GainNode(context, { gain: 0 });
    context.createMediaStreamSource(this.#stream).connect(tap).connect(silent).connect(context.destination);
    await context.resume();
  }

  record(): void {
    this.#chunks = [];
    this.#pairs = [];
    this.#readClock();
    this.#clock = setInterval(() => this.#readClock(), CLOCK_EVERY);
  }

  /** When sharp sounds began since `record`, on the page's clock (ms). */
  stop(): number[] {
    clearInterval(this.#clock);
    const chunks = this.#chunks ?? [];
    this.#chunks = null;
    if (!this.#context || !chunks.length || !this.#pairs.length) return [];
    const offset = clockOffset(this.#pairs);
    return audioOnsets(joined(chunks, this.#context.sampleRate)).map((context) => onPageClock(context, offset));
  }

  close(): void {
    clearInterval(this.#clock);
    this.#stream?.getTracks().forEach((track) => track.stop());
    void this.#context?.close();
    [this.#stream, this.#context, this.#chunks] = [null, null, null];
  }

  /** The sound's clock beside the page's: as the browser pairs them for what is heard now (`getOutputTimestamp`), else as they are
   *  read one after the other. Either is off by a constant, which the claps measure with the camera. */
  #readClock(): void {
    const context = this.#context;
    if (!context) return;
    const stamp = context.getOutputTimestamp?.();
    const paired = stamp?.contextTime && stamp.performanceTime ? { context: stamp.contextTime, page: stamp.performanceTime } : null;
    this.#pairs.push(paired ?? { context: context.currentTime, page: performance.now() });
  }
}
