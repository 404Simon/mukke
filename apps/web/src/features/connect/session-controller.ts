import type {
  EternalJump,
  EternalOptions,
  PlayerController,
  PlayerState,
  Queue as PlayerQueue,
  ReplayGainMode,
  RepeatMode,
} from "../../audio/types";
import { DJ_OFF, type DjControls, type DjState } from "../../audio/dj/types";
import { Engine, PLAYBACK_BLOCKED } from "../../audio/engine";
import type {
  Id,
  OnlineDevice,
  Queue,
  QueueOp,
  Session,
  TransportCommand,
} from "../../api/types";
import {
  getClockOffset,
  getDeviceId,
  on,
  sendFrame,
  wakeConnection,
  type ClientFrame,
  type ServerFrame,
} from "../../data/ws";
import {
  applyQueueOp,
  emptySession,
  extrapolatePosition,
  queueEqual,
  sessionTrackId,
  withModes,
  type ModePatch,
} from "./session-model";
import { resetConnectUi, useConnectUi } from "./state";

type ServerFrameType = ServerFrame["t"];

export interface SessionTransport {
  send(frame: ClientFrame): boolean;
  on<T extends ServerFrameType>(
    type: T,
    handler: (frame: Extract<ServerFrame, { t: T }>) => void,
  ): () => void;
  getClockOffset(): number;
  getDeviceId(): string;
  wake(): void;
}

export interface SessionControllerOptions {
  engine?: Engine;
  transport?: SessionTransport;
}

const wsTransport: SessionTransport = {
  send: (frame) => sendFrame(frame),
  on: (type, handler) => on(type, handler),
  getClockOffset: () => getClockOffset(),
  getDeviceId: () => getDeviceId(),
  wake: () => wakeConnection(),
};

const PUBLISH_INTERVAL_MS = 10_000;
const PENDING_MODE_MS = 5_000;
const REMOTE_DJ: DjState = { ...DJ_OFF, enabled: true, status: "idle" };

function toPlayerQueue(queue: Queue): PlayerQueue {
  return {
    items: queue.items,
    index: queue.index,
    contextLabel: queue.contextLabel ?? null,
  };
}

function queueItemId(queue: Queue): Id | null {
  return queue.items[queue.index]?.id ?? null;
}

function engineSignature(state: PlayerState): string {
  const eternal = state.eternal.enabled ? "1" : "0";
  return [
    state.trackId ?? "",
    state.playing ? "1" : "0",
    state.buffering ? "1" : "0",
    state.volume.toFixed(3),
    state.shuffle ? "1" : "0",
    state.repeat,
    eternal,
    state.eternal.status,
    state.error ?? "",
    String(state.queue.index),
  ].join("|");
}

export class SessionController implements PlayerController {
  readonly dj: DjControls;
  private readonly engine: Engine;
  private readonly transport: SessionTransport;
  private readonly selfDeviceId: Id;
  private readonly listeners = new Set<(state: PlayerState) => void>();
  private readonly disposers: Array<() => void> = [];
  private readonly engineUnsubscribe: () => void;
  private session: Session;
  private pendingModes: ModePatch = {};
  private pendingUntil = 0;
  private state: PlayerState;
  private devices: OnlineDevice[] = [];
  private active = false;
  private applying = 0;
  private disposed = false;
  private starting = false;
  private reclaiming = false;
  private engineSignatureValue = "";
  private publishTimer: ReturnType<typeof setInterval> | null = null;
  private retry: (() => void) | null = null;
  private redo: (() => void) | null = null;

  constructor(options: SessionControllerOptions = {}) {
    this.transport = options.transport ?? wsTransport;
    this.engine = options.engine ?? new Engine({ active: false });
    this.dj = this.createDjControls();
    this.selfDeviceId = this.transport.getDeviceId();
    this.session = emptySession(Date.now());
    this.state = this.computeState();
    this.engineUnsubscribe = this.engine.subscribe(() => {
      this.handleEngineState();
    });
    this.disposers.push(
      this.transport.on("welcome", (frame) => this.handleWelcome(frame)),
      this.transport.on("session", (frame) => this.handleSession(frame.session)),
      this.transport.on("devices", (frame) => this.handleDevices(frame.devices)),
      this.transport.on("command", (frame) => this.handleCommand(frame.cmd)),
      this.transport.on("activate", (frame) => this.handleActivate(frame.positionMs, frame.play)),
      this.transport.on("deactivate", () => this.handleDeactivate()),
      this.transport.on("conflict", (frame) => this.handleConflict(frame.session)),
    );
    this.refreshState();
  }

  getState(): PlayerState {
    return this.state;
  }

  subscribe(listener: (state: PlayerState) => void): () => void {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  }

  position(): { positionMs: number; durationMs: number } {
    if (this.active) return this.engine.position();
    return {
      positionMs: extrapolatePosition(
        this.session,
        Date.now(),
        this.transport.getClockOffset(),
      ),
      durationMs: 0,
    };
  }

  playQueue(trackIds: Id[], index: number, contextLabel?: string): void {
    this.queueOp(
      { op: "playQueue", trackIds, index, contextLabel: contextLabel ?? null },
      true,
    );
  }

  enqueue(trackIds: Id[], mode: "next" | "last"): void {
    this.queueOp({ op: "enqueue", trackIds, mode }, false);
  }

  removeFromQueue(itemIds: Id[]): void {
    if (itemIds.length === 0) return;
    this.queueOp({ op: "removeFromQueue", itemIds }, false);
  }

  moveQueueItem(itemId: Id, toIndex: number): void {
    this.queueOp({ op: "moveQueueItem", itemId, toIndex }, false);
  }

  jump(index: number): void {
    this.queueOp({ op: "jump", index }, true);
  }

  play(): void {
    if (this.active) {
      this.engine.play();
      return;
    }
    this.sendCommand({ c: "play" });
  }

  pause(): void {
    if (this.active) {
      this.engine.pause();
      return;
    }
    this.sendCommand({ c: "pause" });
  }

  toggle(): void {
    if (this.active) {
      this.engine.toggle();
      return;
    }
    this.sendCommand(this.session.playing ? { c: "pause" } : { c: "play" });
  }

  next(): void {
    if (this.active) {
      this.engine.next();
      return;
    }
    this.sendCommand({ c: "next" });
  }

  previous(): void {
    if (this.active) {
      this.engine.previous();
      this.sendState();
      return;
    }
    this.sendCommand({ c: "previous" });
  }

  seek(positionMs: number): void {
    if (this.active) {
      this.engine.seek(positionMs);
      this.sendState();
      return;
    }
    this.sendCommand({ c: "seek", positionMs: Math.max(0, Math.round(positionMs)) });
  }

  setVolume(volume: number): void {
    if (this.active) {
      this.engine.setVolume(volume);
      return;
    }
    this.sendCommand({ c: "setVolume", volume });
  }

  setShuffle(on: boolean): void {
    if (this.session.shuffle === on) return;
    this.changeMode({ shuffle: on });
    if (this.active) {
      this.suppress(() => {
        this.engine.setShuffle(on);
      });
      this.engineSignatureValue = engineSignature(this.engine.getState());
    }
    this.refreshState();
  }

  setRepeat(mode: RepeatMode): void {
    if (this.session.repeat === mode) return;
    this.changeMode({ repeat: mode });
    if (this.active) {
      this.suppress(() => {
        this.engine.setRepeat(mode);
      });
      this.engineSignatureValue = engineSignature(this.engine.getState());
    }
    this.refreshState();
  }

  setEternal(on: boolean): void {
    if (this.session.eternal.enabled === on) return;
    this.changeMode(on ? { eternalEnabled: true, autoDj: false } : { eternalEnabled: false });
    if (this.active) {
      this.suppress(() => {
        this.engine.setEternal(on);
      });
      this.engineSignatureValue = engineSignature(this.engine.getState());
    }
    this.refreshState();
  }

  private createDjControls(): DjControls {
    const { dj } = this.engine;
    return {
      ...dj,
      setEnabled: (on) => this.setAutoDj(on),
      mixNow: () => {
        if (this.active) dj.mixNow();
        else this.sendCommand({ c: "mixNow" });
      },
    };
  }

  private setAutoDj(on: boolean): void {
    if (this.session.autoDj === on) return;
    this.changeMode(on ? { autoDj: true, eternalEnabled: false } : { autoDj: false });
    if (this.active) {
      this.suppress(() => {
        this.engine.dj.setEnabled(on);
      });
      this.engineSignatureValue = engineSignature(this.engine.getState());
    }
    this.refreshState();
  }

  setReplayGain(mode: ReplayGainMode): void {
    this.engine.setReplayGain(mode);
  }

  setCrossfade(seconds: number): void {
    this.engine.setCrossfade(seconds);
  }

  setEternalOptions(options: EternalOptions): void {
    this.suppress(() => {
      this.engine.setEternalOptions(options);
    });
    this.engineSignatureValue = engineSignature(this.engine.getState());
    this.refreshState();
  }

  dispose(): void {
    if (this.disposed) return;
    this.disposed = true;
    this.clearPublishTimer();
    this.engineUnsubscribe();
    for (const dispose of this.disposers) dispose();
    this.engine.destroy();
    this.listeners.clear();
    resetConnectUi();
  }

  private queueOp(op: QueueOp, start: boolean): void {
    if (this.disposed) return;
    const base = this.session;
    const wasActive = this.active;
    if (!this.sendOrRetry({ t: "queue", baseVersion: base.version, op }, () => this.queueOp(op, start))) {
      return;
    }
    this.redo = () => this.queueOp(op, start);
    const before = queueItemId(base.queue);
    const queue = applyQueueOp(base.queue, op);
    const after = queueItemId(queue);
    const now = Date.now() + this.transport.getClockOffset();
    this.session = {
      ...base,
      version: base.version + 1,
      queue,
      positionMs: before === after ? base.positionMs : 0,
      positionAt: before === after ? base.positionAt : now,
    };
    if (start && !wasActive) this.sendCommand({ c: "play" });
    if (this.active) {
      this.suppress(() => {
        this.engine.setQueue(queue.items, queue.index, queue.contextLabel ?? null, start);
      });
      this.engineSignatureValue = engineSignature(this.engine.getState());
      this.refreshState();
      this.updatePublishTimer();
      this.sendState();
      return;
    }
    this.refreshState();
  }

  private sendCommand(cmd: TransportCommand): void {
    this.sendOrRetry({ t: "command", cmd }, () => this.sendCommand(cmd));
  }

  // The latest action that found the socket closed runs again on the next welcome.
  private sendOrRetry(frame: ClientFrame, retry: () => void): boolean {
    if (this.transport.send(frame)) {
      this.retry = null;
      return true;
    }
    this.retry = retry;
    this.transport.wake();
    return false;
  }

  private sendState(jump?: EternalJump): void {
    if (!this.active || this.disposed || this.starting) return;
    const state = this.engine.getState();
    const position = this.engine.position();
    this.transport.send({
      t: "state",
      positionMs: Math.max(0, Math.round(position.positionMs)),
      playing: state.playing,
      volume: state.volume,
      trackId: state.trackId,
      eternal: { enabled: state.eternal.enabled, jump },
    });
  }

  private suppress(fn: () => void): void {
    this.applying += 1;
    try {
      fn();
    } finally {
      this.applying -= 1;
    }
  }

  private computeState(): PlayerState {
    const engineState = this.engine.getState();
    if (this.active) {
      return {
        queue: engineState.queue,
        trackId: engineState.trackId ?? sessionTrackId(this.session),
        playing: engineState.playing,
        buffering: engineState.buffering,
        volume: engineState.volume,
        shuffle: engineState.shuffle,
        repeat: engineState.repeat,
        eternal: engineState.eternal,
        dj: engineState.dj,
        error: engineState.error,
      };
    }
    const candidate = toPlayerQueue(this.session.queue);
    const previous = this.state?.queue;
    return {
      queue: previous !== undefined && queueEqual(previous, candidate) ? previous : candidate,
      trackId: sessionTrackId(this.session),
      playing: this.session.playing,
      buffering: false,
      volume: this.session.volume,
      shuffle: this.session.shuffle,
      repeat: this.session.repeat,
      eternal: {
        enabled: this.session.eternal.enabled,
        status: "off",
        lastJump: this.session.eternal.jump ?? undefined,
      },
      dj: this.session.autoDj ? REMOTE_DJ : DJ_OFF,
      error: null,
    };
  }

  private refreshState(): void {
    this.state = this.computeState();
    for (const listener of this.listeners) listener(this.state);
    this.updateUi();
  }

  private updateUi(): void {
    const current = useConnectUi.getState();
    const next = {
      devices: this.devices,
      activeDeviceId: this.session.activeDeviceId ?? null,
      selfDeviceId: this.selfDeviceId,
      playing: this.state.playing,
      eternalEnabled: this.session.eternal.enabled,
    };
    if (
      current.devices !== next.devices ||
      current.activeDeviceId !== next.activeDeviceId ||
      current.selfDeviceId !== next.selfDeviceId ||
      current.playing !== next.playing ||
      current.eternalEnabled !== next.eternalEnabled
    ) {
      useConnectUi.setState(next);
    }
  }

  private handleEngineState(): void {
    if (this.disposed || this.applying > 0) return;
    const engineState = this.engine.getState();
    const signature = engineSignature(engineState);
    if (signature === this.engineSignatureValue) {
      if (!this.active) return;
      const { lastJump } = engineState.eternal;
      const jumped = lastJump !== undefined && lastJump !== this.state.eternal.lastJump;
      const mixChanged = engineState.dj !== this.state.dj;
      this.state = { ...this.state, eternal: engineState.eternal, dj: engineState.dj };
      if (mixChanged) for (const listener of this.listeners) listener(this.state);
      if (jumped) this.sendState(lastJump);
      return;
    }
    this.engineSignatureValue = signature;
    this.refreshState();
    if (!this.active) return;
    if (this.starting && engineState.playing && engineState.buffering) return;
    this.starting = false;
    if (engineState.error === PLAYBACK_BLOCKED) {
      this.transport.send({ t: "blocked" });
      return;
    }
    this.updatePublishTimer();
    this.sendState();
  }

  private updatePublishTimer(): void {
    const shouldRun = !this.disposed && this.active && this.engine.getState().playing;
    if (shouldRun) {
      if (this.publishTimer === null) {
        this.publishTimer = setInterval(() => {
          if (this.active && this.engine.getState().playing) this.sendState();
        }, PUBLISH_INTERVAL_MS);
      }
      return;
    }
    this.clearPublishTimer();
  }

  private clearPublishTimer(): void {
    if (this.publishTimer === null) return;
    clearInterval(this.publishTimer);
    this.publishTimer = null;
  }

  private handleWelcome(frame: Extract<ServerFrame, { t: "welcome" }>): void {
    if (this.disposed) return;
    this.applyWelcome(frame);
    const retry = this.retry;
    this.retry = null;
    retry?.();
  }

  private applyWelcome(frame: Extract<ServerFrame, { t: "welcome" }>): void {
    this.devices = frame.devices;
    if (frame.session !== null && frame.session !== undefined) this.sendPendingModes();
    const incoming =
      frame.session === null || frame.session === undefined ? null : this.withPendingModes(frame.session);
    if (incoming === null) {
      if (this.active) this.deactivateLocal();
      this.active = false;
      this.session = emptySession(Date.now() + this.transport.getClockOffset());
      this.refreshState();
      return;
    }
    const wasActive = this.active;
    this.session = incoming;
    if (incoming.activeDeviceId === this.selfDeviceId) {
      if (wasActive) {
        this.active = true;
        this.sendState();
        this.syncActiveEngine(incoming, true);
        this.engineSignatureValue = engineSignature(this.engine.getState());
        this.refreshState();
        this.updatePublishTimer();
        return;
      }
      this.active = true;
      this.session = { ...incoming, activeDeviceId: this.selfDeviceId };
      const position = extrapolatePosition(
        incoming,
        Date.now(),
        this.transport.getClockOffset(),
      );
      this.refreshState();
      this.startEngine(position, incoming.playing);
      return;
    }
    if (wasActive && (incoming.activeDeviceId ?? null) === null && this.engine.getState().playing) {
      this.reclaiming = this.transport.send({ t: "command", cmd: { c: "play" } });
      return;
    }
    if (wasActive) this.deactivateLocal();
    this.active = false;
    this.refreshState();
  }

  private changeMode(patch: ModePatch): void {
    this.pendingModes = { ...this.pendingModes, ...patch };
    this.pendingUntil = Number.POSITIVE_INFINITY;
    this.sendPendingModes();
    this.session = withModes({ ...this.session, version: this.session.version + 1 }, patch);
  }

  private sendPendingModes(): void {
    const { shuffle, repeat, eternalEnabled, autoDj } = this.pendingModes;
    if (Object.keys(this.pendingModes).length === 0) return;
    const frame = {
      t: "setMode" as const,
      ...(shuffle === undefined ? {} : { shuffle }),
      ...(repeat === undefined ? {} : { repeat }),
      ...(eternalEnabled === undefined ? {} : { eternal: { enabled: eternalEnabled } }),
      ...(autoDj === undefined ? {} : { autoDj }),
    };
    if (this.transport.send(frame)) this.pendingUntil = Date.now() + PENDING_MODE_MS;
  }

  // Unsent or unconfirmed mode changes win over the server until it reports them.
  private withPendingModes(session: Session): Session {
    if (Date.now() > this.pendingUntil) this.pendingModes = {};
    const pending = { ...this.pendingModes };
    if (pending.shuffle === session.shuffle) delete pending.shuffle;
    if (pending.repeat === session.repeat) delete pending.repeat;
    if (pending.eternalEnabled === session.eternal.enabled) delete pending.eternalEnabled;
    if (pending.autoDj === session.autoDj) delete pending.autoDj;
    this.pendingModes = pending;
    return withModes(session, pending);
  }

  private handleSession(session: Session): void {
    if (this.disposed) return;
    if (session.version < this.session.version) return;
    this.session = this.withPendingModes(session);
    const unclaimed = this.reclaiming && (session.activeDeviceId ?? null) === null;
    if (this.active && session.activeDeviceId !== this.selfDeviceId && !unclaimed) {
      this.deactivateLocal();
      return;
    }
    if (this.active) {
      this.syncActiveEngine(session, false);
    }
    this.refreshState();
  }

  private handleDevices(devices: OnlineDevice[]): void {
    if (this.disposed) return;
    this.devices = devices;
    this.updateUi();
  }

  private handleActivate(positionMs: number, play: boolean): void {
    if (this.disposed) return;
    this.active = true;
    this.session = { ...this.session, activeDeviceId: this.selfDeviceId };
    if (this.reclaiming) {
      this.reclaiming = false;
      this.refreshState();
      this.sendState();
      return;
    }
    this.startEngine(positionMs, play);
  }

  private handleDeactivate(): void {
    if (this.disposed) return;
    this.starting = false;
    this.reclaiming = false;
    this.active = false;
    this.clearPublishTimer();
    this.suppress(() => {
      this.engine.pause();
      this.engine.setQueue([], 0, null, false);
      this.engine.setActive(false);
      if (this.engine.getState().eternal.enabled) this.engine.setEternal(false);
      this.engine.dj.setEnabled(false);
    });
    this.engineSignatureValue = engineSignature(this.engine.getState());
    if (this.session.activeDeviceId === this.selfDeviceId) {
      this.session = { ...this.session, activeDeviceId: null };
    }
    this.refreshState();
  }

  private deactivateLocal(): void {
    this.handleDeactivate();
  }

  private handleConflict(session: Session): void {
    if (this.disposed) return;
    this.session = this.withPendingModes(session);
    const redo = this.redo;
    this.redo = null;
    if (redo !== null) {
      redo();
      this.redo = null;
      return;
    }
    if (this.active) this.syncActiveEngine(this.session, true);
    this.refreshState();
  }

  private handleCommand(cmd: TransportCommand): void {
    if (this.disposed || !this.active) return;
    switch (cmd.c) {
      case "play":
        this.engine.play();
        break;
      case "pause":
        this.engine.pause();
        break;
      case "next":
        this.engine.next();
        break;
      case "previous":
        this.engine.previous();
        this.sendState();
        break;
      case "seek":
        this.engine.seek(cmd.positionMs);
        this.sendState();
        break;
      case "setVolume":
        this.engine.setVolume(cmd.volume);
        break;
      case "mixNow":
        this.engine.dj.mixNow();
        break;
    }
  }

  private syncActiveEngine(session: Session, forceQueue: boolean): void {
    const engineState = this.engine.getState();
    this.suppress(() => {
      if (engineState.shuffle !== session.shuffle) this.engine.setShuffle(session.shuffle);
      if (engineState.repeat !== session.repeat) this.engine.setRepeat(session.repeat);
      if (engineState.eternal.enabled !== session.eternal.enabled) {
        this.engine.setEternal(session.eternal.enabled);
      }
      this.engine.dj.setEnabled(session.autoDj ?? false);
      if (forceQueue || !queueEqual(engineState.queue, toPlayerQueue(session.queue))) {
        this.engine.setQueue(
          session.queue.items,
          session.queue.index,
          session.queue.contextLabel ?? null,
          false,
        );
      }
    });
    this.engineSignatureValue = engineSignature(this.engine.getState());
  }

  private startEngine(positionMs: number, play: boolean): void {
    const { queue, volume, shuffle, repeat, eternal, autoDj } = this.session;
    this.starting = play && queue.items.length > 0;
    this.suppress(() => {
      this.engine.setActive(true);
      this.engine.setVolume(volume);
      this.engine.setShuffle(shuffle);
      this.engine.setRepeat(repeat);
      this.engine.load(toPlayerQueue(queue), positionMs, play);
      this.engine.setEternal(eternal.enabled);
      this.engine.dj.setEnabled(autoDj ?? false);
    });
    this.engineSignatureValue = engineSignature(this.engine.getState());
    this.refreshState();
    this.updatePublishTimer();
    if (!this.starting) this.sendState();
  }
}

export function createSessionController(options?: SessionControllerOptions): SessionController {
  return new SessionController(options);
}
