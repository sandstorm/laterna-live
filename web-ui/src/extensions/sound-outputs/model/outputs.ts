import type { SoundOutput, SoundOutputs, SoundView } from "../../../generated/index.ts";

/** The most outputs one row offers channels for when its device is not there (its channels are not known). */
const USUAL_CHANNELS = 8;

/** With one more output: on the last one's device, at the channel after it, in its role (the right side after the left). */
export function withNewOutput(settings: SoundOutputs): SoundOutputs {
  const { outputs } = settings;
  const last = outputs.at(-1);
  const id = Math.max(0, ...outputs.map((output) => output.id)) + 1;
  const output: SoundOutput = { id, name: `Output ${id}`, device: last?.device ?? "", channel: (last?.channel ?? 0) + 1, level: 0, role: last?.role ?? "pa" };
  return { ...settings, outputs: [...outputs, output] };
}

export function withoutOutput(settings: SoundOutputs, id: number): SoundOutputs {
  return { ...settings, outputs: settings.outputs.filter((output) => output.id !== id) };
}

export function withOutput(settings: SoundOutputs, id: number, change: Partial<SoundOutput>): SoundOutputs {
  return { ...settings, outputs: settings.outputs.map((output) => (output.id === id ? { ...output, ...change } : output)) };
}

/** What `device` can be: the system's output, the devices there are, and the one that is set though it is not there. */
export function deviceChoices({ devices }: SoundView, device: string): { value: string; label: string }[] {
  const there = devices.map(({ name, channels }) => ({ value: name, label: `${name} (${channels} channels)` }));
  const isKnown = device === "" || devices.some(({ name }) => name === device);
  return [{ value: "", label: "the system's output" }, ...there, ...(isKnown ? [] : [{ value: device, label: `${device} (not there)` }])];
}

/** The channels `output` can be on: those of its device, and the one that is set though the device has fewer. */
export function channelChoices({ devices }: SoundView, { device, channel }: SoundOutput): number[] {
  const there = devices.find(({ name }) => name === device)?.channels ?? USUAL_CHANNELS;
  const channels = Array.from({ length: there }, (_, k) => k + 1);
  return channel > there ? [...channels, channel] : channels;
}
