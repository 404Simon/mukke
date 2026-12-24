use mukke_api::Id;
use mukke_api::entities::Playlist;
use mukke_desktop_core::protocol::{KeyProfile, Method, Request};
use rune::{Align, El, Key, KeyEvent, ScrollSpec, TextEdit, Transition, Tx, col, el, row, text};
use serde_json::json;

use crate::commands::{COMMANDS, Command};
use crate::format::count;
use crate::icons::Icon;
use crate::ingest;
use crate::keys::{chords, matches_shortcut, set_chords};
use crate::menu::{Anchor, Entry, Menu};
use crate::pages::admin::dialogs::AdminDialog;
use crate::pages::playlist;
use crate::state::{Route, State};
use crate::theme::{self, CONTROL, ICON, Palette, RADIUS_PAGE, poster};
use crate::widgets::{
    Button, Size, Variant, field, icon_button, keycap, pressable, search_field, select, shadow,
};

const WIDTH: f32 = 448.0;
const WIDE: f32 = 576.0;
pub const SHORTCUT_SEARCH: &str = "shortcut-search";

pub enum Dialog {
    NewPlaylist {
        name: Box<TextEdit>,
        tracks: Vec<Id>,
    },
    DeletePlaylist(Id),
    IngestAlbum,
    Admin(Box<AdminDialog>),
    Shortcuts(Box<TextEdit>),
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

    pub fn view(&self, s: &State, p: &Palette, height: f32) -> El {
        let (width, content) = match self {
            Self::NewPlaylist { name, .. } => (WIDTH, new_playlist(p, name)),
            Self::DeletePlaylist(id) => (WIDTH, delete_playlist(s, p, *id)),
            Self::IngestAlbum => (WIDE, ingest::album_dialog(s, p)),
            Self::Admin(dialog) => (WIDTH, dialog.view(s, p)),
            Self::Shortcuts(search) => (WIDE, shortcut_list(s, p, search, height)),
            Self::Logout => (WIDTH, logout(p)),
        };
        overlay().key("dialog").center().child(
            panel(p)
                .role("dialog")
                .w(width)
                .max_w_frac(0.94)
                .padding(20.0)
                .transition(Transition::offset(0.0, 16.0).combined(Transition::opacity()))
                .modal(true, |s: &mut State| {
                    s.dialog = None;
                    s.recording = None;
                })
                .child(content),
        )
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

pub fn title(p: &Palette, content: &str) -> El {
    text(content)
        .role("heading")
        .font(poster(30.0))
        .color(p.foreground)
}

pub fn description(p: &Palette, content: String) -> El {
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

pub fn buttons(p: &Palette, confirm: El) -> El {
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

pub fn profile_name(profile: KeyProfile) -> &'static str {
    match profile {
        KeyProfile::Standard => "Standard",
        KeyProfile::Vim => "Vim",
    }
}

pub fn profile_select(s: &State, p: &Palette) -> El {
    const KEY: &str = "key-profile";
    let now = s.settings.keys.profile;
    select(p, KEY, "Key profile", profile_name(now)).on_press(move |s: &mut State| {
        let entries = [KeyProfile::Standard, KeyProfile::Vim]
            .into_iter()
            .map(|profile| {
                Entry::choice(profile_name(profile), profile == now, move |s, _| {
                    s.change_keys(|keys| keys.profile = profile);
                })
            })
            .collect();
        s.menu = Some(Menu::new(Anchor::Below(KEY.to_owned()), entries));
    })
}

fn shortcut_list(s: &State, p: &Palette, search: &TextEdit, height: f32) -> El {
    let keys = &s.settings.keys;
    let query = search.text.trim();
    let mut found = COMMANDS
        .iter()
        .filter(|command| s.allows(command) && matches_shortcut(keys, command, query))
        .peekable();
    let mut list = col().w_full().gap(2.0);
    if found.peek().is_none() {
        let message = format!("No shortcut matches “{query}”.");
        list = list.child(description(p, message).py(24.0).align(Align::Center));
    }
    let mut section = "";
    for command in found {
        if command.section != section {
            section = command.section;
            list = list.child(
                text(section)
                    .font(theme::SMALL_STRONG)
                    .color(p.muted_foreground)
                    .pt(12.0)
                    .pb(4.0),
            );
        }
        list = list.child(shortcut_row(s, p, command));
    }
    let customized = keys
        .changes
        .get(&keys.profile)
        .is_some_and(|changes| !changes.is_empty());
    let hint = if s.recording.is_some() {
        "Press the new keys, or Esc to cancel."
    } else {
        "Click a key to remove it, or + to add one."
    };
    let tools = row()
        .w_full()
        .mt(12.0)
        .gap(8.0)
        .items_center()
        .child(row().w(160.0).child(profile_select(s, p).grow(1.0)))
        .child(
            text(hint)
                .font(theme::SMALL)
                .color(p.muted_foreground)
                .wrap()
                .grow(1.0),
        )
        .child(
            Button::new("Reset all")
                .variant(Variant::Ghost)
                .size(Size::Small)
                .enabled(customized)
                .build(p, "reset-keys")
                .on_press(|s: &mut State| {
                    s.change_keys(|keys| {
                        keys.changes.remove(&keys.profile);
                    });
                }),
        );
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
        .child(shortcut_search(p, search).mt(12.0))
        .child(tools)
        .child(
            col()
                .key("shortcut-list")
                .w_full()
                .h((height - 268.0).clamp(160.0, 560.0))
                .scroll(ScrollSpec::default())
                .child(list),
        )
}

fn shortcut_search(p: &Palette, search: &TextEdit) -> El {
    let input = field(p, search, SHORTCUT_SEARCH, "Search shortcuts")
        .on_edit_opt(|s: &mut State| match &mut s.dialog {
            Some(Dialog::Shortcuts(search)) => Some(search.as_mut()),
            _ => None,
        })
        .on_input_key(
            |s: &mut State, event: &KeyEvent, _: &mut Tx| match &mut s.dialog {
                Some(Dialog::Shortcuts(search))
                    if event.key == Key::Escape && !search.text.is_empty() =>
                {
                    search.replace_text("");
                    true
                }
                _ => false,
            },
        );
    let hint = keycap(p, "/").pin(None, Some(8.0), Some(12.0), None);
    search_field(p, input, CONTROL).children(search.text.is_empty().then_some(hint))
}

fn shortcut_row(s: &State, p: &Palette, command: &'static Command) -> El {
    let keys = &s.settings.keys;
    let title = command.title;
    let recording = s.recording.is_some_and(|recorded| recorded.title == title);
    let is_changed = keys
        .changes
        .get(&keys.profile)
        .is_some_and(|changes| changes.contains_key(title));
    let caps = chords(keys, command).into_iter().map(|chord| {
        let label = chord.label();
        pressable(
            el().key(format!("key-{title}-{chord}"))
                .role("button")
                .label(format!("Remove {label} from {title}"))
                .min_w(24.0)
                .h(24.0)
                .center()
                .hover_brightness(1.3),
            true,
        )
        .child(keycap(p, &label))
        .on_press(move |s: &mut State| {
            s.change_keys(|keys| {
                let mut left = chords(keys, command);
                left.retain(|known| *known != chord);
                set_chords(keys, command, &left);
            });
        })
    });
    let small = |key: &str, icon: Icon, label: &str| {
        icon_button(
            p,
            format!("{key}-{title}"),
            icon.draw(14.0).color(p.muted_foreground),
            label,
            Variant::Ghost,
        )
        .size(28.0, 28.0)
    };
    let mut line = row().w_full().min_h(36.0).gap(6.0).items_center().child(
        text(title)
            .font(theme::SMALL)
            .color(p.foreground)
            .truncate()
            .grow(1.0),
    );
    if recording {
        line = line.child(text("Press a key").font(theme::SMALL).color(p.tint));
    }
    line = line.children(caps);
    if is_changed {
        line = line.child(
            small("reset", Icon::Retry, "Reset").on_press(move |s: &mut State| {
                s.change_keys(|keys| {
                    if let Some(changes) = keys.changes.get_mut(&keys.profile) {
                        changes.remove(title);
                    }
                });
            }),
        );
    }
    line.child(
        small("add", Icon::Plus, "Add a key")
            .on_press(move |s: &mut State| s.recording = Some(command)),
    )
}
