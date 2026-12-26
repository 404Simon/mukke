import { api, unwrap } from "../../api/client";
import { player } from "../../audio";
import { fetchRadio } from "../library/similar";

const LONGEST_ORDER = 200;
const RADIO_SEEDS = 5;
const RADIO_CHOICES = 12;

export async function orderForMixing(current: string, trackIds: readonly string[]): Promise<string[]> {
  const ordered = await unwrap(
    api.POST("/api/v1/mix/order", { body: { trackIds: [current, ...trackIds.slice(0, LONGEST_ORDER - 1)] } }),
  );
  return [...ordered.trackIds.slice(1), ...trackIds.slice(LONGEST_ORDER - 1)];
}

export async function reorderQueue(): Promise<void> {
  const { queue } = player.getState();
  const current = queue.items[queue.index];
  const upcoming = queue.items.slice(queue.index + 1);
  if (current === undefined || upcoming.length < 2) return;
  const ordered = await orderForMixing(
    current.trackId,
    upcoming.map((item) => item.trackId),
  );
  if (player.getState().queue !== queue) return;
  player.enqueue(ordered, "next");
  player.removeFromQueue(upcoming.map((item) => item.id));
}

export async function pickAnother(): Promise<boolean> {
  const { queue, dj } = player.getState();
  const current = queue.items[queue.index];
  const upcoming = queue.items.slice(queue.index + 1);
  const rejected = upcoming.find((item) => item.trackId === dj.to);
  if (rejected !== undefined && upcoming.length > 1) {
    player.moveQueueItem(rejected.id, queue.items.length - 1);
    return true;
  }
  if (current === undefined) return false;
  const queued = queue.items.map((item) => item.trackId);
  const found = await fetchRadio(queued.slice(0, queue.index + 1).slice(-RADIO_SEEDS), queued, RADIO_CHOICES);
  const [best] = found.length === 0 ? [] : await orderForMixing(current.trackId, found);
  if (best === undefined) return false;
  player.enqueue([best], "next");
  return true;
}
