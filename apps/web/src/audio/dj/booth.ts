import { shifted } from "./curve";
import type { Point } from "./types";

const CEILING_DB = -1;
const RATIO = 20;
const MAKEUP_DB = 0.6 * -CEILING_DB * (1 - 1 / RATIO);
const ROOM_SECONDS = 2.6;
const ROOM_PREDELAY = 0.02;
const RISER_GAIN = 0.1;
const RISER_LOW = 500;
const RISER_HIGH = 7000;

function noise(context: BaseAudioContext, seconds: number, shape: (time: number) => number): AudioBuffer {
  const frames = Math.round(context.sampleRate * seconds);
  const buffer = context.createBuffer(2, frames, context.sampleRate);
  for (let channel = 0; channel < buffer.numberOfChannels; channel++) {
    const samples = buffer.getChannelData(channel);
    for (let frame = 0; frame < frames; frame++) {
      samples[frame] = (Math.random() * 2 - 1) * shape(frame / context.sampleRate);
    }
  }
  return buffer;
}

export class Booth {
  readonly input: GainNode;
  readonly room: GainNode;
  private riser: AudioBufferSourceNode | undefined;

  constructor(
    readonly context: BaseAudioContext,
    output: AudioNode,
  ) {
    this.input = context.createGain();
    const limiter = context.createDynamicsCompressor();
    limiter.threshold.value = CEILING_DB;
    limiter.ratio.value = RATIO;
    limiter.knee.value = 0;
    limiter.attack.value = 0.002;
    limiter.release.value = 0.12;
    const trim = context.createGain();
    trim.gain.value = 10 ** (-MAKEUP_DB / 20);
    this.input.connect(limiter).connect(trim).connect(output);

    this.room = context.createGain();
    const delay = context.createDelay(1);
    delay.delayTime.value = ROOM_PREDELAY;
    const thin = context.createBiquadFilter();
    thin.type = "highpass";
    thin.frequency.value = 220;
    const soft = context.createBiquadFilter();
    soft.type = "lowpass";
    soft.frequency.value = 6500;
    const reverb = context.createConvolver();
    reverb.buffer = noise(context, ROOM_SECONDS, (time) => 10 ** ((-3 * time) / ROOM_SECONDS));
    this.room.connect(delay).connect(thin).connect(soft).connect(reverb).connect(this.input);
  }

  rise(points: readonly Point[], start: number, pace: number): void {
    this.hush();
    const steps = shifted(points, start, pace);
    const [first] = steps;
    const last = steps.at(-1);
    if (first === undefined || last === undefined) return;
    const source = this.context.createBufferSource();
    source.buffer = noise(this.context, 2, () => 1);
    source.loop = true;
    const band = this.context.createBiquadFilter();
    band.type = "bandpass";
    band.Q.value = 1.2;
    const gain = this.context.createGain();
    gain.gain.value = 0;
    gain.gain.setValueAtTime(0, first[0]);
    band.frequency.setValueAtTime(RISER_LOW, first[0]);
    for (const [time, value] of steps) {
      gain.gain.linearRampToValueAtTime(value * RISER_GAIN, time);
      band.frequency.exponentialRampToValueAtTime(RISER_LOW * (RISER_HIGH / RISER_LOW) ** value, time);
    }
    source.connect(band).connect(gain).connect(this.input);
    source.onended = () => gain.disconnect();
    source.start(first[0]);
    source.stop(last[0]);
    this.riser = source;
  }

  hush(): void {
    this.riser?.disconnect();
    this.riser = undefined;
  }
}
