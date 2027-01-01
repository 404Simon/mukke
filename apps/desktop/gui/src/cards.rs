use std::borrow::Cow;
use std::rc::Rc;

use mukke_api::Id;
use mukke_api::entities::{Album, Artist, LikeKind, Playlist};
use mukke_api::realtime::EnqueueMode;
use mukke_desktop_core::protocol::Pin;
use rune::{Align, Cursor, El, ScrollPos, Tx, col, el, row, text};

use crate::dialogs::Dialog;
use crate::format::{count, long_time};
use crate::icons::Icon;
use crate::menu::{Entry, with_menu};
use crate::state::{Route, State};
use crate::theme::{self, GUTTER, ICON, Palette, RADIUS, poster};
use crate::tracks::{add_to_playlist_entries, enqueue, pin_entry, start_radio};
use crate::widgets::{Variant, cover, hover_wash, icon_button, shadow};

const SHELF_CARD: f32 = 184.0;
const SHELF_GAP: f32 = 20.0;
const CAPTION: f32 = 60.0;
const GRID_GAP: f32 = 24.0;
const PAGE_FRACTION: f32 = 0.85;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Album(Id),
    Artist(Id),
    Playlist(Id),
}

impl Item {
    fn id(self) -> Id {
        match self {
            Self::Album(id) | Self::Artist(id) | Self::Playlist(id) => id,
        }
    }

    pub fn route(self) -> Route {
        match self {
            Self::Album(id) => Route::Album(id),
            Self::Artist(id) => Route::Artist(id),
            Self::Playlist(id) => Route::Playlist(id),
        }
    }

    pub fn name(self, s: &State) -> Option<String> {
        let kind = match self {
            Self::Album(_) => "Album",
            Self::Artist(_) => "Artist",
            Self::Playlist(_) => "Playlist",
        };
        describe(s, self).map(|card| format!("{kind} · {}", card.title))
    }

    pub fn tracks(self, s: &State) -> Vec<Id> {
        match self {
            Self::Album(id) => s.library.album_tracks(id).to_vec(),
            Self::Artist(id) => s.library.artist_tracks(id).to_vec(),
            Self::Playlist(id) => s.library.playlist_tracks(id),
        }
    }

    pub fn entries(self, s: &State) -> Vec<Entry> {
        let ids = self.tracks(s);
        let title = describe(s, self).map_or_else(String::new, |card| card.title);
        let mut entries = Vec::new();
        if !ids.is_empty() {
            let (play, shuffle, queue) = (ids.clone(), ids.clone(), ids.clone());
            let (play_label, shuffle_label) = (title.clone(), title.clone());
            entries.extend([
                Entry::new(Icon::Play, "Play", move |s, _| {
                    s.play(play.clone(), 0, play_label.clone());
                }),
                Entry::new(Icon::Shuffle, "Shuffle", move |s, _| {
                    s.shuffle(shuffle.clone(), shuffle_label.clone());
                }),
                Entry::new(Icon::ListEnd, "Add to queue", move |s, tx| {
                    enqueue(s, queue.clone(), EnqueueMode::Last, tx);
                }),
            ]);
            if s.connection.similar {
                let seeds = ids.clone();
                entries.push(Entry::new(Icon::Radio, "Start radio", move |s, _| {
                    start_radio(s, seeds.clone(), &title);
                }));
            }
            entries.push(Entry::Separator);
            if !s.is_guest() {
                entries.push(add_to_playlist_entries(s, &ids));
            }
        }
        match self {
            Self::Album(id) => {
                entries.extend(like_entry(s, LikeKind::Album, id));
                entries.push(pin_entry(s, Pin::Album(id)));
                if let Some(artist) = s.library.album(id).map(|album| album.artist_id) {
                    entries.push(Entry::Separator);
                    entries.push(Entry::new(Icon::Artist, "Go to artist", move |s, tx| {
                        s.open(Route::Artist(artist), tx);
                    }));
                }
            }
            Self::Artist(id) => entries.extend(like_entry(s, LikeKind::Artist, id)),
            Self::Playlist(id) => {
                entries.push(pin_entry(s, Pin::Playlist(id)));
                entries.push(
                    Entry::new(Icon::Trash, "Delete playlist", move |s, _| {
                        s.dialog = Some(Dialog::DeletePlaylist(id));
                    })
                    .danger(),
                );
            }
        }
        entries
    }
}

fn like_entry(s: &State, kind: LikeKind, id: Id) -> Option<Entry> {
    if s.is_guest() {
        return None;
    }
    let label = if s.library.is_liked(kind, id) {
        "Unlike"
    } else {
        "Like"
    };
    Some(Entry::new(Icon::Heart, label, move |s, _| {
        s.toggle_like(kind, vec![id]);
    }))
}

struct Card {
    title: String,
    subtitle: String,
    artwork: Option<Id>,
}

pub fn album_subtitle(s: &State, album: &Album) -> String {
    let artist = s.library.artist_name(album.artist_id);
    match album.year {
        Some(year) => format!("{artist} · {year}"),
        None => artist.to_owned(),
    }
}

pub fn playlist_artwork(s: &State, id: Id) -> Option<Id> {
    s.library
        .playlist_items(id)
        .iter()
        .find_map(|item| s.library.track_artwork(s.library.track(item.track_id)?))
}

pub fn duration(s: &State, ids: &[Id]) -> i64 {
    ids.iter()
        .filter_map(|id| s.library.track(*id))
        .map(|track| track.duration_ms)
        .sum()
}

fn describe(s: &State, item: Item) -> Option<Card> {
    match item {
        Item::Album(id) => s.library.album(id).map(|album| Card {
            title: album.title.clone(),
            subtitle: album_subtitle(s, album),
            artwork: album.artwork_id,
        }),
        Item::Artist(id) => s.library.artist(id).map(|artist: &Artist| Card {
            title: artist.name.clone(),
            subtitle: count(s.library.artist_tracks(id).len(), "track"),
            artwork: s.library.artist_artwork(artist),
        }),
        Item::Playlist(id) => s.library.playlist(id).map(|playlist: &Playlist| {
            let tracks = s.library.playlist_tracks(id);
            let length = long_time(duration(s, &tracks));
            Card {
                title: playlist.name.clone(),
                subtitle: format!("{} · {length}", count(tracks.len(), "track")),
                artwork: playlist_artwork(s, id),
            }
        }),
    }
}

pub fn card(s: &State, p: &Palette, item: Item, scope: &str, size: f32) -> El {
    let Some(card) = describe(s, item) else {
        return el().w(size);
    };
    let round = matches!(item, Item::Artist(_));
    let align = if round { Align::Center } else { Align::Start };
    let radius = if round { size / 2.0 } else { RADIUS };
    let image = cover(s, p, card.artwork, &card.title, size).radius(radius);
    let mut picture = el()
        .size(size, size)
        .child(image)
        .child(hover_wash(p, radius));
    if !round {
        let title = card.title.clone();
        picture = picture.child(
            el().key(format!("{scope}-play-{}", item.id()))
                .role("button")
                .label(format!("Play {}", card.title))
                .size(48.0, 48.0)
                .pin(None, None, Some(10.0), Some(10.0))
                .center()
                .radius(24.0)
                .fill(p.primary)
                .hover_fill(p.primary_hover())
                .box_shadow(shadow(p.dark, false))
                .group_opacity(0.0, 1.0)
                .press_scale(0.95)
                .cursor(Cursor::Pointer)
                .child(Icon::Play.filled(20.0).color(p.primary_foreground).ml(2.0))
                .on_press(move |s: &mut State| s.play(item.tracks(s), 0, title.clone())),
        );
    }
    let line = |content: String, font, ink| {
        text(content)
            .font(font)
            .color(ink)
            .truncate()
            .align(align)
            .w_full()
    };
    let element = col()
        .key(format!("{scope}-{}", item.id()))
        .role("link")
        .label(card.title.clone())
        .w(size)
        .hover_group()
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .press_scale(0.97)
        .child(picture)
        .child(el().h(10.0))
        .child(line(card.title, theme::BODY_STRONG, p.foreground))
        .child(line(card.subtitle, theme::SMALL, p.muted_foreground))
        .on_press(move |s: &mut State, tx: &mut Tx| s.open(item.route(), tx));
    with_menu(element, move |s| item.entries(s))
}

pub fn section_title(p: &Palette, title: &str, tools: Vec<El>) -> El {
    row()
        .w_full()
        .min_h(theme::CONTROL)
        .px(GUTTER)
        .items_center()
        .justify_between()
        .gap(12.0)
        .child(
            text(title)
                .role("heading")
                .font(poster(36.0))
                .color(p.foreground)
                .pt(4.0),
        )
        .child(row().gap(4.0).children(tools))
}

pub fn shelf(
    s: &State,
    p: &Palette,
    key: &'static str,
    title: &str,
    items: Vec<Item>,
    action: Option<El>,
) -> El {
    if items.is_empty() {
        return el().hidden(true);
    }
    let arrow = |icon: Icon, direction: f32, label: String| {
        icon_button(
            p,
            format!("{key}-{direction}"),
            icon.draw(ICON).color(p.foreground),
            label,
            Variant::Ghost,
        )
        .on_press(move |_: &mut State, tx: &mut Tx| {
            tx.read_scroll_offset(key, move |_: &mut State, at: Option<ScrollPos>, tx| {
                if let Some(at) = at {
                    let step = at.viewport[0] * PAGE_FRACTION * direction;
                    let target = (at.offset[0] + step).clamp(0.0, at.max[0]);
                    tx.scroll_to(key, target, 0.0);
                }
            });
        })
    };
    let mut tools: Vec<El> = action.into_iter().collect();
    tools.push(arrow(
        Icon::ChevronLeft,
        -1.0,
        format!("Scroll {title} left"),
    ));
    tools.push(arrow(
        Icon::ChevronRight,
        1.0,
        format!("Scroll {title} right"),
    ));
    let cards = items
        .into_iter()
        .map(|item| card(s, p, item, key, SHELF_CARD));
    col()
        .key(format!("{key}-shelf"))
        .w_full()
        .gap(12.0)
        .child(section_title(p, title, tools))
        .child(
            row()
                .key(key)
                .w_full()
                .scroll_x()
                .child(row().px(GUTTER).gap(SHELF_GAP).children(cards)),
        )
}

#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn grid(p: &Palette, key: &'static str, items: Vec<Item>, width: f32) -> El {
    let minimum = if matches!(items.first(), Some(Item::Artist(_))) {
        152.0
    } else {
        176.0
    };
    let available = width - GUTTER * 2.0;
    let columns = ((available + GRID_GAP) / (minimum + GRID_GAP))
        .floor()
        .max(2.0);
    let size = (available - GRID_GAP * (columns - 1.0)) / columns;
    let items: Rc<[Item]> = items.into();
    let (keys, palette) = (Rc::clone(&items), *p);
    el().w_full().px(GUTTER).child(
        col()
            .key(key)
            .w_full()
            .gaps(GRID_GAP, GRID_GAP)
            .virtual_grid(
                items.len(),
                (size, size + CAPTION),
                move |_: &State, index| -> Cow<'_, str> {
                    keys.get(index)
                        .map_or_else(String::new, |item| item.id().to_string())
                        .into()
                },
                move |s: &State, index| {
                    items
                        .get(index)
                        .map_or_else(el, |item| card(s, &palette, *item, key, size))
                },
            )
            .virtual_grid_cols(columns as usize),
    )
}
