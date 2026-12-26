const TARGET_LUFS = -18;
const SILENCE_LUFS = -70;
const RELATIVE_GATE = 10;
const BLOCK_SECONDS = 0.4;
const SAMPLED_EVERY_SECONDS = 1.6;
const SETTLE_SECONDS = 0.05;

type Biquad = readonly [b0: number, b1: number, b2: number, a1: number, a2: number];

export type Recording = Pick<
  AudioBuffer,
  "sampleRate" | "length" | "numberOfChannels" | "getChannelData"
>;

const gains = new WeakMap<Recording, number>();

function presence(sampleRate: number): Biquad {
  const amplitude = 10 ** (4 / 40);
  const angle = (2 * Math.PI * 1500) / sampleRate;
  const cos = Math.cos(angle);
  const slope = (2 * Math.sqrt(amplitude) * Math.sin(angle)) / (2 * Math.SQRT1_2);
  const a0 = amplitude + 1 - (amplitude - 1) * cos + slope;
  return [
    (amplitude * (amplitude + 1 + (amplitude - 1) * cos + slope)) / a0,
    (-2 * amplitude * (amplitude - 1 + (amplitude + 1) * cos)) / a0,
    (amplitude * (amplitude + 1 + (amplitude - 1) * cos - slope)) / a0,
    (2 * (amplitude - 1 - (amplitude + 1) * cos)) / a0,
    (amplitude + 1 - (amplitude - 1) * cos - slope) / a0,
  ];
}

function rumbleCut(sampleRate: number): Biquad {
  const angle = (2 * Math.PI * 38.13) / sampleRate;
  const cos = Math.cos(angle);
  const alpha = Math.sin(angle);
  const a0 = 1 + alpha;
  return [(1 + cos) / 2 / a0, -(1 + cos) / a0, (1 + cos) / 2 / a0, (-2 * cos) / a0, (1 - alpha) / a0];
}

function filtered(samples: Float32Array, [b0, b1, b2, a1, a2]: Biquad): Float32Array {
  const output = new Float32Array(samples.length);
  let first = 0;
  let second = 0;
  for (let index = 0; index < samples.length; index++) {
    const input = samples[index] ?? 0;
    const value = b0 * input + first;
    first = b1 * input - a1 * value + second;
    second = b2 * input - a2 * value;
    output[index] = value;
  }
  return output;
}

function mean(values: readonly number[]): number {
  return values.reduce((sum, value) => sum + value, 0) / values.length;
}

function toLufs(power: number): number {
  return -0.691 + 10 * Math.log10(power);
}

export function loudnessOf(recording: Recording): number {
  const { sampleRate, length, numberOfChannels } = recording;
  const shelf = presence(sampleRate);
  const cut = rumbleCut(sampleRate);
  const settle = Math.round(SETTLE_SECONDS * sampleRate);
  const size = settle + Math.round(BLOCK_SECONDS * sampleRate);
  const channels = Array.from({ length: Math.min(2, numberOfChannels) }, (_, channel) =>
    recording.getChannelData(channel),
  );
  const power = (start: number): number =>
    2 *
    mean(
      channels.map((samples) => {
        const block = filtered(filtered(samples.subarray(start, start + size), shelf), cut).subarray(settle);
        return block.reduce((sum, sample) => sum + sample * sample, 0) / block.length;
      }),
    );
  const blocks: number[] = [];
  for (let start = 0; start + size <= length; start += Math.round(SAMPLED_EVERY_SECONDS * sampleRate)) {
    blocks.push(power(start));
  }
  const audible = blocks.filter((block) => toLufs(block) > SILENCE_LUFS);
  if (audible.length === 0) return SILENCE_LUFS;
  const gate = toLufs(mean(audible)) - RELATIVE_GATE;
  return toLufs(mean(audible.filter((block) => toLufs(block) > gate)));
}

export function matchedGain(recording: Recording): number {
  const known = gains.get(recording);
  if (known !== undefined) return known;
  const loudness = loudnessOf(recording);
  const gain = loudness <= SILENCE_LUFS ? 1 : 10 ** ((TARGET_LUFS - loudness) / 20);
  gains.set(recording, gain);
  return gain;
}
