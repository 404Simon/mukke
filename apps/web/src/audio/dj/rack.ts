import { Automation, type Target } from "./automation";
import type { Booth } from "./booth";
import { KNOBS, type Knob, type Knobs, type Point } from "./types";

const KILL_DB = 32;
const BOOST_DB = 6;
const LOW_HZ = 220;
const MID_HZ = 1000;
const HIGH_HZ = 3800;
const DARKEST_HZ = 180;
const THINNEST_HZ = 6000;
const SUBSONIC_HZ = 10;
const ECHO_BEATS = 0.75;
const LONGEST_ECHO = 2;
const FEEDBACK = 0.58;

export const REST: Knobs = { level: 1, low: 0, mid: 0, high: 0, filter: 0, echo: 0, reverb: 0 };

function decibels(value: number): number {
  return value * (value < 0 ? KILL_DB : BOOST_DB);
}

export class Rack {
  readonly input: GainNode;
  private readonly output: GainNode;
  private readonly send: GainNode;
  private readonly delay: DelayNode;
  private readonly knobs: Record<Knob, Automation>;

  constructor(booth: Booth, gain: number) {
    const { context } = booth;
    const open = context.sampleRate / 2;
    const filter = (type: BiquadFilterType, frequency: number): BiquadFilterNode => {
      const node = context.createBiquadFilter();
      node.type = type;
      node.frequency.value = frequency;
      return node;
    };
    const wire = (value = 0): GainNode => {
      const node = context.createGain();
      node.gain.value = value;
      return node;
    };
    this.input = wire(gain);
    this.output = wire(1);
    const low = filter("lowshelf", LOW_HZ);
    const mid = filter("peaking", MID_HZ);
    mid.Q.value = 0.5;
    const high = filter("highshelf", HIGH_HZ);
    const dark = filter("lowpass", open);
    const thin = filter("highpass", SUBSONIC_HZ);
    dark.Q.value = 2;
    thin.Q.value = 2;
    const level = wire();
    this.input.connect(low).connect(mid).connect(high).connect(dark).connect(thin);
    thin.connect(level).connect(this.output);

    this.send = wire();
    this.delay = context.createDelay(LONGEST_ECHO);
    const feedback = wire(FEEDBACK);
    const tone = filter("bandpass", 1100);
    tone.Q.value = 0.4;
    thin.connect(this.send).connect(this.delay).connect(tone).connect(this.output);
    tone.connect(feedback).connect(this.delay);

    const room = wire();
    thin.connect(room).connect(booth.room);
    this.output.connect(booth.input);

    const plain = (param: AudioParam): Target => ({ param, scale: (value) => value });
    const shelf = (node: BiquadFilterNode): Target => ({ param: node.gain, scale: decibels });
    const targets: Record<Knob, Target[]> = {
      level: [plain(level.gain)],
      low: [shelf(low)],
      mid: [shelf(mid)],
      high: [shelf(high)],
      filter: [
        {
          param: dark.frequency,
          scale: (value) => open * (DARKEST_HZ / open) ** Math.max(0, -value),
          exponential: true,
        },
        {
          param: thin.frequency,
          scale: (value) => SUBSONIC_HZ * (THINNEST_HZ / SUBSONIC_HZ) ** Math.max(0, value),
          exponential: true,
        },
      ],
      echo: [plain(this.send.gain)],
      reverb: [plain(room.gain)],
    };
    this.knobs = Object.fromEntries(
      KNOBS.map((knob) => [knob, new Automation(REST[knob], targets[knob])]),
    ) as Record<Knob, Automation>;
  }

  tune(beat: number): void {
    this.delay.delayTime.value = Math.min(LONGEST_ECHO, beat * ECHO_BEATS);
  }

  run(knob: Knob, now: number, points: readonly Point[]): void {
    this.knobs[knob].run(now, points);
  }

  value(knob: Knob, time: number): number {
    return this.knobs[knob].value(time);
  }

  read(time: number): Knobs {
    return Object.fromEntries(KNOBS.map((knob) => [knob, this.value(knob, time)])) as Knobs;
  }

  hold(now: number): void {
    for (const knob of KNOBS) this.knobs[knob].hold(now);
  }

  rest(now: number, until: number, except: ReadonlySet<Knob> = new Set()): void {
    for (const knob of KNOBS) {
      if (!except.has(knob)) this.run(knob, now, [[until, REST[knob]]]);
    }
  }

  disconnect(): void {
    this.output.disconnect();
    this.send.disconnect();
  }
}
