use mukke_api::Id;
use rune::{El, col};

use super::{Page, discover};
use crate::cards::section_title;
use crate::icons::Icon;
use crate::now_playing::{Keyed, Load, fetch_similar};
use crate::shell::{Frame, not_found, page_header};
use crate::state::{Route, State};
use crate::theme::Palette;
use crate::tracks::TrackList;
use crate::widgets::{centered_spinner, empty_state};

pub fn load(s: &mut State, id: Id) {
    s.pages.similar = Keyed::default();
    s.pages.similar.begin(id);
    fetch_similar(s.link(), id, |s| &mut s.pages.similar);
    if !s.is_guest() {
        discover::load(s, Some(id));
    }
}

pub fn view(s: &State, p: &Palette, id: Id, frame: Frame) -> Page {
    let Some(track) = s.library.track(id) else {
        let missing = not_found(p, "Song not found", Route::Tracks, "Back to tracks");
        return Page::plain(p, "", vec![missing]);
    };
    let title = format!("Like {}", track.title);
    let header = page_header(p, &title, Some(s.library.artist_names(track)), Vec::new());
    let mut sections = col().w_full().gap(32.0).child(section(
        p,
        "In your library",
        Vec::new(),
        library_songs(s, p, &track.title, frame),
    ));
    if !s.is_guest() {
        sections = sections.child(section(
            p,
            "New songs",
            vec![discover::find_more(s, p)],
            discover::list(s, p, "No new song really sounds like this one."),
        ));
    }
    Page::plain(p, &title, vec![header, sections])
}

fn section(p: &Palette, title: &str, tools: Vec<El>, content: El) -> El {
    col()
        .w_full()
        .gap(8.0)
        .child(section_title(p, title, tools))
        .child(content)
}

fn library_songs(s: &State, p: &Palette, title: &str, frame: Frame) -> El {
    let message =
        |title, description| empty_state(p, Some(Icon::AudioLines), title, description, None);
    match s.pages.similar.load() {
        Some(Load::Ready(ids)) if !ids.is_empty() => TrackList::new(
            "similar-tracks",
            ids.to_vec(),
            &format!("Similar to {title}"),
            *p,
            frame.width,
        )
        .view(s),
        Some(Load::Ready(_)) => message(
            "Nothing close enough",
            "No song in your library really sounds like this one.",
        ),
        Some(Load::Failed) => message(
            "Couldn't load similar songs",
            "Try again when the connection is back.",
        ),
        Some(Load::Loading) | None => centered_spinner(p),
    }
}
