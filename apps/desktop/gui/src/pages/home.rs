use std::collections::HashSet;

use mukke_api::Id;
use mukke_api::entities::LikeKind;
use mukke_api::playlists::HistoryPage;
use mukke_desktop_core::library::AlbumSort;
use mukke_desktop_core::protocol::Method;
use rune::{Cursor, El, PointerEvent, Tx, col, el, row, text};

use super::Page;
use crate::cards::{Item, section_title, shelf};
use crate::icons::Icon;
use crate::menu::{Anchor, Menu};
use crate::shell::{Frame, page_header};
use crate::state::{Route, State};
use crate::theme::{self, GUTTER, ICON, Palette, RADIUS_LARGE, poster};
use crate::tracks::{TrackLine, track_entries, track_line};
use crate::widgets::{Button, Variant, cover, empty_state, icon_button};

const SHELF_SIZE: usize = 16;
const TILES: usize = 8;
const RECENT_TRACKS: usize = 9;
const TILE_HEIGHT: f32 = 96.0;
const TILE_GAP: f32 = 12.0;

#[derive(Default)]
pub struct Home {
    recent: Vec<Id>,
}

pub fn load(s: &mut State) {
    if s.is_guest() {
        return;
    }
    s.link().call(
        Method::Get,
        "history?limit=100",
        None,
        |s: &mut State, page: Result<HistoryPage, String>, _| {
            if let Ok(page) = page {
                let mut seen = HashSet::new();
                let tracks = page.items.into_iter().map(|item| item.track_id);
                s.pages.home.recent = tracks.filter(|id| seen.insert(*id)).collect();
            }
        },
    );
}

pub fn sample(albums: &[Id], count: usize, seed: u64) -> Vec<Id> {
    let mut albums = albums.to_vec();
    let mut state = seed.wrapping_add(1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    for last in (1..albums.len()).rev() {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let other = usize::try_from(state % (last as u64 + 1)).unwrap_or(0);
        albums.swap(last, other);
    }
    albums.truncate(count);
    albums
}

#[allow(clippy::cast_precision_loss)]
pub fn view(s: &State, p: &Palette, frame: Frame) -> Page {
    let everything = s.library.all_tracks();
    let shuffle = Button::new("Shuffle everything")
        .icon(Icon::Shuffle)
        .build(p, "shuffle-everything")
        .on_press(|s: &mut State| s.shuffle(s.library.all_tracks(), "All tracks"));
    if everything.is_empty() {
        let state = if s.connection.syncing {
            crate::widgets::centered_spinner(p)
        } else {
            empty_state(
                p,
                Some(Icon::Albums),
                "Your library is empty",
                "Music that is scanned, uploaded or downloaded appears here.",
                None,
            )
        };
        return Page::plain(
            p,
            "Home",
            vec![page_header(p, "Home", None, Vec::new()), state],
        );
    }
    let recent: Vec<Id> = s
        .pages
        .home
        .recent
        .iter()
        .copied()
        .filter(|id| s.library.track(*id).is_some())
        .collect();
    let mut seen = HashSet::new();
    let tiles: Vec<Id> = recent
        .iter()
        .filter_map(|id| Some(s.library.track(*id)?.album_id))
        .filter(|album| seen.insert(*album))
        .take(TILES)
        .collect();
    let columns = if frame.width >= 1024.0 { 4 } else { 2 };
    let tile_width =
        (frame.width - GUTTER * 2.0 - TILE_GAP * (columns as f32 - 1.0)) / columns as f32;
    let tile_rows = tiles.chunks(columns).map(|chunk| {
        row()
            .gap(TILE_GAP)
            .children(chunk.iter().map(|id| tile(s, p, *id, tile_width)))
    });
    let mut head =
        col()
            .key("home-head")
            .w_full()
            .child(page_header(p, "Home", None, vec![shuffle]));
    if !tiles.is_empty() {
        head = head.child(
            col()
                .key("home-tiles")
                .px(GUTTER)
                .gap(TILE_GAP)
                .children(tile_rows),
        );
    }
    let added = s.library.sorted_albums(AlbumSort::Added);
    let albums = |ids: Vec<Id>| ids.into_iter().map(Item::Album).collect();
    let liked = s
        .library
        .liked(LikeKind::Album)
        .iter()
        .copied()
        .filter(|id| s.library.album(*id).is_some())
        .collect();
    let refresh = icon_button(
        p,
        "refresh-random",
        Icon::Refresh.draw(ICON).color(p.foreground),
        "Refresh random albums",
        Variant::Ghost,
    )
    .on_press(|s: &mut State| s.pages.shuffled += 1);
    let mut sections = col().w_full().gap(36.0).child(head).child(shelf(
        s,
        p,
        "home-added",
        "Recently added",
        albums(added.iter().copied().take(SHELF_SIZE).collect()),
        None,
    ));
    if !recent.is_empty() {
        let shown: Vec<Id> = recent.into_iter().take(RECENT_TRACKS).collect();
        sections = sections.child(recent_tracks(s, p, &shown, frame.width));
    }
    sections = sections
        .child(shelf(
            s,
            p,
            "home-liked",
            "Liked albums",
            albums(liked),
            None,
        ))
        .child(shelf(
            s,
            p,
            "home-random",
            "Pulled from the shelf",
            albums(sample(&added, SHELF_SIZE, s.pages.shuffled)),
            Some(refresh),
        ));
    Page::plain(p, "Home", vec![sections])
}

fn tile(s: &State, base: &Palette, id: Id, width: f32) -> El {
    let Some(album) = s.library.album(id) else {
        return el().w(width);
    };
    let p = Palette::toned(base.dark, s.tone(album.artwork_id, &album.title));
    row()
        .key(format!("tile-{id}"))
        .role("link")
        .label(album.title.clone())
        .focusable(true)
        .press_on_return()
        .size(width, TILE_HEIGHT)
        .clip_rounded(RADIUS_LARGE)
        .fill(p.poster)
        .hover_brightness(1.1)
        .press_scale(0.98)
        .cursor(Cursor::Pointer)
        .gap(16.0)
        .pr(12.0)
        .items_center()
        .child(cover(s, &p, album.artwork_id, &album.title, TILE_HEIGHT).radius(0.0))
        .child(
            col()
                .grow(1.0)
                .shrink()
                .child(
                    text(album.title.clone())
                        .font(poster(30.0))
                        .color(p.foreground)
                        .wrap()
                        .max_lines(2),
                )
                .child(
                    text(s.library.artist_name(album.artist_id).to_owned())
                        .font(theme::SMALL)
                        .color(p.wash(0.8))
                        .truncate()
                        .mt(2.0),
                ),
        )
        .on_press(move |s: &mut State, tx: &mut Tx| s.open(Route::Album(id), tx))
}

#[allow(clippy::cast_precision_loss)]
fn recent_tracks(s: &State, p: &Palette, ids: &[Id], width: f32) -> El {
    let columns = if width >= 1024.0 { 3 } else { 2 };
    let column_width = (width - 32.0 - 8.0 * (columns as f32 - 1.0)) / columns as f32;
    let cells = |start: usize| {
        (start..ids.len().min(start + columns)).filter_map(move |index| {
            let track = s.library.track(ids[index])?;
            let line = TrackLine {
                key: format!("recent-{index}"),
                track,
                number: None,
                selected: false,
                width: column_width,
            };
            let id = track.id;
            let all = ids.to_vec();
            let play = move |s: &mut State| s.play(all.clone(), index, "Recently played");
            let open_menu = {
                let play = play.clone();
                move |s: &mut State, anchor: Anchor| {
                    let play = play.clone();
                    let entries = track_entries(s, vec![id], move |s, _| play(s));
                    s.menu = Some(Menu::new(anchor, entries));
                }
            };
            let from_button = open_menu.clone();
            let key = format!("recent-{index}-menu");
            Some(
                track_line(s, p, &line, Vec::new(), move |s, _| {
                    from_button(s, Anchor::Below(key.clone()));
                })
                .w(column_width)
                .mx(0.0)
                .on_press(play)
                .on_secondary_press_local(
                    move |s: &mut State, at: PointerEvent, _: &mut Tx| {
                        open_menu(s, Anchor::Point(at.window_x, at.window_y));
                    },
                ),
            )
        })
    };
    let rows = (0..ids.len())
        .step_by(columns)
        .map(|start| row().gap(8.0).children(cells(start)));
    col()
        .key("home-recent")
        .w_full()
        .gap(8.0)
        .child(section_title(p, "Recently played", Vec::new()))
        .child(col().px(16.0).children(rows))
}
