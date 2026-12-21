import type { SoundOutputs } from "../../../../generated/index.ts";

/** Per channel of a file, the numbers of the outputs it is heard on. */
export type ChannelOutputs = number[][];

/** Where a file with `channels` channels is heard, as `chosen` for the song, else as usual: one channel on the first two outputs,
 *  several each on the output at its place (as sound_outputs.rs has it). */
export function outputsOf({ outputs }: SoundOutputs, channels: number, chosen?: ChannelOutputs): ChannelOutputs {
  const ids = outputs.map(({ id }) => id);
  const each = (of: (channel: number) => number[]) => Array.from({ length: channels }, (_, channel) => of(channel));
  if (chosen) return each((channel) => (chosen[channel] ?? []).filter((id) => ids.includes(id)));
  return channels === 1 ? [ids.slice(0, 2)] : each((channel) => ids.slice(channel, channel + 1));
}

/** The channel heard on `output` too, or not any more. */
export function toggled(heard: ChannelOutputs, channel: number, output: number): ChannelOutputs {
  const change = (ids: number[]) => (ids.includes(output) ? ids.filter((id) => id !== output) : [...ids, output]);
  return heard.map((ids, k) => (k === channel ? change(ids) : ids));
}
