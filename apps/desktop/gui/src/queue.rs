use std::borrow::Cow;
use std::rc::Rc;

use mukke_api::Id;
use mukke_api::realtime::QueueOp;
use mukke_desktop_core::protocol::Control;
use rune::{DragPayload, El, GrowthSpec, PayloadHover, ScrollSpec, Tx, col, el, row, text};

use crate::format::{count, time};
use crate::icons::Icon;
use crate::menu::{Entry, with_menu};
use crate::now_playing::panel_title;
use crate::state::State;
use crate::theme::{self, Palette, RADIUS, ROW, tabular};
use crate::tracks::{DraggedItem, current_entries, track_entries};
use crate::widgets::{Button, Size, Variant, cover, empty_state, icon_button};

const HEADER: f32 = 44.0;

#[derive(Clone, Copy)]
enum Line {
    Header(&'static str),
    Item(usize),
}

fn remove(s: &State, item: Id) {
    s.control(Control::Queue(QueueOp::RemoveFromQueue {
        item_ids: vec![item],
    }));
}

pub fn clear(s: &State) {
    s.control(Control::Queue(QueueOp::RemoveFromQueue {
        item_ids: s.queue.items.iter().map(|item| item.id).collect(),
    }));
}

pub fn view(s: &State, p: &Palette, width: f32, height: f32) -> El {
    let items = &s.queue.items;
    let current = usize::try_from(s.queue.index).unwrap_or(0);
    let header = row()
        .w_full()
        .px(16.0)
        .pt(4.0)
        .pb(12.0)
        .gap(8.0)
        .items_center()
        .child(panel_title(p, "Queue", count(items.len(), "track")))
        .child(
            Button::new("Clear")
                .variant(Variant::Outline)
                .size(Size::Small)
                .enabled(!items.is_empty())
                .build(p, "queue-clear")
                .on_press(|s: &mut State| clear(s)),
        );
    let element = col().size(width, height).child(header);
    if items.is_empty() {
        return element.child(el().w_full().grow(1.0).center().child(empty_state(
            p,
            Some(Icon::ListMusic),
            "Queue is empty",
            "Play an album, playlist or track to fill the queue.",
            None,
        )));
    }
    let mut lines = Vec::with_capacity(items.len() + 2);
    if current + 1 < items.len() {
        lines.push(Line::Header("Next up"));
        lines.extend((current + 1..items.len()).map(Line::Item));
    }
    if current > 0 {
        lines.push(Line::Header("Rest"));
        lines.extend((0..current).map(Line::Item));
    }
    let element = element.children(playing(s, p, current));
    if lines.is_empty() {
        return element.child(
            row().w_full().py(16.0).justify_center().child(
                text("Nothing up next")
                    .font(theme::SMALL)
                    .color(p.muted_foreground),
            ),
        );
    }
    let lines: Rc<[Line]> = lines.into();
    let (keys, heights) = (Rc::clone(&lines), Rc::clone(&lines));
    let palette = *p;
    let list = col()
        .key("queue-list")
        .role("list")
        .focus_group()
        .w_full()
        .growth(GrowthSpec::default())
        .virtual_rows(
            lines.len(),
            ROW,
            move |s: &State, index| -> Cow<'_, str> {
                match keys.get(index) {
                    Some(Line::Header(label)) => (*label).into(),
                    Some(Line::Item(item)) => s
                        .queue
                        .items
                        .get(*item)
                        .map_or_else(String::new, |item| item.id.to_string())
                        .into(),
                    None => "".into(),
                }
            },
            move |s: &State, index| match lines.get(index) {
                Some(Line::Header(label)) => row().h(HEADER).px(16.0).pb(6.0).items_end().child(
                    text(*label)
                        .font(theme::SMALL_STRONG)
                        .color(palette.muted_foreground),
                ),
                Some(Line::Item(item)) => queue_row(s, &palette, *item),
                None => el(),
            },
        )
        .virtual_row_heights(move |_: &State, index| match heights.get(index) {
            Some(Line::Header(_)) => HEADER,
            _ => ROW,
        });
    element.child(
        col()
            .key("queue-view")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .child(list),
    )
}

fn playing(s: &State, p: &Palette, index: usize) -> Option<El> {
    let item = s.queue.items.get(index)?;
    let track = s.library.track(item.track_id)?;
    let label = match &s.queue.context_label {
        Some(label) => format!("Playing from {label}"),
        None => "Now playing".to_owned(),
    };
    let id = item.id;
    Some(with_menu(
        col()
            .mx(8.0)
            .mb(4.0)
            .padding(12.0)
            .gap(8.0)
            .radius(12.0)
            .fill(p.wash(0.08))
            .child(
                text(label)
                    .font(theme::SMALL_STRONG)
                    .color(p.muted_foreground)
                    .truncate(),
            )
            .child(
                row()
                    .gap(10.0)
                    .items_center()
                    .child(cover(
                        s,
                        p,
                        s.library.track_artwork(track),
                        &track.title,
                        48.0,
                    ))
                    .child(names(s, p, &track.title, &s.library.artist_names(track)))
                    .child(remove_button(p, id)),
            ),
        move |s| {
            let mut entries = current_entries(s);
            entries.push(remove_entry(id));
            entries
        },
    ))
}

fn names(_: &State, p: &Palette, title: &str, artists: &str) -> El {
    col()
        .grow(1.0)
        .shrink()
        .child(
            text(title)
                .font(theme::BODY_MEDIUM)
                .color(p.foreground)
                .truncate(),
        )
        .child(
            text(artists)
                .font(theme::SMALL)
                .color(p.muted_foreground)
                .truncate(),
        )
}

fn remove_button(p: &Palette, item: Id) -> El {
    icon_button(
        p,
        format!("queue-remove-{item}"),
        Icon::Close.draw(16.0).color(p.muted_foreground),
        "Remove from queue",
        Variant::Ghost,
    )
    .on_press(move |s: &mut State| remove(s, item))
}

fn queue_row(s: &State, p: &Palette, index: usize) -> El {
    let Some(item) = s.queue.items.get(index) else {
        return el().h(ROW);
    };
    let Some(track) = s.library.track(item.track_id) else {
        return el().h(ROW);
    };
    let (id, track_id) = (item.id, item.track_id);
    let target = s.pages.sort_target == Some(id);
    let jump = move |s: &mut State| {
        let index = i64::try_from(index).unwrap_or(0);
        s.control(Control::Queue(QueueOp::Jump { index }));
    };
    let line = row()
        .key(format!("queue-{id}"))
        .role("row")
        .label(track.title.clone())
        .focusable(true)
        .press_on_return()
        .h(ROW)
        .mx(8.0)
        .px(8.0)
        .gap(12.0)
        .items_center()
        .radius(RADIUS)
        .fill(p.wash(if target { 0.16 } else { 0.0 }))
        .hover_fill(p.hover())
        .focus_ring(2.0, -2.0, p.tint)
        .child(cover(
            s,
            p,
            s.library.track_artwork(track),
            &track.title,
            40.0,
        ))
        .child(names(s, p, &track.title, &s.library.artist_names(track)))
        .child(
            text(time(track.duration_ms))
                .font(tabular(theme::SMALL))
                .color(p.muted_foreground),
        )
        .child(remove_button(p, id))
        .on_press(jump)
        .draggable(move |_: &State| {
            Some(DragPayload::new(DraggedItem {
                list: None,
                item: id,
            }))
        })
        .drag_preview_label(track.title.clone())
        .on_payload_hover(move |s: &mut State, hover: &PayloadHover, _: &mut Tx| {
            s.pages.hover_sort(id, hover);
        })
        .on_payload_drop_as(move |s: &mut State, dragged: &DraggedItem, _, _: &mut Tx| {
            s.pages.sort_target = None;
            if dragged.list.is_none() {
                s.control(Control::Queue(QueueOp::MoveQueueItem {
                    item_id: dragged.item,
                    to_index: i64::try_from(index).unwrap_or(0),
                }));
            }
        });
    with_menu(line, move |s| {
        let mut entries = track_entries(s, vec![track_id], move |s, _| jump(s));
        entries.push(Entry::Separator);
        entries.push(Entry::new(Icon::ArrowUp, "Move up", move |s, _| {
            shift(s, id, index.saturating_sub(1));
        }));
        entries.push(Entry::new(Icon::ArrowDown, "Move down", move |s, _| {
            shift(s, id, index + 1);
        }));
        entries.push(remove_entry(id));
        entries
    })
}

fn shift(s: &State, item: Id, index: usize) {
    if index < s.queue.items.len() {
        s.control(Control::Queue(QueueOp::MoveQueueItem {
            item_id: item,
            to_index: i64::try_from(index).unwrap_or(0),
        }));
    }
}

pub fn shift_current(s: &State, up: bool) {
    let index = usize::try_from(s.queue.index).unwrap_or(0);
    let target = if up {
        index.checked_sub(1)
    } else {
        Some(index + 1)
    };
    if let Some((item, target)) = s.queue.items.get(index).zip(target) {
        shift(s, item.id, target);
    }
}

fn remove_entry(item: Id) -> Entry {
    Entry::new(Icon::Close, "Remove from queue", move |s, _| {
        remove(s, item);
    })
}
