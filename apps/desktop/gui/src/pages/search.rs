use mukke_api::Id;
use mukke_desktop_core::library::{AlbumSort, Hit};
use rune::{Cursor, El, Key, KeyEvent, Tx, col, el, row, text};

use super::Page;
use super::home::sample;
use crate::cards::{Item, section_title, shelf};
use crate::icons::Icon;
use crate::menu::{Entries, Entry, with_menu};
use crate::palette::hit_entries;
use crate::shell::{Frame, page_header};
use crate::state::{Route, State};
use crate::theme::{self, GUTTER, Palette, RADIUS, RADIUS_PAGE, poster};
use crate::tracks::TrackList;
use crate::widgets::{clearable, cover, empty_state, field, hover_wash, search_field};

const HIT_LIMIT: usize = 80;
const FIELD_HEIGHT: f32 = 52.0;
const SUGGESTIONS: usize = 16;

struct Top {
    title: String,
    subtitle: String,
    artwork: Option<Id>,
    route: Route,
    round: bool,
    tracks: Vec<Id>,
    start: usize,
    label: String,
    entries: Entries,
}

fn top_hit(s: &State, hit: Hit, tracks: &[Id], label: &str) -> Top {
    let data = s.library.data();
    match hit {
        Hit::Track(index) => {
            let track = &data.tracks[index];
            Top {
                title: track.title.clone(),
                subtitle: format!("Track by {}", s.library.artist_names(track)),
                artwork: s.library.track_artwork(track),
                route: Route::Album(track.album_id),
                round: false,
                tracks: tracks.to_vec(),
                start: tracks.iter().position(|id| *id == track.id).unwrap_or(0),
                label: label.to_owned(),
                entries: hit_entries(s, hit),
            }
        }
        Hit::Album(index) => {
            let album = &data.albums[index];
            let artist = s.library.artist_name(album.artist_id);
            Top {
                title: album.title.clone(),
                subtitle: format!("Album by {artist}"),
                artwork: album.artwork_id,
                route: Route::Album(album.id),
                round: false,
                tracks: s.library.album_tracks(album.id).to_vec(),
                start: 0,
                label: album.title.clone(),
                entries: hit_entries(s, hit),
            }
        }
        Hit::Artist(index) => {
            let artist = &data.artists[index];
            Top {
                title: artist.name.clone(),
                subtitle: "Artist".to_owned(),
                artwork: s.library.artist_artwork(artist),
                route: Route::Artist(artist.id),
                round: true,
                tracks: s.library.artist_tracks(artist.id).to_vec(),
                start: 0,
                label: artist.name.clone(),
                entries: hit_entries(s, hit),
            }
        }
    }
}

fn track_hits(s: &State, hits: &[Hit]) -> Vec<Id> {
    let data = s.library.data();
    hits.iter()
        .filter_map(|hit| match hit {
            Hit::Track(index) => Some(data.tracks[*index].id),
            _ => None,
        })
        .collect()
}

fn label(query: &str) -> String {
    format!("Search: {query}")
}

pub fn play_top(s: &State) -> Option<Entry> {
    let query = s.pages.search.text.trim();
    let hits = s.index().search(&s.library, query, HIT_LIMIT);
    let top = top_hit(s, *hits.first()?, &track_hits(s, &hits), &label(query));
    Some(Entry::new(Icon::Play, "Play top result", move |s, _| {
        s.play(top.tracks.clone(), top.start, top.label.clone());
    }))
}

fn top_result(s: &State, base: &Palette, top: Top) -> El {
    let p = Palette::inked(base.dark, s.tone(top.artwork, &top.title));
    let radius = if top.round { 80.0 } else { RADIUS };
    let route = top.route;
    let play = el()
        .key("top-play")
        .role("button")
        .label(format!("Play {}", top.title))
        .size(56.0, 56.0)
        .center()
        .radius(28.0)
        .fill(p.primary)
        .hover_fill(p.primary_hover())
        .cursor(Cursor::Pointer)
        .press_scale(0.95)
        .child(Icon::Play.filled(24.0).color(p.primary_foreground).ml(2.0));
    let picture = cover(s, &p, top.artwork, &top.title, 160.0).radius(radius);
    el().w_full().px(GUTTER).child(with_menu(
        row()
            .key("top-result")
            .role("link")
            .label(top.title.clone())
            .hover_group()
            .focusable(true)
            .press_on_return()
            .cursor(Cursor::Pointer)
            .w_full()
            .padding(20.0)
            .gap(24.0)
            .items_center()
            .radius(RADIUS_PAGE)
            .fill(p.poster)
            .on_press(move |s: &mut State, tx: &mut Tx| s.open(route, tx))
            .child(picture)
            .child(
                col()
                    .grow(1.0)
                    .shrink()
                    .child(
                        text(top.title)
                            .font(poster(60.0))
                            .color(p.foreground)
                            .wrap()
                            .max_lines(2),
                    )
                    .child(
                        text(top.subtitle)
                            .font(theme::BODY)
                            .color(p.wash(0.8))
                            .truncate()
                            .mt(4.0),
                    ),
            )
            .child(hover_wash(&p, RADIUS_PAGE))
            .child(play.on_press(move |s: &mut State| {
                s.play(top.tracks.clone(), top.start, top.label.clone());
            })),
        top.entries,
    ))
}

pub fn view(s: &State, p: &Palette, frame: Frame) -> Page {
    let query = s.pages.search.text.trim();
    let field = field(
        p,
        &s.pages.search,
        "search-input",
        "Tracks, albums, artists",
    )
    .on_edit(|s: &mut State| &mut s.pages.search)
    .on_input_key(|s: &mut State, event: &KeyEvent, _: &mut Tx| {
        let clears = event.key == Key::Escape && !s.pages.search.text.is_empty();
        if clears {
            s.pages.search.replace_text("");
        }
        clears
    });
    let input = el()
        .px(GUTTER)
        .pb(28.0)
        .w(672.0 + GUTTER * 2.0)
        .max_w_full()
        .child(clearable(
            p,
            search_field(p, field, FIELD_HEIGHT),
            "clear-search",
            !query.is_empty(),
            |s: &mut State, tx: &mut Tx| {
                s.pages.search.replace_text("");
                tx.focus("search-input", false);
            },
        ));
    let mut content = vec![page_header(p, "Search", None, Vec::new()), input];
    if query.is_empty() {
        let added = s.library.sorted_albums(AlbumSort::Added);
        let picks = sample(&added, SUGGESTIONS, added.len() as u64);
        content.push(shelf(
            s,
            p,
            "search-suggestions",
            "Not sure? Try one of these",
            picks.into_iter().map(Item::Album).collect(),
            None,
        ));
        return Page::plain(p, "Search", content);
    }
    let hits = s.index().search(&s.library, query, HIT_LIMIT);
    let Some(first) = hits.first().copied() else {
        content.push(empty_state(
            p,
            Some(Icon::SearchEmpty),
            "No results",
            &format!("Nothing in the library matches “{query}”."),
            None,
        ));
        return Page::plain(p, "Search", content);
    };
    let data = s.library.data();
    let album = |hit: &Hit| match hit {
        Hit::Album(index) => Some(Item::Album(data.albums[*index].id)),
        _ => None,
    };
    let artist = |hit: &Hit| match hit {
        Hit::Artist(index) => Some(Item::Artist(data.artists[*index].id)),
        _ => None,
    };
    let label = label(query);
    let all = track_hits(s, &hits);
    let rest = &hits[1..];
    let tracks = track_hits(s, rest);
    let mut sections =
        col()
            .w_full()
            .gap(36.0)
            .child(top_result(s, p, top_hit(s, first, &all, &label)));
    if !tracks.is_empty() {
        let list = TrackList::new("search-tracks", tracks, &label, *p, frame.width);
        sections = sections.child(
            col()
                .w_full()
                .gap(8.0)
                .child(section_title(p, "Tracks", Vec::new()))
                .child(list.view(s)),
        );
    }
    sections = sections
        .child(shelf(
            s,
            p,
            "search-albums",
            "Albums",
            rest.iter().filter_map(album).collect(),
            None,
        ))
        .child(shelf(
            s,
            p,
            "search-artists",
            "Artists",
            rest.iter().filter_map(artist).collect(),
            None,
        ));
    content.push(sections);
    Page::plain(p, "Search", content)
}
