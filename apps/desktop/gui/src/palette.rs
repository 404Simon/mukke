use std::rc::Rc;

use mukke_api::Id;
use mukke_api::ingest::IngestKind;
use mukke_desktop_core::library::Hit;
use mukke_desktop_core::text::{matches, tokenize};
use rune::{
    Align, Cursor, El, Key, KeyEvent, ScrollSpec, TextEdit, Tx, col, el, row, text, text_input,
};

use crate::cards::{Item, playlist_artwork};
use crate::commands::COMMANDS;
use crate::dialogs::{overlay, panel};
use crate::icons::Icon;
use crate::ingest;
use crate::menu::{Anchor, Entries, Entry, Menu, with_menu};
use crate::pages::page_entries;
use crate::shell::SEARCH_TRIGGER;
use crate::state::{Route, State};
use crate::theme::{self, ICON, Palette, RADIUS, RADIUS_SMALL, ROW};
use crate::tracks::single_entries;
use crate::widgets::{cover, keycap};

const LIBRARY_HITS: usize = 12;
const PLAYLIST_HITS: usize = 12;
const WIDTH: f32 = 672.0;

type Run = Rc<dyn Fn(&mut State, &mut Tx)>;

#[derive(Default)]
pub struct CommandPalette {
    query: TextEdit,
    active: usize,
}

struct Choice {
    title: String,
    subtitle: String,
    icon: El,
    shortcut: Option<String>,
    run: Run,
    menu: Option<Entries>,
}

enum Line {
    Header(&'static str),
    Choice(Box<Choice>),
}

impl State {
    pub fn open_palette(&mut self, tx: &mut Tx) {
        if self.account.is_none() {
            return;
        }
        self.menu = None;
        self.palette = Some(CommandPalette::default());
        tx.focus_when_shown("palette-input", false);
    }

    pub fn toggle_palette(&mut self, tx: &mut Tx) {
        if self.palette.take().is_none() {
            self.open_palette(tx);
        }
    }
}

fn open(route: Route) -> Run {
    Rc::new(move |s, tx| s.open(route, tx))
}

fn badge(p: &Palette, icon: Icon) -> El {
    el().size(40.0, 40.0)
        .center()
        .radius(RADIUS_SMALL)
        .fill(p.wash(0.08))
        .child(icon.draw(ICON).color(p.foreground))
}

pub fn hit_entries(s: &State, hit: Hit) -> Entries {
    let data = s.library.data();
    let item = match hit {
        Hit::Track(index) => {
            let id = data.tracks[index].id;
            return Box::new(move |s| single_entries(s, id));
        }
        Hit::Album(index) => Item::Album(data.albums[index].id),
        Hit::Artist(index) => Item::Artist(data.artists[index].id),
    };
    Box::new(move |s| item.entries(s))
}

fn hit_choice(s: &State, p: &Palette, hit: Hit) -> Choice {
    let data = s.library.data();
    let image = |artwork: Option<Id>, title: &str| cover(s, p, artwork, title, 40.0);
    match hit {
        Hit::Track(index) => {
            let track = &data.tracks[index];
            let artists = s.library.artist_names(track);
            Choice {
                title: track.title.clone(),
                subtitle: format!("{artists} · {}", s.library.album_title(track)),
                icon: image(s.library.track_artwork(track), &track.title),
                shortcut: None,
                run: open(Route::Album(track.album_id)),
                menu: Some(hit_entries(s, hit)),
            }
        }
        Hit::Album(index) => {
            let album = &data.albums[index];
            let artist = s.library.artist_name(album.artist_id);
            Choice {
                title: album.title.clone(),
                subtitle: format!("Album by {artist}"),
                icon: image(album.artwork_id, &album.title),
                shortcut: None,
                run: open(Route::Album(album.id)),
                menu: Some(hit_entries(s, hit)),
            }
        }
        Hit::Artist(index) => {
            let artist = &data.artists[index];
            Choice {
                title: artist.name.clone(),
                subtitle: "Artist".to_owned(),
                icon: image(s.library.artist_artwork(artist), &artist.name).radius(20.0),
                shortcut: None,
                run: open(Route::Artist(artist.id)),
                menu: Some(hit_entries(s, hit)),
            }
        }
    }
}

fn page_choices(s: &State, p: &Palette, tokens: &[String]) -> Vec<Line> {
    let mut choices = Vec::new();
    let mut add = |icon: Icon, label: String, subtitle: &str, run: Run| {
        if matches(&format!("{label} {subtitle}"), tokens) {
            choices.push(Line::Choice(Box::new(Choice {
                title: label,
                subtitle: subtitle.to_owned(),
                icon: badge(p, icon),
                shortcut: None,
                run,
                menu: None,
            })));
        }
    };
    if s.pages.is_selecting() {
        let clear = Rc::new(|s: &mut State, _: &mut Tx| s.pages.clear_selection());
        add(Icon::Close, "Clear selection".to_owned(), "Tracks", clear);
    }
    let (page, entries) = page_entries(s).unwrap_or_default();
    for entry in entries {
        match entry {
            Entry::Item {
                icon, label, run, ..
            } => add(icon.unwrap_or(Icon::Command), label, &page, run),
            Entry::Submenu {
                icon,
                label,
                entries,
            } => {
                let run = Rc::new(move |s: &mut State, _: &mut Tx| {
                    let anchor = Anchor::Below(SEARCH_TRIGGER.to_owned());
                    s.menu = Some(Menu::new(anchor, entries.clone()));
                });
                add(icon, label, &page, run);
            }
            Entry::Label(_) | Entry::Separator => {}
        }
    }
    choices
}

impl CommandPalette {
    fn lines(&self, s: &State, p: &Palette) -> Vec<Line> {
        let query = self.query.text.trim();
        let tokens = tokenize(query);
        let mut lines = Vec::new();
        let hits = if query.is_empty() {
            Vec::new()
        } else {
            s.index().search(&s.library, query, LIBRARY_HITS)
        };
        if !hits.is_empty() {
            lines.push(Line::Header("Library"));
            lines.extend(
                hits.into_iter()
                    .map(|hit| Line::Choice(Box::new(hit_choice(s, p, hit)))),
            );
            let wanted = query.to_owned();
            lines.push(Line::Choice(Box::new(Choice {
                title: "Show all results".to_owned(),
                subtitle: String::new(),
                icon: badge(p, Icon::Search),
                shortcut: None,
                run: Rc::new(move |s, tx| {
                    s.pages.search = TextEdit::new(wanted.clone());
                    s.open(Route::Search, tx);
                }),
                menu: None,
            })));
        }
        let playlists: Vec<Line> = s
            .library
            .playlists()
            .into_iter()
            .filter(|playlist| matches(&playlist.name, &tokens))
            .take(PLAYLIST_HITS)
            .map(|playlist| {
                Line::Choice(Box::new(Choice {
                    title: playlist.name.clone(),
                    subtitle: if playlist.description.is_empty() {
                        "Playlist".to_owned()
                    } else {
                        playlist.description.clone()
                    },
                    icon: cover(s, p, playlist_artwork(s, playlist.id), &playlist.name, 40.0),
                    shortcut: None,
                    run: open(Route::Playlist(playlist.id)),
                    menu: Some(Box::new({
                        let item = Item::Playlist(playlist.id);
                        move |s| item.entries(s)
                    })),
                }))
            })
            .collect();
        if !playlists.is_empty() {
            lines.push(Line::Header("Playlists"));
            lines.extend(playlists);
        }
        let actions = page_choices(s, p, &tokens);
        if !actions.is_empty() {
            lines.push(Line::Header("This page"));
            lines.extend(actions);
        }
        let commands: Vec<Line> = COMMANDS
            .iter()
            .filter(|command| command.for_guests || !s.is_guest())
            .filter(|command| matches(&command.description(), &tokens))
            .filter_map(|command| {
                let run = command.run.app()?;
                Some(Line::Choice(Box::new(Choice {
                    title: command.title.to_owned(),
                    subtitle: command.section.to_owned(),
                    icon: badge(p, command.icon),
                    shortcut: s.keymap.label(command),
                    run: Rc::new(run),
                    menu: None,
                })))
            })
            .collect();
        if !commands.is_empty() {
            lines.push(Line::Header("Commands"));
            lines.extend(commands);
        }
        if !query.is_empty() && !s.is_guest() {
            lines.push(Line::Header("Add music"));
            for (noun, icon, kind) in [
                ("song", Icon::Music, IngestKind::Song),
                ("album", Icon::Albums, IngestKind::Album),
            ] {
                let wanted = query.to_owned();
                lines.push(Line::Choice(Box::new(Choice {
                    title: format!("Download {noun} “{query}”"),
                    subtitle: String::new(),
                    icon: badge(p, icon),
                    shortcut: None,
                    run: Rc::new(move |s, tx| ingest::find(s, &wanted, kind, tx)),
                    menu: None,
                })));
            }
        }
        lines
    }

    pub fn view(&self, s: &State, p: &Palette, width: f32, height: f32) -> El {
        let panel_width = WIDTH.min(width * 0.94);
        let list_height = 480.0_f32.min(height * 0.6);
        let mut index = 0;
        let rows: Vec<El> = self
            .lines(s, p)
            .into_iter()
            .map(|line| match line {
                Line::Header(label) => row().h(36.0).px(10.0).pb(6.0).items_end().child(
                    text(label)
                        .font(theme::SMALL_STRONG)
                        .color(p.muted_foreground),
                ),
                Line::Choice(choice) => {
                    let element = choice_row(p, *choice, index, self.active == index);
                    index += 1;
                    element
                }
            })
            .collect();
        let empty = rows.is_empty();
        let list = col()
            .key("palette-list")
            .w_full()
            .h(list_height)
            .padding(8.0)
            .scroll(ScrollSpec::default());
        let list = if empty {
            list.center().child(
                text(format!("No results for “{}”", self.query.text))
                    .font(theme::SMALL)
                    .color(p.muted_foreground),
            )
        } else {
            list.child(col().w_full().children(rows))
        };
        let input = row()
            .w_full()
            .h(64.0)
            .px(20.0)
            .gap(12.0)
            .items_center()
            .child(Icon::Search.draw(20.0).color(p.muted_foreground))
            .child(
                text_input(&self.query, theme::LARGE)
                    .key("palette-input")
                    .label("Search library, playlists and commands")
                    .placeholder("Search music, playlists and commands", p.muted_foreground)
                    .color(p.foreground)
                    .caret(p.foreground, p.primary.alpha(0.5))
                    .single_line()
                    .grow(1.0)
                    .align_y(Align::Center)
                    .no_focus_ring()
                    .on_edit_opt(|s: &mut State| {
                        s.palette.as_mut().map(|palette| &mut palette.query)
                    })
                    .on_input_change(|s: &mut State, tx: &mut Tx| {
                        if let Some(palette) = &mut s.palette {
                            palette.active = 0;
                        }
                        tx.scroll_to_instant("palette-list", 0.0, 0.0);
                    })
                    .on_input_key(|s: &mut State, event: &KeyEvent, tx: &mut Tx| {
                        s.palette_key(event, tx)
                    }),
            );
        let line = || el().w_full().h(1.0).fill(p.wash(0.1));
        let hint = |keys: &[&str], label: &str| {
            row()
                .gap(6.0)
                .items_center()
                .children(keys.iter().map(|key| keycap(p, key)))
                .child(text(label).font(theme::TINY).color(p.muted_foreground))
        };
        let footer = row()
            .w_full()
            .h(40.0)
            .px(16.0)
            .items_center()
            .justify_between()
            .child(hint(&["↑", "↓"], "navigate"))
            .child(hint(&["Enter"], "run"))
            .child(hint(&["Esc"], "close"));
        overlay()
            .key("palette")
            .items_center()
            .justify_start()
            .child(
                panel(p)
                    .role("dialog")
                    .label("Command palette")
                    .w(panel_width)
                    .absolute((width - panel_width) / 2.0, height * 0.1 + 16.0)
                    .modal(true, |s: &mut State| s.palette = None)
                    .child(input)
                    .child(line())
                    .child(list)
                    .child(line())
                    .child(footer),
            )
    }
}

fn choice_row(p: &Palette, choice: Choice, index: usize, active: bool) -> El {
    let run = choice.run;
    let mut names = col().grow(1.0).shrink().child(
        text(choice.title.clone())
            .font(theme::BODY_MEDIUM)
            .color(p.foreground)
            .truncate(),
    );
    if !choice.subtitle.is_empty() {
        names = names.child(
            text(choice.subtitle)
                .font(theme::SMALL)
                .color(p.muted_foreground)
                .truncate(),
        );
    }
    let mut element = row()
        .key(format!("choice-{index}"))
        .role("option")
        .label(choice.title)
        .a11y_selected(active)
        .w_full()
        .h(ROW)
        .px(10.0)
        .gap(12.0)
        .items_center()
        .radius(RADIUS)
        .cursor(Cursor::Pointer)
        .fill(p.wash(if active { 0.1 } else { 0.0 }))
        .hover_fill(p.wash(0.1))
        .child(choice.icon)
        .child(names);
    if let Some(shortcut) = choice.shortcut {
        element = element.child(keycap(p, &shortcut));
    }
    let element = element.on_press(move |s: &mut State, tx: &mut Tx| {
        s.palette = None;
        run(s, tx);
    });
    match choice.menu {
        Some(entries) => with_menu(element, entries),
        None => element,
    }
}

impl State {
    fn palette_key(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        let Some(palette) = &self.palette else {
            return false;
        };
        let p = Palette::base(true);
        let mut choices: Vec<Choice> = palette
            .lines(self, &p)
            .into_iter()
            .filter_map(|line| match line {
                Line::Choice(choice) => Some(*choice),
                Line::Header(_) => None,
            })
            .collect();
        let (active, total) = (palette.active, choices.len());
        let target = match event.key {
            Key::Down if total > 0 => (active + 1) % total,
            Key::Up if total > 0 => (active + total - 1) % total,
            Key::Enter => {
                if active < total {
                    let choice = choices.swap_remove(active);
                    self.palette = None;
                    (choice.run)(self, tx);
                }
                return true;
            }
            _ => return false,
        };
        if let Some(palette) = &mut self.palette {
            palette.active = target;
        }
        tx.scroll_into_view(format!("choice-{target}"));
        true
    }
}
