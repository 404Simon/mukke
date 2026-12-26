import type { Booth } from "./booth";
import { areaBetween, timeToCover, valueAt } from "./curve";
import { matchedGain } from "./loudness";
import { Rack } from "./rack";
import type { Jump, Point } from "./types";

const SPLICE_SECONDS = 0.004;

interface Span {
  at: number;
  offset: number;
  source: AudioBufferSourceNode;
  gain: GainNode;
}

export class Deck {
  readonly rack: Rack;
  onEnded: (() => void) | undefined;
  private spans: Span[] = [];
  private begun: number | undefined;
  private pace: Point[] = [[0, 1]];

  constructor(
    private readonly booth: Booth,
    readonly buffer: AudioBuffer,
    gain = matchedGain(buffer),
  ) {
    this.rack = new Rack(booth, gain);
  }

  get origin(): number {
    return this.begun ?? 0;
  }

  play(at: number, offset: number, pace?: readonly Point[]): void {
    this.begun ??= offset;
    if (pace !== undefined) this.pace = [...pace];
    this.cut(at);
    this.spans = this.spans.filter((span) => span.at < at);
    this.add(at, offset);
  }

  jump({ at, to }: Jump): void {
    const time = this.timeAt(at);
    if (!(time > this.now) || !Number.isFinite(time)) return;
    this.cut(time);
    this.add(time, to);
  }

  bend(points: readonly Point[]): void {
    const { now } = this;
    this.pace = [
      ...this.pace.filter(([time]) => time < now),
      [now, this.rateAt(now)],
      ...points,
    ];
    for (const span of this.spans) this.follow(span);
  }

  straighten(): void {
    const { now } = this;
    if (this.spans.some((span) => span.at > now)) this.play(now, this.positionAt(now));
  }

  rateAt(time: number): number {
    return valueAt(this.pace, time);
  }

  positionAt(time: number): number {
    const span = this.spans.filter(({ at }) => at <= time).at(-1);
    if (span === undefined) return this.spans[0]?.offset ?? 0;
    return Math.min(this.buffer.duration, span.offset + areaBetween(this.pace, span.at, time));
  }

  timeAt(position: number): number {
    const span = this.spans.at(-1);
    if (span === undefined) return Number.POSITIVE_INFINITY;
    return position <= span.offset ? span.at : timeToCover(this.pace, span.at, position - span.offset);
  }

  dispose(): void {
    this.onEnded = undefined;
    for (const { source, gain } of this.spans) {
      source.onended = null;
      source.stop();
      gain.disconnect();
    }
    this.spans = [];
    this.rack.disconnect();
  }

  private get now(): number {
    return this.booth.context.currentTime;
  }

  private add(at: number, offset: number): void {
    const { context } = this.booth;
    const source = context.createBufferSource();
    source.buffer = this.buffer;
    const gain = context.createGain();
    gain.gain.value = 0;
    gain.gain.setValueAtTime(0, at);
    gain.gain.linearRampToValueAtTime(1, at + SPLICE_SECONDS);
    source.connect(gain).connect(this.rack.input);
    const span: Span = { at, offset, source, gain };
    source.onended = () => {
      gain.disconnect();
      if (this.spans.at(-1) === span) this.onEnded?.();
    };
    this.spans.push(span);
    this.follow(span);
    source.start(at, offset);
  }

  private cut(at: number): void {
    for (const later of this.spans.filter((other) => other.at >= at)) {
      later.source.stop();
      later.gain.disconnect();
    }
    const playing = this.spans.filter((other) => other.at < at).at(-1);
    if (playing === undefined) return;
    playing.gain.gain.cancelScheduledValues(at);
    playing.gain.gain.setValueAtTime(1, at);
    playing.gain.gain.linearRampToValueAtTime(0, at + SPLICE_SECONDS);
    playing.source.stop(at + SPLICE_SECONDS);
  }

  private follow({ at, source }: Span): void {
    const start = Math.max(at, this.now);
    const { playbackRate } = source;
    playbackRate.cancelScheduledValues(start);
    playbackRate.setValueAtTime(this.rateAt(start), start);
    for (const [time, rate] of this.pace) {
      if (time > start) playbackRate.linearRampToValueAtTime(rate, time);
    }
  }
}
