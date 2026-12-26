import type { Id, QueueItem, Track } from "../types";
import type { Booth } from "./booth";
import { shifted } from "./curve";
import { Deck } from "./deck";
import type { MixPlanner } from "./planner";
import {
  DJ_OFF,
  type DeckReading,
  type DjChoice,
  type DjControls,
  type DjReading,
  type DjState,
  type DjStatus,
  type Knob,
  type Look,
  type Point,
  type Profile,
  type Side,
  type Transition,
} from "./types";

const DECODE_AHEAD_SECONDS = 45;
const COMMIT_AHEAD_SECONDS = 1;
const LATEST_COMMIT_SECONDS = 0.05;
const TURN_SECONDS = 0.03;
const REST_SECONDS = 0.5;
const RELEASE_BEATS = 8;
const EXTRA_BEATS = 32;
const REMEMBERED_LOOKS = 16;
const FULLY_ACROSS = 0.99;

export interface Playing {
  itemId: Id;
  track: Track;
  deck: Deck;
}

export interface DjHost {
  booth(): Booth;
  loadPlanner(): Promise<MixPlanner>;
  playing(): Playing | null;
  current(): Track | null;
  next(): QueueItem | null;
  skip(): void;
  isMixable(track: Track): boolean;
  isQueued(itemId: Id): boolean;
  loadTrack(id: Id): Promise<Track>;
  loadProfile(id: Id): Promise<Profile>;
  loadSungLines(track: Track): Promise<number[]>;
  loadBuffer(track: Track): Promise<AudioBuffer>;
  fail(item: QueueItem, error: unknown): void;
  bringIn(playing: Playing): void;
  handOver(): void;
  sendAway(): void;
  retire(): void;
  changed(state: DjState): void;
}

interface Prepared {
  item: QueueItem;
  track: Track;
  leaving: Deck;
  from: Profile;
  to: Profile;
  fromSung: number[];
  toSung: number[];
  transition: Transition;
  loading: boolean;
  buffer?: AudioBuffer;
}

interface Mix {
  transition: Transition;
  from: Playing;
  to: Playing;
  start: number;
  pace: number;
  handover: number;
  end: number;
  held: boolean;
}

export function crossfaderLevels(position: number): { from: number; to: number } {
  const angle = (Math.min(1, Math.max(0, position)) * Math.PI) / 2;
  return { from: Math.cos(angle), to: Math.sin(angle) };
}

export function crossfaderPosition(from: number, to: number): number {
  return from === 0 && to === 0 ? 0 : (Math.atan2(to, from) * 2) / Math.PI;
}

function withoutBeats(track: Track): Profile {
  return {
    duration: track.durationMs / 1000,
    tempo: 120,
    steady: false,
    key: null,
    beats: [],
    firstBar: 0,
    introEnd: 0,
    outroStart: 0,
    sections: [],
    drops: [],
    breaks: [],
    energy: [],
    loops: [],
  };
}

export class AutoDj implements DjControls {
  private state: DjState = DJ_OFF;
  private planner: MixPlanner | undefined;
  private prepared: Prepared | undefined;
  private preparing: Id | undefined;
  private unmixable: Id | undefined;
  private mix: Mix | undefined;
  private recent: Look[] = [];
  private stretched: Deck | undefined;
  private hurried = false;
  private takeover: number | undefined;
  private profiles = new Map<Id, Promise<Profile>>();

  constructor(private readonly host: DjHost) {}

  get enabled(): boolean {
    return this.state.enabled;
  }

  get mixing(): boolean {
    return this.mix !== undefined;
  }

  setEnabled(on: boolean): void {
    if (this.enabled === on) return;
    this.reset();
    const { length, play } = this.state;
    this.update({ ...DJ_OFF, length, play, enabled: on, status: on ? "preparing" : "off" });
  }

  reset(): void {
    if (this.mix !== undefined) this.host.booth().hush();
    this.mix = undefined;
    this.hurried = false;
    this.takeover = undefined;
    this.forget();
    if (this.enabled) this.report();
  }

  tick(): void {
    if (!this.enabled) return;
    if (this.mix !== undefined) {
      this.follow(this.mix);
      return;
    }
    const playing = this.host.playing();
    const item = this.host.next();
    if (playing === null || item === null) {
      if (item === null) this.forget();
      this.report();
      return;
    }
    if (this.prepared?.item.id !== item.id || this.prepared.leaving !== playing.deck) {
      if (this.preparing !== item.id && this.unmixable !== item.id) void this.prepare(item, playing);
      return;
    }
    this.advance(this.prepared, playing);
  }

  seeked(move: () => void): void {
    const { mix } = this;
    if (mix !== undefined) {
      if (this.handedOver(mix)) this.finish();
      else this.abort(mix);
    }
    move();
    this.replan();
  }

  deckEnded(deck: Deck): boolean {
    const { mix } = this;
    if (mix === undefined || mix.from.deck !== deck) return false;
    if (!this.handedOver(mix)) this.host.handOver();
    if (mix.held) this.release();
    return true;
  }

  mixNow(): void {
    if (!this.enabled || this.mix !== undefined || this.host.next() === null) return;
    if (this.state.status === "unavailable") {
      this.host.skip();
      return;
    }
    this.hurried = true;
    this.report();
    this.tick();
  }

  keepGoing(): boolean {
    const { prepared, planner } = this;
    if (prepared === undefined || planner === undefined || this.mix !== undefined) return false;
    const { from, leaving, transition } = prepared;
    const wanted = (EXTRA_BEATS * 60) / from.tempo;
    const jump = planner.stretch(from, leaving.positionAt(this.now), transition.start, wanted);
    if (jump === null) return false;
    leaving.jump(jump);
    return true;
  }

  choose(choice: Partial<DjChoice>): void {
    this.update({ ...this.state, ...choice });
    this.replan();
  }

  turn(side: Side, knob: Knob, value: number): void {
    const { mix } = this;
    if (mix !== undefined) this.hold(mix);
    const playing = mix?.[side] ?? this.host.playing();
    playing?.deck.rack.run(knob, this.now, [[this.now + TURN_SECONDS, value]]);
    this.update({ ...this.state, held: true });
  }

  crossfade(position: number): void {
    const { mix } = this;
    if (mix === undefined) {
      if (position <= 0) return;
      this.takeover = position;
      this.mixNow();
      return;
    }
    this.hold(mix);
    const { now } = this;
    const levels = crossfaderLevels(position);
    for (const side of ["from", "to"] as const) {
      mix[side].deck.rack.run("level", now, [[now + TURN_SECONDS, levels[side]]]);
    }
    if (position >= 0.5 && !this.handedOver(mix)) this.host.handOver();
    mix.end = position >= FULLY_ACROSS ? now + this.beat(mix) * RELEASE_BEATS : Number.POSITIVE_INFINITY;
    this.report();
  }

  release(): void {
    const { mix, now } = this;
    this.update({ ...this.state, held: false });
    if (mix === undefined) {
      this.host.playing()?.deck.rack.rest(now, now + REST_SECONDS);
      return;
    }
    if (!mix.held) return;
    const until = now + this.beat(mix) * RELEASE_BEATS;
    mix.held = false;
    mix.handover = (now + until) / 2;
    mix.end = until + mix.transition.tail / mix.pace;
    mix.to.deck.rack.rest(now, until);
    mix.from.deck.rack.run("low", now, [[mix.handover, -1]]);
    mix.from.deck.rack.run("level", now, [[until, 0]]);
  }

  read(): DjReading {
    const { mix, prepared, now } = this;
    const reading = ({ deck }: { deck: Deck }): DeckReading => ({
      position: deck.positionAt(now),
      knobs: deck.rack.read(now),
    });
    if (mix !== undefined) {
      return { elapsed: (now - mix.start) * mix.pace, from: reading(mix.from), to: reading(mix.to) };
    }
    const playing = this.host.playing();
    const start = prepared?.leaving.timeAt(prepared.transition.start);
    return {
      elapsed: start === undefined || !Number.isFinite(start) ? null : now - start,
      from: playing === null ? null : reading(playing),
      to: null,
    };
  }

  private get now(): number {
    return this.host.booth().context.currentTime;
  }

  private beat(mix: Mix): number {
    return mix.transition.beat / mix.pace;
  }

  private handedOver(mix: Mix): boolean {
    return this.host.playing()?.deck === mix.to.deck;
  }

  private forget(): void {
    this.prepared = undefined;
    this.preparing = undefined;
    this.unmixable = undefined;
  }

  private follow(mix: Mix): void {
    const { now } = this;
    if (!this.handedOver(mix)) {
      if (!this.host.isQueued(mix.to.itemId)) {
        this.abort(mix);
        return;
      }
      if (now >= mix.handover) this.host.handOver();
    }
    if (now >= mix.end) this.finish();
  }

  private async prepare(item: QueueItem, { track: leavingTrack, deck }: Playing): Promise<void> {
    this.forget();
    this.preparing = item.id;
    this.report();
    const stale = (): boolean => this.preparing !== item.id || this.host.playing()?.deck !== deck;
    try {
      const track = await this.host.loadTrack(item.trackId);
      if (!this.host.isMixable(track)) {
        if (!stale()) this.unmixable = item.id;
        return;
      }
      const [planner, from, to, fromSung, toSung] = await Promise.all([
        this.host.loadPlanner(),
        this.profile(leavingTrack),
        this.profile(track),
        this.host.loadSungLines(leavingTrack),
        this.host.loadSungLines(track),
      ]);
      if (stale()) return;
      this.planner = planner;
      const songs = { item, track, leaving: deck, from, to, fromSung, toSung, loading: false };
      this.prepared = { ...songs, transition: this.plan(planner, songs, false) };
      this.report();
    } catch (error) {
      if (!stale()) this.host.fail(item, error);
    } finally {
      if (this.preparing === item.id) {
        this.preparing = undefined;
        this.report();
      }
    }
  }

  private profile(track: Track): Promise<Profile> {
    const known = this.profiles.get(track.id);
    if (known !== undefined) return known;
    const loading = this.host.loadProfile(track.id).catch(() => {
      this.profiles.delete(track.id);
      return withoutBeats(track);
    });
    this.profiles.set(track.id, loading);
    return loading;
  }

  private plan(
    planner: MixPlanner,
    songs: Omit<Prepared, "transition">,
    immediately: boolean,
  ): Transition {
    return planner.plan({
      from: songs.from,
      to: songs.to,
      fromSung: songs.fromSung,
      toSung: songs.toSung,
      position: songs.leaving.positionAt(this.now),
      since: songs.leaving.origin,
      now: immediately,
      style: this.state.style,
      length: this.state.length,
      play: this.state.play,
      recent: this.recent,
    });
  }

  private replan(immediately = false): void {
    const { prepared, planner } = this;
    if (prepared === undefined || planner === undefined || this.mix !== undefined) return;
    prepared.transition = this.plan(planner, prepared, immediately);
    this.report();
  }

  private advance(prepared: Prepared, playing: Playing): void {
    const { stretch } = prepared.transition;
    if (stretch !== null && this.stretched !== prepared.leaving) {
      this.stretched = prepared.leaving;
      prepared.leaving.jump(stretch);
    }
    const left = prepared.leaving.timeAt(prepared.transition.start) - this.now;
    if (this.hurried || left <= DECODE_AHEAD_SECONDS) this.load(prepared);
    if (prepared.buffer === undefined) return;
    if (this.hurried || left < LATEST_COMMIT_SECONDS) this.replan(true);
    else if (left > COMMIT_AHEAD_SECONDS) return;
    this.launch(prepared, playing, prepared.buffer);
  }

  private load(prepared: Prepared): void {
    if (prepared.loading) return;
    prepared.loading = true;
    this.host.loadBuffer(prepared.track).then(
      (buffer) => {
        prepared.buffer = buffer;
        if (this.hurried) this.tick();
      },
      (error: unknown) => {
        if (this.prepared !== prepared) return;
        this.forget();
        this.host.fail(prepared.item, error);
      },
    );
  }

  private launch(prepared: Prepared, from: Playing, buffer: AudioBuffer): void {
    const { transition, item, track } = prepared;
    const { now } = this;
    const booth = this.host.booth();
    const manual = this.takeover !== undefined;
    from.deck.bend([]);
    const pace = from.deck.rateAt(now);
    const start = Math.max(now, from.deck.timeAt(transition.start));
    const at = (seconds: number): number => start + seconds / pace;
    const deck = new Deck(booth, buffer);
    const to: Playing = { itemId: item.id, track, deck };
    const speed = transition.rate * pace;
    deck.play(at(manual ? 0 : transition.entersAfter), transition.entry, [
      [now, speed],
      [at(transition.length), speed],
      [at(transition.length + transition.glide), 1],
    ]);
    for (const side of [from, to]) side.deck.rack.tune(transition.beat / pace);
    this.mix = {
      transition,
      from,
      to,
      start,
      pace,
      handover: at(transition.handover),
      end: at(transition.length + transition.tail),
      held: false,
    };
    this.host.bringIn(to);
    if (manual) deck.rack.run("level", now, [[now, 0]]);
    else this.perform(this.mix, at);
    this.recent = [...this.recent, transition.look].slice(-REMEMBERED_LOOKS);
    const position = this.takeover;
    this.hurried = false;
    this.takeover = undefined;
    this.forget();
    this.update({ ...this.state, style: null, held: false });
    if (position !== undefined) this.crossfade(position);
  }

  private perform({ transition, from, to, start, pace }: Mix, at: (seconds: number) => number): void {
    const { now } = this;
    for (const jump of transition.fromJumps) from.deck.jump(jump);
    for (const jump of transition.toJumps) to.deck.jump(jump);
    if (transition.brakeAfter !== null) {
      from.deck.bend([
        [at(transition.brakeAfter), pace],
        [at(transition.length), 0],
      ]);
    }
    const moved = new Set<Knob>();
    for (const { deck: side, control, points } of transition.moves) {
      if (control === "riser") {
        this.host.booth().rise(points, start, pace);
        continue;
      }
      const steps: Point[] = shifted(points, start, pace);
      const [first] = steps;
      if (side === "from") {
        moved.add(control);
        from.deck.rack.run(control, now, steps);
      } else if (first !== undefined) {
        to.deck.rack.run(control, now, [[now, first[1]], ...steps]);
      }
    }
    from.deck.rack.rest(now, Math.max(start, now + TURN_SECONDS), moved);
  }

  private hold(mix: Mix): void {
    if (mix.held) return;
    const { now } = this;
    mix.held = true;
    mix.handover = Number.POSITIVE_INFINITY;
    mix.end = Number.POSITIVE_INFINITY;
    this.host.booth().hush();
    mix.from.deck.straighten();
    mix.from.deck.bend([]);
    for (const { deck } of [mix.from, mix.to]) deck.rack.hold(now);
    this.update({ ...this.state, held: true });
  }

  private abort(mix: Mix): void {
    const { now } = this;
    this.mix = undefined;
    this.host.booth().hush();
    mix.from.deck.straighten();
    mix.from.deck.bend([[now + REST_SECONDS, 1]]);
    mix.from.deck.rack.rest(now, now + REST_SECONDS);
    this.host.sendAway();
    this.update({ ...this.state, held: false });
  }

  private finish(): void {
    this.mix = undefined;
    this.host.retire();
    this.report();
  }

  private report(): void {
    this.update(this.state);
  }

  private update(state: DjState): void {
    const next = state.enabled ? { ...state, ...this.outlook() } : state;
    const same = (Object.keys(next) as (keyof DjState)[]).every((key) => next[key] === this.state[key]);
    this.state = next;
    if (!same) this.host.changed(next);
  }

  private outlook(): Pick<DjState, "status" | "from" | "to" | "transition" | "extendable"> {
    const { mix, prepared } = this;
    if (mix !== undefined) {
      return {
        status: "mixing",
        from: mix.from.track.id,
        to: mix.to.track.id,
        transition: mix.transition,
        extendable: false,
      };
    }
    const current = this.host.current();
    const item = this.host.next();
    const songs = { from: current?.id ?? null, to: item?.trackId ?? null };
    if (prepared === undefined) {
      return { ...songs, status: this.waitingFor(current, item), transition: null, extendable: false };
    }
    return {
      ...songs,
      status: this.hurried ? "fetching" : "ready",
      transition: prepared.transition,
      extendable: prepared.from.loops.length > 0,
    };
  }

  private waitingFor(current: Track | null, item: QueueItem | null): DjStatus {
    if (current === null || item === null) return "idle";
    if (!this.host.isMixable(current) || this.unmixable === item.id) return "unavailable";
    return this.hurried ? "fetching" : "preparing";
  }
}
