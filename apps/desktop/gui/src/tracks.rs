use std::borrow::Cow;
use std::rc::Rc;

use mukke_api::Id;
use mukke_api::entities::{LikeKind, Track};
use mukke_api::realtime::{EnqueueMode, QueueOp};
use mukke_api::similar::{RadioRequest, TrackIds};
use mukke_desktop_core::library::TrackSort;
use mukke_desktop_core::protocol::{Control, Method, Pin};
use rune::{Color, Cursor, DragPayload, El, GrowthSpec, LocalTime, Tx, col, el, row, text};
use serde_json::json;

use crate::dialogs::Dialog;
use crate::format::rounded_time;
use crate::icons::Icon;
use crate::menu::{Anchor, Entry, Menu, with_menu};
use crate::pages::playlist;
use crate::state::{Route, State};
use crate::theme::{self, CONTROL, ICON, Palette, RADIUS, RADIUS_SMALL, ROW, poster, tabular};
use crate::widgets::{Variant, cover, hoverable, icon_button, playing_bars, pressable};

pub const DISC_HEADER: f32 = 52.0;
const COVER: f32 = ROW - 14.0;
const SHOWS_DURATION: f32 = 448.0;
const SHOWS_LIKE: f32 = 512.0;
const WIDE: f32 = 768.0;
const VERY_WIDE: f32 = 1024.0;
const RADIO_LENGTH: usize = 40;
const RADIO_SEEDS: usize = 50;
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

pub struct DraggedTracks(pub Vec<Id>);

pub struct DraggedItem {
    pub list: Option<Id>,
    pub item: Id,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Library,
    Album,
    Playlist(Id),
}

#[derive(Clone, Copy, PartialEq)]
enum Line {
    Disc(i64),
    Track(usize),
}

#[derive(Clone)]
pub struct TrackList {
    pub key: &'static str,
    pub ids: Rc<[Id]>,
    pub items: Rc<[Id]>,
    pub label: Rc<str>,
    pub kind: Kind,
    pub palette: Palette,
    pub width: f32,
    pub selectable: bool,
}

impl TrackList {
    pub fn new(key: &'static str, ids: Vec<Id>, label: &str, palette: Palette, width: f32) -> Self {
        let ids: Rc<[Id]> = ids.into();
        Self {
            key,
            items: Rc::clone(&ids),
            ids,
            label: label.into(),
            kind: Kind::Library,
            palette,
            width,
            selectable: false,
        }
    }

    fn lines(&self, s: &State) -> Rc<[Line]> {
        let disc = |id: &Id| s.library.track(*id).map_or(1, |track| track.disc_no);
        let first = self.ids.first().map(disc);
        let has_discs =
            self.kind == Kind::Album && self.ids.iter().any(|id| Some(disc(id)) != first);
        let mut lines = Vec::with_capacity(self.ids.len());
        let mut current = None;
        for (index, id) in self.ids.iter().enumerate() {
            if has_discs && current != Some(disc(id)) {
                current = Some(disc(id));
                lines.push(Line::Disc(disc(id)));
            }
            lines.push(Line::Track(index));
        }
        lines.into()
    }

    pub fn view(self, s: &State) -> El {
        let lines = self.lines(s);
        let (list, heights, keys) = (self.clone(), Rc::clone(&lines), Rc::clone(&lines));
        let items = Rc::clone(&self.items);
        col()
            .key(self.key)
            .role("list")
            .focus_group()
            .w_full()
            .growth(GrowthSpec::default())
            .virtual_rows(
                lines.len(),
                ROW,
                move |_: &State, index| -> Cow<'_, str> {
                    match keys.get(index) {
                        Some(Line::Disc(disc)) => format!("disc-{disc}").into(),
                        Some(Line::Track(track)) => items
                            .get(*track)
                            .map_or_else(String::new, |item| format!("{item}-{track}"))
                            .into(),
                        None => "".into(),
                    }
                },
                move |s: &State, index| match lines.get(index) {
                    Some(Line::Disc(disc)) => disc_header(&list.palette, *disc),
                    Some(Line::Track(track)) => list.row(s, *track),
                    None => el(),
                },
            )
            .virtual_row_heights(move |_: &State, index| match heights.get(index) {
                Some(Line::Disc(_)) => DISC_HEADER,
                _ => ROW,
            })
    }

    fn row(&self, s: &State, index: usize) -> El {
        let p = &self.palette;
        let (Some(id), Some(item)) = (self.ids.get(index), self.items.get(index)) else {
            return el().h(ROW);
        };
        let (id, item) = (*id, *item);
        let Some(track) = s.library.track(id) else {
            return el().h(ROW);
        };
        let selected = s.pages.is_selected(item);
        let selecting = s.pages.is_selecting();
        let mut columns = Vec::new();
        if self.kind != Kind::Album && self.width >= WIDE {
            columns.push(album_link(s, p, track, &format!("{}-{index}", self.key)));
            if self.width >= VERY_WIDE && matches!(self.kind, Kind::Library) {
                columns.push(
                    text(date(track.added_at))
                        .font(tabular(theme::SMALL))
                        .color(p.muted_foreground)
                        .w(112.0),
                );
            }
        }
        if self.selectable {
            columns.push(select_box(p, item, selected, selecting));
        }
        let number = (self.kind == Kind::Album).then(|| {
            let position = i64::try_from(index + 1).unwrap_or(0);
            track.track_no.unwrap_or(position)
        });
        let (press, menu, drag) = (self.clone(), self.clone(), self.clone());
        let mut line = track_line(
            s,
            p,
            &TrackLine {
                key: format!("{}-row-{index}", self.key),
                track,
                number,
                selected,
                width: self.width,
            },
            columns,
            move |s| menu.entries(s, index, id, item),
        )
        .on_press(move |s: &mut State, tx: &mut Tx| press.pressed(s, index, item, tx));
        line = if let Kind::Playlist(playlist) = self.kind {
            playlist::sortable(line, playlist, item)
        } else {
            line.draggable(move |s: &State| {
                Some(DragPayload::new(DraggedTracks(drag.chosen(s, id, item))))
            })
        };
        line.drag_preview_label(track.title.clone())
    }

    fn chosen(&self, s: &State, id: Id, item: Id) -> Vec<Id> {
        if !s.pages.is_selected(item) {
            return vec![id];
        }
        self.items
            .iter()
            .zip(self.ids.iter())
            .filter(|(item, _)| s.pages.is_selected(**item))
            .map(|(_, id)| *id)
            .collect()
    }

    fn pressed(&self, s: &mut State, index: usize, item: Id, tx: &mut Tx) {
        let mods = tx.mods();
        if self.selectable && (mods.shift || mods.cmd) {
            s.pages.select(&self.items, item, mods.shift);
            return;
        }
        s.play(self.ids.to_vec(), index, &*self.label);
    }

    fn entries(&self, s: &State, index: usize, id: Id, item: Id) -> Vec<Entry> {
        let list = self.clone();
        let mut entries = track_entries(s, self.chosen(s, id, item), move |s, _| {
            s.play(list.ids.to_vec(), index, &*list.label);
        });
        if self.selectable {
            let label = if s.pages.is_selected(item) {
                "Deselect"
            } else {
                "Select"
            };
            entries.push(Entry::Separator);
            entries.push(Entry::new(
                Icon::CircleCheck,
                label,
                move |s: &mut State, _: &mut Tx| s.pages.toggle_selected(item),
            ));
        }
        if let Kind::Playlist(playlist) = self.kind {
            entries.extend(playlist::item_entries(playlist, item));
        }
        entries
    }
}

fn disc_header(p: &Palette, disc: i64) -> El {
    row().h(DISC_HEADER).px(32.0).pb(8.0).items_end().child(
        text(format!("Disc {disc}"))
            .font(poster(24.0))
            .color(p.tint)
            .role("heading"),
    )
}

pub struct TrackLine<'a> {
    pub key: String,
    pub track: &'a Track,
    pub number: Option<i64>,
    pub selected: bool,
    pub width: f32,
}

pub fn track_line(
    s: &State,
    p: &Palette,
    line: &TrackLine<'_>,
    columns: Vec<El>,
    entries: impl Fn(&State) -> Vec<Entry> + 'static,
) -> El {
    let track = line.track;
    let is_current = s.playback.as_ref().and_then(|playback| playback.track_id) == Some(track.id);
    let title_ink = if is_current { p.tint } else { p.foreground };
    let liked = s.library.is_liked(LikeKind::Track, track.id);
    let id = track.id;
    let glyph = |ink: Color| {
        if is_current {
            playing_bars(ink, s.is_playing())
        } else {
            Icon::Play.filled(16.0).color(ink)
        }
    };
    let lead = if let Some(number) = line.number {
        let idle = text(number.to_string())
            .font(tabular(theme::SMALL))
            .color(p.muted_foreground);
        let element = el().size(32.0, 32.0).center();
        if is_current {
            element.child(glyph(p.tint))
        } else {
            element
                .child(el().group_opacity(1.0, 0.0).child(idle))
                .child(
                    el().absolute(8.0, 8.0)
                        .group_opacity(0.0, 1.0)
                        .child(glyph(p.foreground)),
                )
        }
    } else {
        let shade = el()
            .size(COVER, COVER)
            .absolute(0.0, 0.0)
            .center()
            .radius(RADIUS_SMALL)
            .fill(Color::BLACK.alpha(0.55))
            .child(glyph(Color::WHITE));
        el().size(COVER, COVER)
            .child(cover(
                s,
                p,
                s.library.track_artwork(track),
                &track.title,
                COVER,
            ))
            .child(if is_current {
                shade
            } else {
                shade.group_opacity(0.0, 1.0)
            })
    };
    let mut subtitle = row().w_full().gap(6.0).items_center();
    if s.downloaded.contains(&id) {
        subtitle = subtitle.child(Icon::Downloaded.draw(13.0).color(p.tint));
    }
    subtitle = subtitle.child(
        text(s.library.artist_names(track))
            .font(theme::SMALL)
            .color(p.muted_foreground)
            .truncate(),
    );
    let heart = like_button(p, &format!("{}-like", line.key), LikeKind::Track, id, liked);
    let mut element = row()
        .key(line.key.clone())
        .role("row")
        .label(track.title.clone())
        .focusable(true)
        .press_on_return()
        .hover_group()
        .h(ROW)
        .mx(16.0)
        .px(12.0)
        .gap(12.0)
        .items_center()
        .radius(RADIUS)
        .fill(p.wash(if line.selected { 0.12 } else { 0.0 }))
        .hover_fill(if line.selected {
            p.wash(0.14)
        } else {
            p.hover()
        })
        .press_fill(p.wash(0.11))
        .focus_ring(2.0, -2.0, p.tint)
        .child(lead)
        .child(
            col()
                .grow(3.0)
                .shrink()
                .child(
                    text(track.title.clone())
                        .font(theme::BODY_MEDIUM)
                        .color(title_ink)
                        .truncate(),
                )
                .child(subtitle),
        )
        .children(columns);
    if !s.is_guest() && line.width >= SHOWS_LIKE {
        element = element.child(if liked {
            heart
        } else {
            heart.group_opacity(0.0, 1.0)
        });
    }
    if line.width >= SHOWS_DURATION {
        element = element.child(
            row().w(44.0).justify_end().child(
                text(rounded_time(track.duration_ms))
                    .font(tabular(theme::SMALL))
                    .color(p.muted_foreground),
            ),
        );
    }
    let entries = Rc::new(entries);
    let (from_button, key) = (Rc::clone(&entries), format!("{}-menu", line.key));
    let element = element.child(
        icon_button(
            p,
            key.clone(),
            Icon::More.draw(ICON).color(p.muted_foreground),
            format!("Actions for {}", track.title),
            Variant::Ghost,
        )
        .mr(-6.0)
        .on_press(move |s: &mut State| {
            let entries = from_button(s);
            s.menu = Some(Menu::new(Anchor::Below(key.clone()), entries));
        }),
    );
    with_menu(element, move |s| entries(s))
}

pub fn like_button(p: &Palette, key: &str, kind: LikeKind, id: Id, liked: bool) -> El {
    let glyph = if liked {
        Icon::Heart.filled(ICON).color(p.like)
    } else {
        Icon::Heart.draw(ICON).color(p.wash(0.75))
    };
    let label = if liked { "Unlike" } else { "Like" };
    icon_button(p, key, glyph, label, Variant::Ghost)
        .on_press(move |s: &mut State| s.toggle_like(kind, vec![id]))
}

fn album_link(s: &State, p: &Palette, track: &Track, key: &str) -> El {
    let album = track.album_id;
    let link = text(s.library.album_title(track).to_owned())
        .key(format!("{key}-album"))
        .role("link")
        .py(2.0)
        .font(theme::SMALL)
        .color(p.muted_foreground)
        .group_color(p.foreground)
        .cursor(Cursor::Pointer)
        .truncate()
        .on_press(move |s: &mut State, tx: &mut Tx| s.open(Route::Album(album), tx));
    row().grow(2.0).shrink().child(hoverable(link))
}

fn select_box(p: &Palette, item: Id, selected: bool, visible: bool) -> El {
    let mark = el().size(20.0, 20.0).radius(10.0).center();
    let mark = if selected {
        mark.fill(p.primary)
            .child(Icon::Check.draw(14.0).color(p.primary_foreground))
    } else {
        mark.border(2.0, p.muted_foreground)
    };
    let element = el()
        .key(format!("select-{item}"))
        .role("checkbox")
        .label("Select")
        .checked(selected)
        .size(24.0, 24.0)
        .center();
    let element = pressable(element, true)
        .child(mark)
        .on_press(move |s: &mut State| s.pages.toggle_selected(item));
    if visible || selected {
        element
    } else {
        element.group_opacity(0.0, 1.0)
    }
}

pub fn date(milliseconds: i64) -> String {
    let time = LocalTime::at(milliseconds);
    let month = usize::try_from(time.month - 1).ok();
    let month = month.and_then(|month| MONTHS.get(month)).unwrap_or(&"Jan");
    format!("{month} {}, {}", time.day, time.year)
}

pub fn date_time(milliseconds: i64) -> String {
    let time = LocalTime::at(milliseconds);
    format!(
        "{}, {:02}:{:02}",
        date(milliseconds),
        time.hour,
        time.minute
    )
}

pub fn sort_header(list: &TrackList, sort: TrackSort, descending: bool) -> El {
    let p = &list.palette;
    let cell = |label: &str, column: TrackSort| {
        let active = sort == column;
        let ink = if active {
            p.foreground
        } else {
            p.muted_foreground
        };
        let mut element = row()
            .key(format!("sort-{label}"))
            .hover_group()
            .role("button")
            .label(format!("Sort by {label}"))
            .focusable(true)
            .press_on_return()
            .cursor(Cursor::Pointer)
            .h(32.0)
            .gap(4.0)
            .items_center()
            .child(
                text(label)
                    .font(theme::SMALL_MEDIUM)
                    .color(ink)
                    .group_color(p.foreground),
            );
        if active {
            let arrow = if descending {
                Icon::ArrowDown
            } else {
                Icon::ArrowUp
            };
            element = element.child(arrow.draw(14.0).color(ink));
        }
        element.on_press(move |s: &mut State| s.pages.sort_tracks(column))
    };
    let mut header = row()
        .mx(16.0)
        .px(12.0)
        .pb(4.0)
        .gap(12.0)
        .items_center()
        .child(el().w(COVER))
        .child(
            row()
                .grow(3.0)
                .shrink()
                .gap(16.0)
                .child(cell("Title", TrackSort::Title))
                .child(cell("Artist", TrackSort::Artist)),
        );
    if list.width >= WIDE {
        header = header.child(
            row()
                .grow(2.0)
                .shrink()
                .child(cell("Album", TrackSort::Album)),
        );
    }
    if list.width >= VERY_WIDE {
        header = header.child(row().w(112.0).child(cell("Added", TrackSort::Added)));
    }
    if list.selectable {
        header = header.child(el().w(24.0));
    }
    if list.width >= SHOWS_LIKE {
        header = header.child(el().w(CONTROL));
    }
    if list.width >= SHOWS_DURATION {
        header = header.child(
            row()
                .w(44.0)
                .justify_end()
                .child(cell("Duration", TrackSort::Duration)),
        );
    }
    header.child(el().w(CONTROL).mr(-6.0))
}

pub fn enqueue(s: &mut State, track_ids: Vec<Id>, mode: EnqueueMode, tx: &mut Tx) {
    s.control(Control::Queue(QueueOp::Enqueue { track_ids, mode }));
    let message = match mode {
        EnqueueMode::Next => "Playing next",
        EnqueueMode::Last => "Added to queue",
    };
    s.toast(message, tx);
}

pub fn start_radio(s: &State, mut seeds: Vec<Id>, title: &str) {
    let seeds = seeds.split_off(seeds.len().saturating_sub(RADIO_SEEDS));
    let label = format!("{title} radio");
    let request = RadioRequest {
        seeds: seeds.clone(),
        exclude: Vec::new(),
        limit: Some(RADIO_LENGTH),
    };
    s.link().call(
        Method::Post,
        "radio",
        Some(json!(request)),
        move |s: &mut State, found: Result<TrackIds, String>, tx| match found {
            Ok(found) if found.track_ids.is_empty() => {
                s.toast("No song in your library is similar to this", tx);
            }
            Ok(found) if seeds.len() == 1 => {
                let ids = seeds.into_iter().chain(found.track_ids).collect();
                s.play(ids, 0, label);
            }
            Ok(found) => s.play(found.track_ids, 0, label),
            Err(_) => s.toast("Couldn't start the radio", tx),
        },
    );
}

pub fn add_to_playlist_entries(s: &State, ids: &[Id]) -> Entry {
    let for_new = ids.to_vec();
    let mut entries = vec![Entry::new(Icon::Plus, "New playlist", move |s, tx| {
        s.dialog = Some(Dialog::new_playlist(for_new.clone(), tx));
    })];
    let playlists = s.library.playlists();
    if !playlists.is_empty() {
        entries.push(Entry::Separator);
    }
    entries.extend(playlists.into_iter().map(|playlist| {
        let (id, ids) = (playlist.id, ids.to_vec());
        Entry::new(None, playlist.name.clone(), move |s, _| {
            playlist::add_tracks(s, id, ids.clone());
        })
    }));
    Entry::Submenu {
        icon: Icon::ListMusic,
        label: "Add to playlist".to_owned(),
        entries,
    }
}

pub fn pin_entry(s: &State, pin: Pin) -> Entry {
    if s.is_pinned(pin) {
        Entry::new(Icon::Trash, "Remove download", move |s, _| {
            s.toggle_pin(pin);
        })
    } else {
        Entry::new(Icon::Download, "Download", move |s, _| s.toggle_pin(pin))
    }
}

pub fn single_entries(s: &State, id: Id) -> Vec<Entry> {
    track_entries(s, vec![id], move |s, _| {
        let label = s.library.track(id).map(|track| track.title.clone());
        s.play(vec![id], 0, label.unwrap_or_default());
    })
}

pub fn current_entries(s: &State) -> Vec<Entry> {
    s.track().map_or_else(Vec::new, |track| {
        track_entries(s, vec![track.id], |s, _| s.control(Control::Play))
    })
}

pub fn track_entries(
    s: &State,
    ids: Vec<Id>,
    play: impl Fn(&mut State, &mut Tx) + 'static,
) -> Vec<Entry> {
    let first = ids.first().and_then(|id| s.library.track(*id));
    let (next, last, seeds) = (ids.clone(), ids.clone(), ids.clone());
    let mut entries = vec![
        Entry::new(Icon::Play, "Play", play),
        Entry::new(Icon::ListStart, "Play next", move |s, tx| {
            enqueue(s, next.clone(), EnqueueMode::Next, tx);
        }),
        Entry::new(Icon::ListEnd, "Add to queue", move |s, tx| {
            enqueue(s, last.clone(), EnqueueMode::Last, tx);
        }),
    ];
    if s.connection.similar {
        let title = first.map_or_else(String::new, |track| track.title.clone());
        entries.push(Entry::new(Icon::Radio, "Start radio", move |s, _| {
            start_radio(s, seeds.clone(), &title);
        }));
        if let [id] = ids[..] {
            entries.push(Entry::new(
                Icon::AudioLines,
                "Find similar songs",
                move |s, tx| s.open(Route::Similar(id), tx),
            ));
        }
    }
    entries.push(Entry::Separator);
    if !s.is_guest() {
        entries.push(add_to_playlist_entries(s, &ids));
        let liked = ids
            .iter()
            .all(|id| s.library.is_liked(LikeKind::Track, *id));
        let label = if liked { "Unlike" } else { "Like" };
        let chosen = ids.clone();
        entries.push(Entry::new(Icon::Heart, label, move |s, _| {
            s.toggle_like(LikeKind::Track, chosen.clone());
        }));
    }
    if let [id] = ids[..] {
        entries.push(pin_entry(s, Pin::Track(id)));
    }
    if let Some(track) = first {
        let album = track.album_id;
        entries.push(Entry::Separator);
        entries.push(Entry::new(Icon::Albums, "Go to album", move |s, tx| {
            s.open(Route::Album(album), tx);
        }));
        if let Some(artist) = track.artist_ids.first().copied() {
            entries.push(Entry::new(Icon::Artist, "Go to artist", move |s, tx| {
                s.open(Route::Artist(artist), tx);
            }));
        }
    }
    entries
}
