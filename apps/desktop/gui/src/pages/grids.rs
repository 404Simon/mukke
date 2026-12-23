use mukke_api::Id;
use mukke_api::entities::LikeKind;
use mukke_desktop_core::library::{AlbumSort, ArtistSort};
use mukke_desktop_core::protocol::Pin;
use mukke_desktop_core::text::{fold, tokenize};
use rune::{El, TextEdit, Tx, el, row};

use super::album::{download_button, play_buttons};
use super::{LikedTab, Page};
use crate::cards::{Item, grid};
use crate::dialogs::Dialog;
use crate::format::count;
use crate::icons::Icon;
use crate::menu::{Anchor, Entry, Menu};
use crate::shell::{Frame, page_header};
use crate::state::State;
use crate::theme::{CONTROL, GUTTER, Palette};
use crate::tracks::TrackList;
use crate::widgets::{Button, empty_state, field, pill, search_field, select};

const ALBUM_SORTS: [(AlbumSort, &str); 4] = [
    (AlbumSort::Title, "Title"),
    (AlbumSort::Artist, "Artist"),
    (AlbumSort::Year, "Year"),
    (AlbumSort::Added, "Date added"),
];

const ARTIST_SORTS: [(ArtistSort, &str); 2] = [
    (ArtistSort::Name, "Name"),
    (ArtistSort::Tracks, "Track count"),
];

fn filter_field(
    p: &Palette,
    edit: &TextEdit,
    key: &str,
    lens: fn(&mut State) -> &mut TextEdit,
) -> El {
    el().w(224.0).child(search_field(
        p,
        field(p, edit, key, "Filter").on_edit(lens),
        CONTROL,
    ))
}

fn sort_select<T: Copy + PartialEq + 'static>(
    p: &Palette,
    key: &'static str,
    options: &'static [(T, &'static str)],
    chosen: T,
    apply: fn(&mut State, T),
) -> El {
    let value = options
        .iter()
        .find(|(option, _)| *option == chosen)
        .map_or("", |(_, label)| label);
    select(p, key, "Sort", value).on_press(move |s: &mut State| {
        let entries = options
            .iter()
            .map(|(option, label)| {
                let option = *option;
                Entry::choice(*label, option == chosen, move |s, _| apply(s, option))
            })
            .collect();
        s.menu = Some(Menu::new(Anchor::Below(key.to_owned()), entries));
    })
}

fn no_match(p: &Palette, title: &str, query: &str) -> El {
    empty_state(
        p,
        Some(Icon::SearchEmpty),
        title,
        &format!("Nothing matches “{query}”."),
        None,
    )
}

pub fn albums(s: &State, p: &Palette, frame: Frame) -> Page {
    let query = s.pages.album_filter.text.trim();
    let tokens = tokenize(query);
    let items: Vec<Item> = s
        .library
        .sorted_albums(s.pages.album_sort)
        .into_iter()
        .filter(|id| {
            tokens.is_empty()
                || s.library.album(*id).is_some_and(|album| {
                    let artist = s.library.artist_name(album.artist_id);
                    let text = fold(&format!("{} {artist}", album.title));
                    tokens.iter().all(|token| text.contains(token))
                })
        })
        .map(Item::Album)
        .collect();
    let tools = vec![
        filter_field(p, &s.pages.album_filter, "albums-filter", |s| {
            &mut s.pages.album_filter
        }),
        sort_select(
            p,
            "albums-sort",
            &ALBUM_SORTS,
            s.pages.album_sort,
            |s, sort| {
                s.pages.album_sort = sort;
            },
        ),
    ];
    let header = page_header(p, "Albums", Some(count(items.len(), "album")), tools);
    let content = if s.library.data().albums.is_empty() {
        empty_state(
            p,
            Some(Icon::Albums),
            "No albums yet",
            "Albums appear here once music has been scanned or downloaded.",
            None,
        )
    } else if items.is_empty() {
        no_match(p, "No albums match", query)
    } else {
        grid(p, "albums-grid", items, frame.width)
    };
    Page::plain(p, "Albums", vec![header, content])
}

pub fn artists(s: &State, p: &Palette, frame: Frame) -> Page {
    let query = s.pages.artist_filter.text.trim();
    let needle = fold(query);
    let items: Vec<Item> = s
        .library
        .sorted_artists(s.pages.artist_sort)
        .into_iter()
        .filter(|id| needle.is_empty() || fold(s.library.artist_name(*id)).contains(&needle))
        .map(Item::Artist)
        .collect();
    let tools = vec![
        filter_field(p, &s.pages.artist_filter, "artists-filter", |s| {
            &mut s.pages.artist_filter
        }),
        sort_select(
            p,
            "artists-sort",
            &ARTIST_SORTS,
            s.pages.artist_sort,
            |s, sort| s.pages.artist_sort = sort,
        ),
    ];
    let header = page_header(p, "Artists", Some(count(items.len(), "artist")), tools);
    let content = if s.library.data().artists.is_empty() {
        empty_state(
            p,
            Some(Icon::Users),
            "No artists yet",
            "Artists appear here once music has been scanned or downloaded.",
            None,
        )
    } else if items.is_empty() {
        no_match(p, "No artists match", query)
    } else {
        grid(p, "artists-grid", items, frame.width)
    };
    Page::plain(p, "Artists", vec![header, content])
}

pub fn playlists(s: &State, p: &Palette, frame: Frame) -> Page {
    let items: Vec<Item> = s
        .library
        .playlists()
        .into_iter()
        .map(|playlist| Item::Playlist(playlist.id))
        .collect();
    let create = Button::new("New playlist")
        .icon(Icon::Plus)
        .build(p, "new-playlist")
        .on_press(|s: &mut State, tx: &mut Tx| {
            s.dialog = Some(Dialog::new_playlist(Vec::new(), tx));
        });
    let header = page_header(
        p,
        "Playlists",
        Some(count(items.len(), "playlist")),
        vec![create],
    );
    let content = if items.is_empty() {
        empty_state(
            p,
            Some(Icon::ListMusic),
            "No playlists yet",
            "Create a playlist and start adding tracks.",
            None,
        )
    } else {
        grid(p, "playlists-grid", items, frame.width)
    };
    Page::plain(p, "Playlists", vec![header, content])
}

pub fn liked(s: &State, p: &Palette, frame: Frame) -> Page {
    let tab = |label: &str, value: LikedTab| {
        pill(
            p,
            format!("liked-{label}"),
            label,
            None,
            s.pages.liked == value,
        )
        .on_press(move |s: &mut State| s.pages.liked = value)
    };
    let tabs = vec![
        tab("Tracks", LikedTab::Tracks),
        tab("Albums", LikedTab::Albums),
        tab("Artists", LikedTab::Artists),
    ];
    let mut content = vec![page_header(p, "Liked", None, tabs)];
    match s.pages.liked {
        LikedTab::Tracks => {
            let ids = s.library.liked_tracks();
            if ids.is_empty() {
                content.push(empty_state(
                    p,
                    Some(Icon::Heart),
                    "No liked tracks",
                    "Tracks you like appear here.",
                    None,
                ));
            } else {
                content.push(
                    row()
                        .px(GUTTER)
                        .pb(16.0)
                        .gap(8.0)
                        .items_center()
                        .children(play_buttons(p, &ids, "Liked tracks"))
                        .child(download_button(s, p, Pin::Liked)),
                );
                let list = TrackList::new("liked-tracks", ids, "Liked tracks", *p, frame.width);
                content.push(list.view(s));
            }
        }
        LikedTab::Albums => content.push(liked_grid(
            s,
            p,
            frame,
            LikeKind::Album,
            "No liked albums",
            "Albums you like appear here.",
        )),
        LikedTab::Artists => content.push(liked_grid(
            s,
            p,
            frame,
            LikeKind::Artist,
            "No liked artists",
            "Artists you like appear here.",
        )),
    }
    Page::plain(p, "Liked", content)
}

fn liked_grid(
    s: &State,
    p: &Palette,
    frame: Frame,
    kind: LikeKind,
    title: &str,
    description: &str,
) -> El {
    let item = |id: &Id| match kind {
        LikeKind::Album => s.library.album(*id).map(|album| Item::Album(album.id)),
        _ => s.library.artist(*id).map(|artist| Item::Artist(artist.id)),
    };
    let items: Vec<Item> = s.library.liked(kind).iter().filter_map(item).collect();
    if items.is_empty() {
        return empty_state(p, Some(Icon::Heart), title, description, None);
    }
    grid(p, "liked-grid", items, frame.width)
}
