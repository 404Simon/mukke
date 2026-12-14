use std::collections::HashSet;

use mukke_api::Id;
use mukke_api::realtime::{EnqueueMode, Queue, QueueItem, QueueOp};

pub const MAX_QUEUE: usize = 10_000;

pub fn current_item_id(queue: &Queue) -> Option<Id> {
    usize::try_from(queue.index)
        .ok()
        .and_then(|index| queue.items.get(index))
        .map(|item| item.id)
}

fn clamp_index(index: i64, len: usize) -> i64 {
    if len == 0 {
        0
    } else {
        let max = i64::try_from(len - 1).unwrap_or(i64::MAX);
        index.clamp(0, max)
    }
}

fn to_i64(value: usize) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

fn find_item(items: &[QueueItem], id: Id) -> Option<usize> {
    items.iter().position(|item| item.id == id)
}

fn shuffle_in_place(items: &mut [QueueItem]) {
    for i in (1..items.len()).rev() {
        let mut bytes = [0u8; 8];
        let _ = getrandom::fill(&mut bytes);
        let range = u64::try_from(i + 1).unwrap_or(u64::MAX);
        let j = usize::try_from(u64::from_le_bytes(bytes) % range).unwrap_or(0);
        items.swap(i, j);
    }
}

fn new_items(track_ids: impl IntoIterator<Item = Id>, limit: usize) -> Vec<QueueItem> {
    track_ids
        .into_iter()
        .take(limit)
        .map(|track_id| QueueItem {
            id: Id::new(),
            track_id,
        })
        .collect()
}

pub fn apply_op(
    queue: &mut Queue,
    original: &mut Option<Vec<QueueItem>>,
    op: QueueOp,
    shuffle: bool,
) {
    match op {
        QueueOp::PlayQueue {
            track_ids,
            index,
            context_label,
        } => {
            let mut items = new_items(track_ids, MAX_QUEUE);
            let mut next_index = clamp_index(index, items.len());
            if shuffle {
                let current = usize::try_from(next_index)
                    .ok()
                    .and_then(|value| items.get(value))
                    .map(|item| item.id);
                *original = Some(items.clone());
                shuffle_in_place(&mut items);
                if let Some(id) = current
                    && let Some(position) = find_item(&items, id)
                {
                    next_index = to_i64(position);
                }
            } else {
                *original = None;
            }
            queue.items = items;
            queue.index = next_index;
            queue.context_label = context_label;
        }
        QueueOp::Enqueue { track_ids, mode } => {
            let room = MAX_QUEUE.saturating_sub(queue.items.len());
            let added = new_items(track_ids, room);
            if added.is_empty() {
                return;
            }
            match mode {
                EnqueueMode::Next => {
                    if queue.items.is_empty() {
                        if let Some(order) = original {
                            order.extend(added.iter().cloned());
                        }
                        queue.items = added;
                        queue.index = 0;
                    } else {
                        let current = current_item_id(queue);
                        let index = usize::try_from(clamp_index(queue.index, queue.items.len()))
                            .unwrap_or(0);
                        let insert_at = (index + 1).min(queue.items.len());
                        queue.items.splice(insert_at..insert_at, added.clone());
                        if let Some(order) = original {
                            let at = current
                                .and_then(|id| find_item(order, id))
                                .map_or(order.len(), |position| position + 1);
                            order.splice(at..at, added);
                        }
                    }
                }
                EnqueueMode::Last => {
                    let was_empty = queue.items.is_empty();
                    queue.items.extend(added.iter().cloned());
                    if was_empty {
                        queue.index = 0;
                    }
                    if let Some(order) = original {
                        order.extend(added);
                    }
                }
            }
        }
        QueueOp::RemoveFromQueue { item_ids } => {
            let removed: HashSet<Id> = item_ids.into_iter().collect();
            let current = current_item_id(queue);
            queue.items.retain(|item| !removed.contains(&item.id));
            if let Some(order) = original {
                order.retain(|item| !removed.contains(&item.id));
            }
            queue.index = current
                .and_then(|id| find_item(&queue.items, id))
                .map_or_else(|| clamp_index(queue.index, queue.items.len()), to_i64);
        }
        QueueOp::MoveQueueItem { item_id, to_index } => {
            let Some(from) = find_item(&queue.items, item_id) else {
                return;
            };
            let current = current_item_id(queue);
            let item = queue.items.remove(from);
            let target = usize::try_from(to_index.max(0))
                .unwrap_or(0)
                .min(queue.items.len());
            queue.items.insert(target, item.clone());
            if let Some(order) = original
                && let Some(order_from) = find_item(order, item_id)
            {
                let moved = order.remove(order_from);
                let order_target = usize::try_from(to_index.max(0))
                    .unwrap_or(0)
                    .min(order.len());
                order.insert(order_target, moved);
            }
            if let Some(id) = current
                && let Some(position) = find_item(&queue.items, id)
            {
                queue.index = to_i64(position);
            }
        }
        QueueOp::Jump { index } => {
            queue.index = clamp_index(index, queue.items.len());
        }
        QueueOp::Clear => {
            queue.items.clear();
            queue.index = 0;
            queue.context_label = None;
            if original.is_some() {
                *original = Some(Vec::new());
            }
        }
    }
}

pub fn enable_shuffle(queue: &mut Queue, original: &mut Option<Vec<QueueItem>>) {
    let current = current_item_id(queue);
    *original = Some(queue.items.clone());
    if queue.items.is_empty() {
        queue.index = 0;
        return;
    }
    shuffle_in_place(&mut queue.items);
    queue.index = current
        .and_then(|id| find_item(&queue.items, id))
        .map_or(0, to_i64);
}

pub fn disable_shuffle(queue: &mut Queue, original: &mut Option<Vec<QueueItem>>) {
    let current = current_item_id(queue);
    let Some(mut items) = original.take() else {
        return;
    };
    let index = current
        .and_then(|id| find_item(&items, id))
        .map_or_else(|| clamp_index(queue.index, items.len()), to_i64);
    if items.is_empty() {
        items = Vec::new();
    }
    queue.items = items;
    queue.index = index;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn queue(track_ids: &[Id], index: i64) -> Queue {
        Queue {
            items: track_ids
                .iter()
                .map(|track_id| QueueItem {
                    id: Id::new(),
                    track_id: *track_id,
                })
                .collect(),
            index,
            context_label: None,
        }
    }

    #[test]
    fn play_queue_caps_at_max() {
        let mut queue = Queue {
            items: Vec::new(),
            index: 0,
            context_label: None,
        };
        let mut original = None;
        let ids: Vec<Id> = (0..MAX_QUEUE + 5).map(|_| Id::new()).collect();
        apply_op(
            &mut queue,
            &mut original,
            QueueOp::PlayQueue {
                track_ids: ids,
                index: 20,
                context_label: Some("ctx".to_owned()),
            },
            false,
        );
        assert_eq!(queue.items.len(), MAX_QUEUE);
        assert_eq!(queue.index, 20);
        assert_eq!(queue.context_label.as_deref(), Some("ctx"));
    }

    #[test]
    fn enqueue_next_and_last() {
        let tracks: Vec<Id> = (0..3).map(|_| Id::new()).collect();
        let extra = [Id::new(), Id::new()];
        let mut queue = queue(&tracks, 1);
        let mut original = None;
        apply_op(
            &mut queue,
            &mut original,
            QueueOp::Enqueue {
                track_ids: vec![extra[0]],
                mode: EnqueueMode::Next,
            },
            false,
        );
        assert_eq!(queue.items[2].track_id, extra[0]);
        assert_eq!(queue.index, 1);
        apply_op(
            &mut queue,
            &mut original,
            QueueOp::Enqueue {
                track_ids: vec![extra[1]],
                mode: EnqueueMode::Last,
            },
            false,
        );
        assert_eq!(queue.items.last().map(|item| item.track_id), Some(extra[1]));
    }

    #[test]
    fn move_keeps_current_item_current() {
        let tracks: Vec<Id> = (0..4).map(|_| Id::new()).collect();
        let mut queue = queue(&tracks, 1);
        let current = queue.items[1].id;
        let moved = queue.items[0].id;
        let mut original = None;
        apply_op(
            &mut queue,
            &mut original,
            QueueOp::MoveQueueItem {
                item_id: moved,
                to_index: 3,
            },
            false,
        );
        assert_eq!(
            queue.items[usize::try_from(queue.index).expect("index")].id,
            current
        );
        assert_eq!(queue.items[3].id, moved);
    }

    #[test]
    fn shuffle_restores_original_order_and_current_item() {
        let tracks: Vec<Id> = (0..20).map(|_| Id::new()).collect();
        let mut queue = queue(&tracks, 7);
        let original_ids: Vec<Id> = queue.items.iter().map(|item| item.id).collect();
        let current = queue.items[7].id;
        let mut original = None;
        enable_shuffle(&mut queue, &mut original);
        assert_eq!(
            queue.items[usize::try_from(queue.index).expect("index")].id,
            current
        );
        let mut shuffled: Vec<Id> = queue.items.iter().map(|item| item.id).collect();
        shuffled.sort_unstable();
        let mut expected = original_ids.clone();
        expected.sort_unstable();
        assert_eq!(shuffled, expected);
        disable_shuffle(&mut queue, &mut original);
        assert_eq!(
            queue.items.iter().map(|item| item.id).collect::<Vec<_>>(),
            original_ids
        );
        assert_eq!(
            queue.items[usize::try_from(queue.index).expect("index")].id,
            current
        );
    }

    #[test]
    fn queue_edits_while_shuffled_update_original() {
        let tracks: Vec<Id> = (0..6).map(|_| Id::new()).collect();
        let mut queue = queue(&tracks, 2);
        let mut original = None;
        enable_shuffle(&mut queue, &mut original);
        let new_track = Id::new();
        apply_op(
            &mut queue,
            &mut original,
            QueueOp::Enqueue {
                track_ids: vec![new_track],
                mode: EnqueueMode::Next,
            },
            true,
        );
        let removed = queue.items[0].id;
        apply_op(
            &mut queue,
            &mut original,
            QueueOp::RemoveFromQueue {
                item_ids: vec![removed],
            },
            true,
        );
        let original_items = original.clone().expect("original order");
        assert!(original_items.iter().any(|item| item.track_id == new_track));
        assert!(original_items.iter().all(|item| item.id != removed));
        let current = current_item_id(&queue);
        disable_shuffle(&mut queue, &mut original);
        assert_eq!(current_item_id(&queue), current);
    }

    #[test]
    fn jump_and_clear() {
        let tracks: Vec<Id> = (0..3).map(|_| Id::new()).collect();
        let mut queue = queue(&tracks, 0);
        let mut original = None;
        apply_op(&mut queue, &mut original, QueueOp::Jump { index: 2 }, false);
        assert_eq!(queue.index, 2);
        apply_op(&mut queue, &mut original, QueueOp::Clear, false);
        assert!(queue.items.is_empty());
        assert_eq!(queue.index, 0);
        assert_eq!(queue.context_label, None);
    }
}
