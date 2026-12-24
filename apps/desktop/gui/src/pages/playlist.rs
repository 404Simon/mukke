use mukke_api::Id;
use mukke_api::playlists::{AddPlaylistItems, MovePlaylistItems, RemovePlaylistItems};
use mukke_desktop_core::protocol::{Method, Pin};
use rune::{DragPayload, El, PayloadHover, TextEdit, Tx, col, text_input};
use serde_json::{Value, json};

use super::Page;
use super::album::{download_button, play_buttons};
use super::collection::{cover_size, detail, dot, header, title_size};
use super::tracks::selection_bar;
use crate::cards::{Item, duration, playlist_artwork};
use crate::dialogs::Dialog;
use crate::format::{count, long_time};
use crate::icons::Icon;
use crate::menu::{Entry, with_menu};
use crate::shell::{Frame, not_found};
use crate::state::{Route, State};
use crate::theme::{self, ICON, Palette, RADIUS_SMALL, poster};
use crate::tracks::{DraggedItem, DraggedTracks, Kind, TrackList};
use crate::widgets::{Button, Size, Variant, cover, empty_state, icon_button};

#[derive(Default)]
pub struct Editing {
    id: Option<Id>,
    name: TextEdit,
    description: TextEdit,
}

impl Editing {
    pub fn reset(&mut self) {
        self.id = None;
    }
}

fn send(s: &State, method: Method, path: String, body: Option<Value>, done: Option<String>) {
    s.link().call(
        method,
        path,
        body,
        move |s: &mut State, result: Result<Value, String>, tx| match (result, done) {
            (Err(message), _) => s.toast(message, tx),
            (Ok(_), Some(done)) => s.toast(done, tx),
            _ => {}
        },
    );
}

pub fn add_tracks(s: &State, playlist: Id, track_ids: Vec<Id>) {
    let name = s
        .library
        .playlist(playlist)
        .map_or("the playlist", |playlist| playlist.name.as_str());
    let done = format!("Added {} to {name}", count(track_ids.len(), "track"));
    let body = json!(AddPlaylistItems {
        track_ids,
        after_item_id: None,
        item_ids: None,
    });
    let body = without_nulls(body);
    let path = format!("playlists/{playlist}/items");
    send(s, Method::Post, path, Some(body), Some(done));
}

fn without_nulls(mut body: Value) -> Value {
    if let Value::Object(fields) = &mut body {
        fields.retain(|_, value| !value.is_null());
    }
    body
}

fn move_after(s: &State, playlist: Id, items: Vec<Id>, after: Option<Id>) {
    let body = json!(MovePlaylistItems {
        item_ids: items,
        after_item_id: Some(after),
    });
    let path = format!("playlists/{playlist}/items/move");
    send(s, Method::Post, path, Some(body), None);
}

fn remove_items(s: &mut State, playlist: Id, items: Vec<Id>) {
    s.pages.clear_selection();
    let body = json!(RemovePlaylistItems { item_ids: items });
    let path = format!("playlists/{playlist}/items/remove");
    send(s, Method::Post, path, Some(body), None);
}

pub fn delete(s: &mut State, playlist: Id, tx: &mut Tx) {
    send(
        s,
        Method::Delete,
        format!("playlists/{playlist}"),
        None,
        None,
    );
    if s.route == Route::Playlist(playlist) {
        s.open(Route::Playlists, tx);
    }
}

fn item_ids(s: &State, playlist: Id) -> Vec<Id> {
    let items = s.library.playlist_items(playlist).iter();
    items.map(|item| item.id).collect()
}

fn shift(s: &State, playlist: Id, moving: Vec<Id>, up: bool) {
    let all = item_ids(s, playlist);
    let is_moving = |id: &Id| moving.contains(id);
    let (Some(first), Some(last)) = (
        all.iter().position(is_moving),
        all.iter().rposition(is_moving),
    ) else {
        return;
    };
    if (up && first == 0) || (!up && last + 1 == all.len()) {
        return;
    }
    let rest: Vec<Id> = all.iter().copied().filter(|id| !is_moving(id)).collect();
    let at = if up {
        first - 1
    } else {
        (last + 2 - moving.len()).min(rest.len())
    };
    let after = at.checked_sub(1).map(|index| rest[index]);
    move_after(s, playlist, moving, after);
}

pub fn item_entries(playlist: Id, item: Id) -> Vec<Entry> {
    vec![
        Entry::new(
            Icon::ArrowUp,
            "Move up",
            move |s: &mut State, _: &mut Tx| {
                shift(s, playlist, vec![item], true);
            },
        ),
        Entry::new(
            Icon::ArrowDown,
            "Move down",
            move |s: &mut State, _: &mut Tx| shift(s, playlist, vec![item], false),
        ),
        Entry::new(
            Icon::Close,
            "Remove from playlist",
            move |s: &mut State, _: &mut Tx| remove_items(s, playlist, vec![item]),
        )
        .danger(),
    ]
}

pub fn sortable(line: El, playlist: Id, item: Id) -> El {
    line.draggable(move |_: &State| {
        Some(DragPayload::new(DraggedItem {
            list: Some(playlist),
            item,
        }))
    })
    .on_payload_hover(move |s: &mut State, hover: &PayloadHover, _: &mut Tx| {
        s.pages.hover_sort(item, hover);
    })
    .on_payload_drop_as(move |s: &mut State, dragged: &DraggedItem, _, _: &mut Tx| {
        s.pages.sort_target = None;
        if dragged.list == Some(playlist) && dragged.item != item {
            drop_on(s, playlist, dragged.item, item);
        }
    })
}

fn drop_on(s: &State, playlist: Id, dragged: Id, target: Id) {
    let all = item_ids(s, playlist);
    let moving: Vec<Id> = if s.pages.is_selected(dragged) {
        let chosen = s.pages.selected(&all);
        chosen.into_iter().map(|index| all[index]).collect()
    } else {
        vec![dragged]
    };
    let position = |id: Id| all.iter().position(|item| *item == id);
    let (Some(from), Some(to)) = (position(dragged), position(target)) else {
        return;
    };
    let before = if from < to { to + 1 } else { to };
    let after = all[..before]
        .iter()
        .rev()
        .find(|id| !moving.contains(id))
        .copied();
    move_after(s, playlist, moving, after);
}

pub fn drop_zone(page: El, playlist: Id) -> El {
    page.on_payload_drop_as(
        move |s: &mut State, dragged: &DraggedTracks, _, _: &mut Tx| {
            add_tracks(s, playlist, dragged.0.clone());
        },
    )
}

impl State {
    fn edit_playlist(&mut self) -> &mut Editing {
        if let Route::Playlist(id) = self.route
            && self.pages.playlist.id != Some(id)
            && let Some(playlist) = self.library.playlist(id)
        {
            self.pages.playlist = Editing {
                id: Some(id),
                name: TextEdit::new(playlist.name.clone()),
                description: TextEdit::new(playlist.description.clone()),
            };
        }
        &mut self.pages.playlist
    }

    fn save_playlist(&mut self) {
        let Some(id) = self.pages.playlist.id else {
            return;
        };
        let editing = &self.pages.playlist;
        let name = editing.name.text.trim().to_owned();
        let description = editing.description.text.trim().to_owned();
        self.pages.playlist.reset();
        let Some(playlist) = self.library.playlist(id) else {
            return;
        };
        if name.is_empty() || (name == playlist.name && description == playlist.description) {
            return;
        }
        let body = json!({ "name": name, "description": description });
        let path = format!("playlists/{id}");
        send(self, Method::Patch, path, Some(body), None);
    }
}

fn inline_field(
    p: &Palette,
    key: &'static str,
    edit: &TextEdit,
    style: rune::tok::TextStyle,
    placeholder: &str,
    lens: fn(&mut State) -> &mut TextEdit,
) -> El {
    text_input(edit, style)
        .key(key)
        .label(placeholder)
        .placeholder(placeholder, p.wash(0.7))
        .color(p.foreground)
        .caret(p.foreground, p.primary.alpha(0.5))
        .w_full()
        .mx(-4.0)
        .px(4.0)
        .radius(RADIUS_SMALL)
        .hover_fill(p.wash(0.08))
        .focus_fill(p.wash(0.08))
        .on_edit(lens)
        .on_submit(|_: &mut State, tx: &mut Tx| tx.blur())
        .on_focus_change(|s: &mut State, focused, _: &mut Tx| {
            if focused {
                s.edit_playlist();
            } else {
                s.save_playlist();
            }
        })
}

pub fn view(s: &State, base: &Palette, id: Id, frame: Frame) -> Page {
    let Some(playlist) = s.library.playlist(id) else {
        let missing = not_found(
            base,
            "Playlist not found",
            Route::Playlists,
            "Back to playlists",
        );
        return Page::plain(base, "", vec![missing]);
    };
    let artwork = playlist_artwork(s, id);
    let p = Palette::inked(base.dark, s.tone(artwork, &playlist.name));
    let ids = s.library.playlist_tracks(id);
    let items = item_ids(s, id);
    let editing = &s.pages.playlist;
    let shown = if editing.id == Some(id) {
        (editing.name.clone(), editing.description.clone())
    } else {
        (
            TextEdit::new(playlist.name.clone()),
            TextEdit::new(playlist.description.clone()),
        )
    };
    let size = title_size(&playlist.name, frame.width);
    let heading = col()
        .w_full()
        .child(inline_field(
            &p,
            "playlist-name",
            &shown.0,
            poster(size),
            "Playlist name",
            |s| &mut s.edit_playlist().name,
        ))
        .child(
            inline_field(
                &p,
                "playlist-description",
                &shown.1,
                theme::BODY,
                "Add a description",
                |s| &mut s.edit_playlist().description,
            )
            .min_h(24.0)
            .mt(4.0),
        );
    let meta = vec![
        detail(&p, count(ids.len(), "track")),
        dot(&p),
        detail(&p, long_time(duration(s, &ids))),
    ];
    let mut actions: Vec<El> = play_buttons(&p, &ids, &playlist.name).into();
    actions.push(download_button(s, &p, Pin::Playlist(id)));
    actions.push(
        icon_button(
            &p,
            "delete-playlist",
            Icon::Trash.draw(ICON).color(p.foreground),
            "Delete playlist",
            Variant::Ghost,
        )
        .on_press(move |s: &mut State| s.dialog = Some(Dialog::DeletePlaylist(id))),
    );
    let cover_size = cover_size(frame.width);
    let head = header(
        &p,
        frame.width,
        cover(s, &p, artwork, &playlist.name, cover_size),
        false,
        heading,
        meta,
        actions,
    );
    let head = with_menu(head, move |s| Item::Playlist(id).entries(s));
    let mut content = vec![head];
    if ids.is_empty() {
        content.push(empty_state(
            &p,
            Some(Icon::ListMusic),
            "No tracks yet",
            "Use Add to playlist in any track's menu, or drag tracks onto the playlist.",
            None,
        ));
    } else {
        let list = TrackList {
            items: items.clone().into(),
            kind: Kind::Playlist(id),
            selectable: true,
            ..TrackList::new("playlist-tracks", ids, &playlist.name, p, frame.width)
        };
        content.push(list.view(s));
        let chosen: Vec<Id> = s
            .pages
            .selected(&items)
            .into_iter()
            .map(|index| items[index])
            .collect();
        if !chosen.is_empty() {
            let tools = selection_tools(&p, id, &chosen);
            content.push(selection_bar(&p, chosen.len(), tools));
        }
    }
    Page::tinted(p, &playlist.name, content)
}

fn selection_tools(p: &Palette, playlist: Id, chosen: &[Id]) -> Vec<El> {
    let shifter = |icon: Icon, label: &str, up: bool| {
        let moving = chosen.to_vec();
        icon_button(
            p,
            format!("selection-{label}"),
            icon.draw(ICON).color(p.foreground),
            label,
            Variant::Ghost,
        )
        .on_press(move |s: &mut State| shift(s, playlist, moving.clone(), up))
    };
    let removed = chosen.to_vec();
    vec![
        shifter(Icon::ArrowUp, "Move up", true),
        shifter(Icon::ArrowDown, "Move down", false),
        Button::new("Remove")
            .icon(Icon::Trash)
            .variant(Variant::Ghost)
            .size(Size::Small)
            .ink(p.danger)
            .build(p, "selection-remove")
            .on_press(move |s: &mut State| remove_items(s, playlist, removed.clone())),
    ]
}
