use mukke_api::Id;
use mukke_api::entities::LikeKind;
use rune::{El, col};

use super::Page;
use super::album::{play_buttons, radio_button};
use super::collection::{cover_size, detail, dot, header, title};
use crate::cards::{Item, section_title, shelf};
use crate::format::count;
use crate::menu::with_menu;
use crate::shell::{Frame, not_found};
use crate::state::{Route, State};
use crate::theme::Palette;
use crate::tracks::{TrackList, like_button};
use crate::widgets::cover;

pub fn view(s: &State, base: &Palette, id: Id, frame: Frame) -> Page {
    let Some(artist) = s.library.artist(id) else {
        let missing = not_found(base, "Artist not found", Route::Artists, "Back to artists");
        return Page::plain(base, "", vec![missing]);
    };
    let artwork = s.library.artist_artwork(artist);
    let p = Palette::inked(base.dark, s.tone(artwork, &artist.name));
    let albums = s.library.artist_albums(id);
    let ids = s.library.artist_tracks(id).to_vec();
    let is_short = |album: &Id| {
        s.library
            .album(*album)
            .and_then(|album| album.release_type.as_deref())
            .is_some_and(|kind| matches!(kind, "single" | "ep"))
    };
    let (short, full): (Vec<Id>, Vec<Id>) = albums.iter().copied().partition(is_short);
    let items = |albums: Vec<Id>| albums.into_iter().map(Item::Album).collect();
    let mut meta = Vec::new();
    if !albums.is_empty() {
        meta.extend([detail(&p, count(albums.len(), "album")), dot(&p)]);
    }
    meta.push(detail(&p, count(ids.len(), "track")));
    let mut actions: Vec<El> = play_buttons(&p, &ids, &artist.name).into();
    if !s.is_guest() {
        let liked = s.library.is_liked(LikeKind::Artist, id);
        actions.push(like_button(&p, "artist-like", LikeKind::Artist, id, liked));
    }
    actions.extend(radio_button(s, &p, &ids, &artist.name));
    let mut sections = col()
        .w_full()
        .gap(32.0)
        .child(shelf(s, &p, "artist-albums", "Albums", items(full), None))
        .child(shelf(
            s,
            &p,
            "artist-singles",
            "Singles and EPs",
            items(short),
            None,
        ))
        .child(shelf(
            s,
            &p,
            "artist-appears",
            "Appears on",
            items(s.library.appears_on(id)),
            None,
        ));
    if !ids.is_empty() {
        let list = TrackList::new("artist-tracks", ids, &artist.name, p, frame.width);
        sections = sections.child(
            col()
                .w_full()
                .gap(8.0)
                .child(section_title(&p, "Tracks", Vec::new()))
                .child(list.view(s)),
        );
    }
    let size = cover_size(frame.width);
    Page::tinted(
        p,
        &artist.name,
        vec![
            with_menu(
                header(
                    &p,
                    frame.width,
                    cover(s, &p, artwork, &artist.name, size),
                    true,
                    title(&p, &artist.name, frame.width),
                    meta,
                    actions,
                ),
                move |s| Item::Artist(id).entries(s),
            ),
            sections,
        ],
    )
}
