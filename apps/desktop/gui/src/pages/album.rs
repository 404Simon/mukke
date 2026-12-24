use mukke_api::Id;
use mukke_api::entities::LikeKind;
use mukke_desktop_core::protocol::Pin;
use rune::{Cursor, El, Tx, text};

use super::Page;
use super::collection::{cover_size, detail, dot, header, title};
use crate::cards::{Item, duration};
use crate::format::{count, long_time};
use crate::icons::Icon;
use crate::menu::{Anchor, Menu, with_menu};
use crate::shell::{Frame, not_found};
use crate::state::{Route, State};
use crate::theme::{self, ICON, Palette};
use crate::tracks::{Kind, TrackList, like_button, start_radio};
use crate::widgets::{Button, Size, Variant, cover, icon_button};

pub fn play_buttons(p: &Palette, ids: &[Id], label: &str) -> [El; 2] {
    let (play, shuffle) = (ids.to_vec(), ids.to_vec());
    let (play_label, shuffle_label) = (label.to_owned(), label.to_owned());
    [
        Button::new("Play")
            .icon(Icon::Play)
            .filled()
            .size(Size::Large)
            .enabled(!ids.is_empty())
            .build(p, "collection-play")
            .on_press(move |s: &mut State| s.play(play.clone(), 0, play_label.clone())),
        Button::new("Shuffle")
            .icon(Icon::Shuffle)
            .variant(Variant::Outline)
            .size(Size::Large)
            .enabled(!ids.is_empty())
            .build(p, "collection-shuffle")
            .on_press(move |s: &mut State| s.shuffle(shuffle.clone(), shuffle_label.clone())),
    ]
}

pub fn radio_button(s: &State, p: &Palette, ids: &[Id], title: &str) -> Option<El> {
    if !s.connection.similar || ids.is_empty() {
        return None;
    }
    let (ids, title) = (ids.to_vec(), title.to_owned());
    Some(
        icon_button(
            p,
            "collection-radio",
            Icon::Radio.draw(ICON).color(p.foreground),
            "Start radio",
            Variant::Ghost,
        )
        .on_press(move |s: &mut State| start_radio(s, ids.clone(), &title)),
    )
}

pub fn download_button(s: &State, p: &Palette, pin: Pin) -> El {
    let pinned = s.is_pinned(pin);
    let (icon, label, ink) = if pinned {
        (Icon::Downloaded, "Remove download", p.tint)
    } else {
        (Icon::Download, "Download", p.foreground)
    };
    icon_button(
        p,
        "collection-download",
        icon.draw(ICON).color(ink),
        label,
        Variant::Ghost,
    )
    .on_press(move |s: &mut State| s.toggle_pin(pin))
}

pub fn view(s: &State, base: &Palette, id: Id, frame: Frame) -> Page {
    let Some(album) = s.library.album(id) else {
        let missing = not_found(base, "Album not found", Route::Albums, "Back to albums");
        return Page::plain(base, "", vec![missing]);
    };
    let tone = s.tone(album.artwork_id, &album.title);
    let p = Palette::inked(base.dark, tone);
    let ids = s.library.album_tracks(id).to_vec();
    let artist = album.artist_id;
    let mut meta = vec![
        text(s.library.artist_name(artist).to_owned())
            .key("album-artist")
            .role("link")
            .min_h(24.0)
            .font(theme::BODY_STRONG)
            .color(p.foreground)
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut State, tx: &mut Tx| s.open(Route::Artist(artist), tx)),
    ];
    if let Some(year) = album.year {
        meta.extend([dot(&p), detail(&p, year.to_string())]);
    }
    meta.extend([
        dot(&p),
        detail(&p, count(ids.len(), "track")),
        dot(&p),
        detail(&p, long_time(duration(s, &ids))),
    ]);
    let mut actions: Vec<El> = play_buttons(&p, &ids, &album.title).into();
    if !s.is_guest() {
        let liked = s.library.is_liked(LikeKind::Album, id);
        actions.push(like_button(&p, "album-like", LikeKind::Album, id, liked));
    }
    actions.extend(radio_button(s, &p, &ids, &album.title));
    actions.push(download_button(s, &p, Pin::Album(id)));
    actions.push(
        icon_button(
            &p,
            "album-actions",
            Icon::More.draw(ICON).color(p.foreground),
            "Album actions",
            Variant::Ghost,
        )
        .on_press(move |s: &mut State| {
            let entries = Item::Album(id).entries(s);
            s.menu = Some(Menu::new(
                Anchor::Below("album-actions".to_owned()),
                entries,
            ));
        }),
    );
    let size = cover_size(frame.width);
    let list = TrackList {
        kind: Kind::Album,
        ..TrackList::new("album-tracks", ids, &album.title, p, frame.width)
    };
    Page::tinted(
        p,
        &album.title,
        vec![
            with_menu(
                header(
                    &p,
                    frame.width,
                    cover(s, &p, album.artwork_id, &album.title, size),
                    false,
                    title(&p, &album.title, frame.width),
                    meta,
                    actions,
                ),
                move |s| Item::Album(id).entries(s),
            ),
            list.view(s),
        ],
    )
}
