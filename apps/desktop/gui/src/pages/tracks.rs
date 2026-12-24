use mukke_api::Id;
use mukke_api::realtime::EnqueueMode;
use mukke_desktop_core::library::TrackSort;
use rune::{El, Tx, el, row, text};

use super::Page;
use super::grids::sort_select;
use crate::format::count;
use crate::icons::Icon;
use crate::shell::{Frame, page_header};
use crate::state::State;
use crate::theme::{self, ICON, Palette, tabular};
use crate::tracks::{TrackList, enqueue, sort_header};
use crate::widgets::{Button, Size, Variant, empty_state, icon_button, shadow};

const SHOWS_COLUMNS: f32 = 1024.0;
const SORTS: [(TrackSort, &str); 5] = [
    (TrackSort::Title, "Title"),
    (TrackSort::Artist, "Artist"),
    (TrackSort::Album, "Album"),
    (TrackSort::Added, "Date added"),
    (TrackSort::Duration, "Duration"),
];

pub fn selection_bar(p: &Palette, selected: usize, tools: Vec<El>) -> El {
    row()
        .w_full()
        .mt(16.0)
        .justify_center()
        .sticky_bottom(16.0)
        .child(
            row()
                .padding(6.0)
                .pl(16.0)
                .gap(4.0)
                .items_center()
                .radius(24.0)
                .fill(p.popover)
                .border(1.0, p.wash(0.15))
                .box_shadow(shadow(p.dark, true))
                .child(
                    text(format!("{selected} selected"))
                        .font(tabular(theme::SMALL_STRONG))
                        .color(p.foreground)
                        .mr(8.0),
                )
                .children(tools)
                .child(
                    icon_button(
                        p,
                        "clear-selection",
                        Icon::Close.draw(ICON).color(p.foreground),
                        "Clear selection",
                        Variant::Ghost,
                    )
                    .on_press(|s: &mut State| s.pages.clear_selection()),
                ),
        )
}

pub fn view(s: &State, p: &Palette, frame: Frame) -> Page {
    let ids = s.library.sort_tracks(
        &s.library.all_tracks(),
        s.pages.track_sort,
        s.pages.track_descending,
    );
    let shuffled = ids.clone();
    let shuffle = Button::new("Shuffle all")
        .icon(Icon::Shuffle)
        .enabled(!ids.is_empty())
        .build(p, "shuffle-all")
        .on_press(move |s: &mut State| s.shuffle(shuffled.clone(), "All tracks"));
    let mut tools = vec![shuffle];
    if frame.width < SHOWS_COLUMNS {
        let sort = s.pages.track_sort;
        tools.push(sort_select(p, "tracks-sort", &SORTS, sort, |s, sort| {
            s.pages.track_sort = sort;
        }));
    }
    let header = page_header(p, "Tracks", Some(count(ids.len(), "track")), tools);
    if ids.is_empty() {
        let state = empty_state(
            p,
            Some(Icon::Music),
            "No tracks yet",
            "Tracks appear here once music has been scanned or downloaded.",
            None,
        );
        return Page::plain(p, "Tracks", vec![header, state]);
    }
    let list = TrackList {
        selectable: true,
        ..TrackList::new("tracks-list", ids, "All tracks", *p, frame.width)
    };
    let chosen: Vec<Id> = s
        .pages
        .selected(&list.items)
        .into_iter()
        .map(|index| list.ids[index])
        .collect();
    let bar = if chosen.is_empty() {
        el().hidden(true)
    } else {
        selection_bar(p, chosen.len(), selection_tools(p, &chosen))
    };
    let head = sort_header(&list, s.pages.track_sort, s.pages.track_descending);
    Page::plain(p, "Tracks", vec![header, head, list.view(s), bar])
}

fn selection_tools(p: &Palette, ids: &[Id]) -> Vec<El> {
    let (play, next, last) = (ids.to_vec(), ids.to_vec(), ids.to_vec());
    let small = |label: &str| Button::new(label).size(Size::Small);
    vec![
        small("Play")
            .icon(Icon::Play)
            .filled()
            .build(p, "selection-play")
            .on_press(move |s: &mut State| s.play(play.clone(), 0, "Selected tracks")),
        small("Play next")
            .variant(Variant::Ghost)
            .build(p, "selection-next")
            .on_press(move |s: &mut State, tx: &mut Tx| {
                enqueue(s, next.clone(), EnqueueMode::Next, tx);
            }),
        small("Queue")
            .variant(Variant::Ghost)
            .build(p, "selection-queue")
            .on_press(move |s: &mut State, tx: &mut Tx| {
                enqueue(s, last.clone(), EnqueueMode::Last, tx);
            }),
    ]
}
