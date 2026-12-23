use std::rc::Rc;

use mukke_api::Id;
use mukke_api::realtime::QueueOp;
use mukke_desktop_core::library::Hit;
use mukke_desktop_core::protocol::Control;
use mukke_desktop_core::text::{fold, tokenize};
use rune::{
    Align, Cursor, El, Key, KeyEvent, ScrollSpec, TextEdit, Tx, col, el, row, text, text_input,
};

use crate::cards::playlist_artwork;
use crate::dialogs::{Dialog, overlay, panel};
use crate::icons::Icon;
use crate::state::{Panel, Route, State};
use crate::theme::{self, ICON, Palette, RADIUS, RADIUS_SMALL, ROW};
use crate::widgets::{cover, keycap};
use crate::{ingest, queue};

const LIBRARY_HITS: usize = 12;
const PLAYLIST_HITS: usize = 12;
const WIDTH: f32 = 672.0;
const SEEK_MS: i64 = 5000;

type Run = Rc<dyn Fn(&mut State, &mut Tx)>;

#[derive(Default)]
pub struct CommandPalette {
    query: TextEdit,
    active: usize,
}

struct Command {
    title: &'static str,
    section: &'static str,
    keywords: &'static str,
    icon: Icon,
    shortcut: Option<&'static str>,
    for_guests: bool,
    run: fn(&mut State, &mut Tx),
}

struct Choice {
    title: String,
    subtitle: String,
    icon: El,
    shortcut: Option<&'static str>,
    run: Run,
}

enum Line {
    Header(&'static str),
    Choice(Box<Choice>),
}

const fn command(
    section: &'static str,
    title: &'static str,
    keywords: &'static str,
    icon: Icon,
    shortcut: Option<&'static str>,
    run: fn(&mut State, &mut Tx),
) -> Command {
    Command {
        title,
        section,
        keywords,
        icon,
        shortcut,
        for_guests: true,
        run,
    }
}

const fn members(mut command: Command) -> Command {
    command.for_guests = false;
    command
}

const COMMANDS: &[Command] = &[
    command(
        "Player",
        "Play or pause",
        "resume",
        Icon::Play,
        Some("P"),
        |s, _| {
            s.control(Control::Toggle);
        },
    ),
    command(
        "Player",
        "Next track",
        "skip",
        Icon::SkipForward,
        Some(">"),
        |s, _| {
            s.control(Control::Next);
        },
    ),
    command(
        "Player",
        "Previous track",
        "back",
        Icon::SkipBack,
        Some("<"),
        |s, _| {
            s.control(Control::Previous);
        },
    ),
    command(
        "Player",
        "Seek forward 5 seconds",
        "skip jump",
        Icon::SkipForward,
        Some("F"),
        |s, _| s.control(Control::SeekBy(SEEK_MS)),
    ),
    command(
        "Player",
        "Seek back 5 seconds",
        "rewind jump",
        Icon::SkipBack,
        Some("B"),
        |s, _| s.control(Control::SeekBy(-SEEK_MS)),
    ),
    command(
        "Player",
        "Toggle shuffle",
        "random mix",
        Icon::Shuffle,
        Some("X"),
        |s, _| {
            s.toggle_shuffle();
        },
    ),
    command(
        "Player",
        "Cycle repeat mode",
        "loop",
        Icon::Repeat,
        Some("Z"),
        |s, _| {
            s.cycle_repeat();
        },
    ),
    command(
        "Player",
        "Toggle eternal mode",
        "endless infinite loop",
        Icon::Infinity,
        Some("E"),
        |s, _| s.toggle_eternal(),
    ),
    command(
        "Player",
        "Mute or unmute",
        "volume",
        Icon::VolumeOff,
        Some("M"),
        |s, _| {
            s.toggle_mute();
        },
    ),
    command(
        "Player",
        "Open full player",
        "now playing cover",
        Icon::Maximize,
        None,
        |s, _| s.open_now_playing(),
    ),
    command(
        "Player",
        "Open queue",
        "up next panel",
        Icon::ListMusic,
        None,
        |s, _| {
            s.show_panel(Panel::Queue);
        },
    ),
    command(
        "Player",
        "Open lyrics",
        "words text",
        Icon::Mic,
        None,
        |s, _| {
            s.show_panel(Panel::Lyrics);
        },
    ),
    command(
        "Player",
        "Open beat map",
        "eternal",
        Icon::BeatMap,
        None,
        |s, _| {
            s.show_panel(Panel::BeatMap);
        },
    ),
    command(
        "Player",
        "Remove current track from queue",
        "delete",
        Icon::Close,
        None,
        |s, _| {
            remove_current(s);
        },
    ),
    command(
        "Player",
        "Clear queue",
        "empty",
        Icon::Close,
        None,
        |s, _| {
            queue::clear(s);
        },
    ),
    command(
        "Navigation",
        "Go to home",
        "start",
        Icon::Home,
        None,
        |s, tx| {
            s.open(Route::Home, tx);
        },
    ),
    command(
        "Navigation",
        "Go to albums",
        "",
        Icon::Albums,
        None,
        |s, tx| {
            s.open(Route::Albums, tx);
        },
    ),
    command(
        "Navigation",
        "Go to artists",
        "",
        Icon::Mic,
        None,
        |s, tx| {
            s.open(Route::Artists, tx);
        },
    ),
    command(
        "Navigation",
        "Go to tracks",
        "songs",
        Icon::Music,
        None,
        |s, tx| {
            s.open(Route::Tracks, tx);
        },
    ),
    members(command(
        "Navigation",
        "Go to playlists",
        "",
        Icon::ListMusic,
        None,
        |s, tx| {
            s.open(Route::Playlists, tx);
        },
    )),
    members(command(
        "Navigation",
        "Go to liked",
        "favorites",
        Icon::Heart,
        None,
        |s, tx| {
            s.open(Route::Liked, tx);
        },
    )),
    members(command(
        "Navigation",
        "Go to history",
        "plays stats",
        Icon::History,
        None,
        |s, tx| {
            s.open(Route::History, tx);
        },
    )),
    members(command(
        "Navigation",
        "Add music",
        "download upload import",
        Icon::CirclePlus,
        None,
        |s, tx| s.open(Route::AddMusic, tx),
    )),
    command(
        "Navigation",
        "Open settings",
        "preferences theme password devices audio",
        Icon::Settings,
        None,
        |s, tx| s.open(Route::Settings, tx),
    ),
    members(command(
        "Library",
        "New playlist",
        "create",
        Icon::Plus,
        None,
        |s, tx| {
            s.dialog = Some(Dialog::new_playlist(Vec::new(), tx));
        },
    )),
    command(
        "Library",
        "Shuffle everything",
        "random",
        Icon::Shuffle,
        None,
        |s, _| {
            s.shuffle(s.library.all_tracks(), "All tracks");
        },
    ),
    command(
        "View",
        "Toggle sidebar",
        "collapse navigation",
        Icon::PanelLeft,
        None,
        |s, _| {
            s.save_settings(|settings| settings.sidebar_collapsed = !settings.sidebar_collapsed);
        },
    ),
    command(
        "Help",
        "Show keyboard shortcuts",
        "keys help",
        Icon::Command,
        Some("?"),
        |s, _| {
            s.dialog = Some(Dialog::Shortcuts);
        },
    ),
    command(
        "Account",
        "Log out",
        "sign out",
        Icon::LogOut,
        None,
        |s, _| {
            s.dialog = Some(Dialog::Logout);
        },
    ),
];

pub fn shortcuts() -> Vec<(&'static str, &'static str)> {
    let mut list = vec![
        ("Ctrl K", "Open search and commands"),
        ("Alt ←", "Back"),
        ("Esc", "Close"),
        ("Space", "Play or pause"),
    ];
    list.extend(
        COMMANDS
            .iter()
            .filter_map(|command| Some((command.shortcut?, command.title))),
    );
    list
}

pub fn run_shortcut(s: &mut State, typed: &str, tx: &mut Tx) -> bool {
    let typed = typed.to_uppercase();
    let found = COMMANDS
        .iter()
        .find(|command| command.shortcut == Some(typed.as_str()));
    if let Some(command) = found {
        (command.run)(s, tx);
    }
    found.is_some()
}

fn remove_current(s: &State) {
    let index = usize::try_from(s.queue.index).unwrap_or(0);
    if let Some(item) = s.queue.items.get(index) {
        s.control(Control::Queue(QueueOp::RemoveFromQueue {
            item_ids: vec![item.id],
        }));
    }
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
            }
        }
    }
}

impl CommandPalette {
    fn lines(&self, s: &State, p: &Palette) -> Vec<Line> {
        let query = self.query.text.trim();
        let tokens = tokenize(query);
        let matches = |haystack: &str| {
            let haystack = fold(haystack);
            tokens.iter().all(|token| haystack.contains(token))
        };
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
            })));
        }
        let playlists: Vec<Line> = s
            .library
            .playlists()
            .into_iter()
            .filter(|playlist| matches(&playlist.name))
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
                }))
            })
            .collect();
        if !playlists.is_empty() {
            lines.push(Line::Header("Playlists"));
            lines.extend(playlists);
        }
        let commands: Vec<Line> = COMMANDS
            .iter()
            .filter(|command| command.for_guests || !s.is_guest())
            .filter(|command| {
                matches(&format!(
                    "{} {} {}",
                    command.title, command.section, command.keywords
                ))
            })
            .map(|command| {
                let run = command.run;
                Line::Choice(Box::new(Choice {
                    title: command.title.to_owned(),
                    subtitle: command.section.to_owned(),
                    icon: badge(p, command.icon),
                    shortcut: command.shortcut,
                    run: Rc::new(run),
                }))
            })
            .collect();
        if !commands.is_empty() {
            lines.push(Line::Header("Commands"));
            lines.extend(commands);
        }
        if !query.is_empty() && !s.is_guest() {
            let wanted = query.to_owned();
            lines.push(Line::Header("Add music"));
            lines.push(Line::Choice(Box::new(Choice {
                title: format!("Find and download “{query}”"),
                subtitle: String::new(),
                icon: badge(p, Icon::Download),
                shortcut: None,
                run: Rc::new(move |s, tx| ingest::find(s, &wanted, tx)),
            })));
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
        element = element.child(keycap(p, shortcut));
    }
    element.on_press(move |s: &mut State, tx: &mut Tx| {
        s.palette = None;
        run(s, tx);
    })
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
