import type { EternalBeat, PlannedBeat } from "../types";
import type { EternalPlanner } from "./planner";

const LOOK_AHEAD_SECONDS = 3;
const SCHEDULER_INTERVAL_MS = 100;
export const BEAT_FADE_SECONDS = 0.002;

interface TimelineEntry {
  step: PlannedBeat;
  at: number;
  duration: number;
  sourceStart: number;
}

interface SchedulerOptions {
  context: AudioContext;
  buffer: AudioBuffer;
  beats: EternalBeat[];
  planner: EternalPlanner;
  initialBeat: number;
  initialOffset?: number;
  destination: AudioNode;
  onBeat(step: PlannedBeat): void;
}

export class EndlessScheduler {
  private readonly output: GainNode;
  private readonly sources = new Set<{ source: AudioBufferSourceNode; envelope: GainNode }>();
  private timer: number | undefined;
  private cursor = 0;
  private pending: PlannedBeat | null;
  private timeline: TimelineEntry[] = [];
  private current: TimelineEntry | undefined;
  private disposed = false;
  private first = true;
  private readonly initialOffset: number;
  private readonly startPositionMs: number;

  constructor(private readonly options: SchedulerOptions) {
    const beat = options.beats[options.initialBeat];
    if (beat === undefined) {
      throw new Error("The playback graph contains no beats");
    }
    this.output = options.context.createGain();
    this.output.gain.value = 1;
    this.output.connect(options.destination);
    this.initialOffset = Math.max(0, Math.min(options.initialOffset ?? 0, beat.duration));
    this.startPositionMs = (beat.start + this.initialOffset) * 1000;
    this.pending = { beat: options.initialBeat, jumpedFrom: null, probability: 1 };
  }

  start(): void {
    if (this.disposed) return;
    this.cursor = this.options.context.currentTime + 0.05;
    this.fillQueue();
    this.startTimer();
  }

  startTimer(): void {
    if (this.disposed || this.timer !== undefined) return;
    this.timer = window.setInterval(() => this.tick(), SCHEDULER_INTERVAL_MS);
    this.fillQueue();
  }

  stopTimer(): void {
    if (this.timer !== undefined) {
      window.clearInterval(this.timer);
      this.timer = undefined;
    }
  }

  positionMs(): number {
    const now = this.options.context.currentTime;
    let active = this.current;
    if (active !== undefined && now >= active.at + active.duration) active = undefined;
    for (const entry of this.timeline) {
      if (entry.at <= now) active = entry;
      else break;
    }
    if (active === undefined) {
      const first = this.current ?? this.timeline[0];
      if (first === undefined || now < first.at) return this.startPositionMs;
      return (first.sourceStart + first.duration) * 1000;
    }
    const elapsed = Math.max(0, Math.min(now - active.at, active.duration));
    return (active.sourceStart + elapsed) * 1000;
  }

  stop(): void {
    if (this.disposed) return;
    this.disposed = true;
    this.stopTimer();
    for (const { source } of this.sources) {
      try {
        source.stop();
      } catch {
        continue;
      }
    }
    for (const { source, envelope } of this.sources) {
      source.disconnect();
      envelope.disconnect();
    }
    this.sources.clear();
    this.timeline = [];
    this.current = undefined;
    this.output.disconnect();
  }

  private tick(): void {
    if (this.disposed) return;
    this.fillQueue();
    while (this.timeline.length > 0 && (this.timeline[0]?.at ?? Infinity) <= this.options.context.currentTime) {
      const head = this.timeline.shift();
      if (head === undefined) break;
      this.current = head;
      this.options.onBeat(head.step);
    }
  }

  private fillQueue(): void {
    const { context, beats, planner } = this.options;
    for (let guard = 0; guard < 64 && this.cursor < context.currentTime + LOOK_AHEAD_SECONDS; guard++) {
      const step = this.pending;
      if (step === null) break;
      const beat = beats[step.beat];
      if (beat === undefined) break;
      const next = planner.next();
      const first = this.first;
      this.first = false;
      this.schedule(step, beat, next, first ? this.initialOffset : 0);
      this.pending = next;
      if (next === null) break;
    }
  }

  private schedule(
    step: PlannedBeat,
    beat: EternalBeat,
    next: PlannedBeat | null,
    offsetInBeat: number,
  ): void {
    const { context, buffer } = this.options;
    const rate = buffer.sampleRate;
    const startFrame = Math.round((beat.start + offsetInBeat) * rate);
    const requestedEndFrame = Math.round((beat.start + beat.duration) * rate);
    const endFrame = Math.min(requestedEndFrame, buffer.length);
    const sourceStart = startFrame / rate;
    const duration = Math.max(0, endFrame - startFrame) / rate;
    if (duration <= 0) return;
    const fade = Math.min(BEAT_FADE_SECONDS, duration / 3);
    const source = context.createBufferSource();
    const envelope = context.createGain();
    source.buffer = buffer;
    source.connect(envelope).connect(this.output);
    const fadeIn = step.jumpedFrom !== null || offsetInBeat > 0;
    envelope.gain.setValueAtTime(fadeIn ? 0 : 1, this.cursor);
    if (fadeIn) {
      envelope.gain.linearRampToValueAtTime(1, this.cursor + fade);
    }
    if (next !== null && next.jumpedFrom !== null) {
      envelope.gain.setValueAtTime(1, this.cursor + duration - fade);
      envelope.gain.linearRampToValueAtTime(0, this.cursor + duration);
    }
    source.start(this.cursor, sourceStart, duration);
    source.stop(this.cursor + duration);
    this.timeline.push({ step, at: this.cursor, duration, sourceStart });
    const handle = { source, envelope };
    this.sources.add(handle);
    source.onended = () => {
      this.sources.delete(handle);
      source.disconnect();
      envelope.disconnect();
    };
    this.cursor += duration;
  }
}
