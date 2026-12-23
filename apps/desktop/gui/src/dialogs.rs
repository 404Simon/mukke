use mukke_api::Id;
use mukke_api::entities::Playlist;
use mukke_desktop_core::protocol::{Method, Request};
use rune::{Align, El, TextEdit, Transition, Tx, col, el, row, text};
use serde_json::json;

use crate::format::count;
use crate::icons::Icon;
use crate::ingest;
use crate::pages::playlist;
use crate::palette::shortcuts;
use crate::state::{Route, State};
use crate::theme::{self, ICON, Palette, RADIUS_PAGE, poster};
use crate::widgets::{Button, Variant, field, icon_button, keycap, shadow};

const WIDTH: f32 = 448.0;
const WIDE: f32 = 576.0;

pub enum Dialog {
    NewPlaylist {
        name: Box<TextEdit>,
        tracks: Vec<Id>,
    },
    DeletePlaylist(Id),
    IngestAlbum,
    Shortcuts,
    Logout,
}

impl Dialog {
    pub fn new_playlist(tracks: Vec<Id>, tx: &mut Tx) -> Self {
        tx.focus_when_shown("new-playlist-name", false);
        Self::NewPlaylist {
            name: Box::default(),
            tracks,
        }
    }

    pub fn view(&self, s: &State, p: &Palette) -> El {
        let (width, content) = match self {
            Self::NewPlaylist { name, .. } => (WIDTH, new_playlist(p, name)),
            Self::DeletePlaylist(id) => (WIDTH, delete_playlist(s, p, *id)),
            Self::IngestAlbum => (WIDE, ingest::album_dialog(s, p)),
            Self::Shortcuts => (WIDTH, shortcut_list(p)),
            Self::Logout => (WIDTH, logout(p)),
        };
        overlay()
            .key("dialog")
            .center()
            .child(
                panel(p)
                    .role("dialog")
                    .w(width)
                    .padding(20.0)
                    .transition(Transition::offset(0.0, 16.0).combined(Transition::opacity()))
                    .child(content),
            )
            .modal(true, |s: &mut State| s.dialog = None)
    }
}

pub fn overlay() -> El {
    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(rune::Color::BLACK.alpha(0.6))
}

pub fn panel(p: &Palette) -> El {
    col()
        .radius(RADIUS_PAGE)
        .fill(p.popover)
        .box_shadow(shadow(p.dark, true))
}

fn title(p: &Palette, content: &str) -> El {
    text(content)
        .role("heading")
        .font(poster(30.0))
        .color(p.foreground)
}

fn description(p: &Palette, content: String) -> El {
    text(content)
        .font(theme::SMALL)
        .color(p.muted_foreground)
        .wrap()
}

fn cancel(p: &Palette) -> El {
    Button::new("Cancel")
        .variant(Variant::Outline)
        .build(p, "dialog-cancel")
        .on_press(|s: &mut State| s.dialog = None)
}

fn buttons(p: &Palette, confirm: El) -> El {
    row()
        .w_full()
        .mt(20.0)
        .gap(8.0)
        .justify_end()
        .child(cancel(p))
        .child(confirm)
}

fn new_playlist(p: &Palette, name: &TextEdit) -> El {
    col()
        .w_full()
        .child(title(p, "New playlist"))
        .child(
            field(p, name, "new-playlist-name", "Name")
                .mt(16.0)
                .on_edit_opt(|s: &mut State| match &mut s.dialog {
                    Some(Dialog::NewPlaylist { name, .. }) => Some(name.as_mut()),
                    _ => None,
                })
                .on_submit(|s: &mut State, tx: &mut Tx| create_playlist(s, tx)),
        )
        .child(buttons(
            p,
            Button::new("Create")
                .enabled(!name.text.trim().is_empty())
                .build(p, "create-playlist")
                .on_press(|s: &mut State, tx: &mut Tx| create_playlist(s, tx)),
        ))
}

fn create_playlist(s: &mut State, _: &mut Tx) {
    let Some(Dialog::NewPlaylist { name, tracks }) = &s.dialog else {
        return;
    };
    let (name, tracks) = (name.text.trim().to_owned(), tracks.clone());
    if name.is_empty() {
        return;
    }
    s.dialog = None;
    s.link().call(
        Method::Post,
        "playlists",
        Some(json!({ "name": name })),
        move |s: &mut State, created: Result<Playlist, String>, tx| match created {
            Ok(created) if tracks.is_empty() => s.open(Route::Playlist(created.id), tx),
            Ok(created) => playlist::add_tracks(s, created.id, tracks),
            Err(message) => s.toast(message, tx),
        },
    );
}

fn delete_playlist(s: &State, p: &Palette, id: Id) -> El {
    let name = s
        .library
        .playlist(id)
        .map_or("The playlist", |playlist| playlist.name.as_str());
    let tracks = count(s.library.playlist_items(id).len(), "track");
    col()
        .w_full()
        .gap(8.0)
        .child(title(p, "Delete playlist?"))
        .child(description(
            p,
            format!("“{name}” and its {tracks} will be deleted. This cannot be undone."),
        ))
        .child(buttons(
            p,
            Button::new("Delete")
                .variant(Variant::Danger)
                .build(p, "confirm-delete")
                .on_press(move |s: &mut State, tx: &mut Tx| {
                    s.dialog = None;
                    playlist::delete(s, id, tx);
                }),
        ))
}

fn logout(p: &Palette) -> El {
    col()
        .w_full()
        .gap(8.0)
        .child(title(p, "Log out?"))
        .child(description(
            p,
            "Playback stops, and the downloads on this computer are deleted.".to_owned(),
        ))
        .child(buttons(
            p,
            Button::new("Log out")
                .variant(Variant::Danger)
                .build(p, "confirm-logout")
                .on_press(|s: &mut State| {
                    s.dialog = None;
                    s.link().tell(Request::Logout);
                }),
        ))
}

fn shortcut_list(p: &Palette) -> El {
    let rows = shortcuts().into_iter().map(|(keys, label)| {
        row()
            .h(36.0)
            .items_center()
            .justify_between()
            .child(text(label).font(theme::SMALL).color(p.foreground))
            .child(keycap(p, keys))
    });
    col()
        .w_full()
        .child(
            row()
                .items_center()
                .justify_between()
                .child(title(p, "Keyboard shortcuts").align(Align::Start))
                .child(
                    icon_button(
                        p,
                        "close-shortcuts",
                        Icon::Close.draw(ICON).color(p.foreground),
                        "Close",
                        Variant::Ghost,
                    )
                    .on_press(|s: &mut State| s.dialog = None),
                ),
        )
        .child(col().w_full().mt(8.0).children(rows))
}
