import { LocalController } from "./local-controller";
import type { PlayerController } from "./types";

let active: PlayerController = new LocalController();

export const player: PlayerController = {
  getState: () => active.getState(),
  subscribe: (listener) => active.subscribe(listener),
  position: () => active.position(),
  playQueue: (trackIds, index, contextLabel) => active.playQueue(trackIds, index, contextLabel),
  enqueue: (trackIds, mode) => active.enqueue(trackIds, mode),
  removeFromQueue: (itemIds) => active.removeFromQueue(itemIds),
  moveQueueItem: (itemId, toIndex) => active.moveQueueItem(itemId, toIndex),
  jump: (index) => active.jump(index),
  play: () => active.play(),
  pause: () => active.pause(),
  toggle: () => active.toggle(),
  next: () => active.next(),
  previous: () => active.previous(),
  seek: (positionMs) => active.seek(positionMs),
  setVolume: (volume) => active.setVolume(volume),
  setShuffle: (on) => active.setShuffle(on),
  setRepeat: (mode) => active.setRepeat(mode),
  setEternal: (on) => active.setEternal(on),
};

export function setController(controller: PlayerController): void {
  active = controller;
}
