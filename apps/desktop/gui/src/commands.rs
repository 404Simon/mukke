use mukke_api::realtime::QueueOp;
use mukke_desktop_core::protocol::{Control, Theme};
use rune::{Key, Tx};

use crate::dialogs::Dialog;
use crate::icons::Icon;
use crate::ingest;
use crate::pages::AdminTab;
use crate::queue;
use crate::state::{Panel, Route, State};

const SEEK_MS: i64 = 5000;
const VOLUME_STEP: f64 = 0.05;
const HALF_PAGE: usize = 8;

pub type AppRun = fn(&mut State, &mut Tx);

pub enum Run {
    App(AppRun),
    Held(AppRun),
    Focus(Key, usize),
    Item(&'static [&'static str]),
}

impl Run {
    pub fn app(&self) -> Option<AppRun> {
        match self {
            Self::App(run) | Self::Held(run) => Some(*run),
            Self::Focus(..) | Self::Item(_) => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Audience {
    Everyone,
    Members,
    Admins,
}

pub struct Command {
    pub section: &'static str,
    pub title: &'static str,
    pub keywords: &'static str,
    pub icon: Icon,
    pub audience: Audience,
    pub standard: &'static [&'static str],
    pub vim: &'static [&'static str],
    pub run: Run,
}

impl Command {
    pub fn description(&self) -> String {
        format!("{} {} {}", self.title, self.section, self.keywords)
    }
}

const fn app(
    section: &'static str,
    title: &'static str,
    keywords: &'static str,
    icon: Icon,
    [standard, vim]: [&'static [&'static str]; 2],
    run: Run,
) -> Command {
    Command {
        section,
        title,
        keywords,
        icon,
        audience: Audience::Everyone,
        standard,
        vim,
        run,
    }
}

const fn members(mut command: Command) -> Command {
    command.audience = Audience::Members;
    command
}

const fn admins(title: &'static str, keywords: &'static str, icon: Icon, run: AppRun) -> Command {
    let mut command = app("Admin", title, keywords, icon, [&[], &[]], Run::App(run));
    command.audience = Audience::Admins;
    command
}

const fn theme(title: &'static str, keywords: &'static str, icon: Icon, run: AppRun) -> Command {
    app("Theme", title, keywords, icon, [&[], &[]], Run::App(run))
}

const fn focus(
    title: &'static str,
    keys: [&'static [&'static str]; 2],
    key: Key,
    times: usize,
) -> Command {
    app(
        "Move",
        title,
        "",
        Icon::Command,
        keys,
        Run::Focus(key, times),
    )
}

const fn item(
    title: &'static str,
    keys: [&'static [&'static str]; 2],
    entries: &'static [&'static str],
) -> Command {
    app(
        "Selected item",
        title,
        "",
        Icon::Command,
        keys,
        Run::Item(entries),
    )
}

pub const SEARCH: &str = "Search";

pub static COMMANDS: &[Command] = &[
    focus("Up", [&["up"], &["k", "up"]], Key::Up, 1),
    focus("Down", [&["down"], &["j", "down"]], Key::Down, 1),
    focus("Left", [&["left"], &["h", "left"]], Key::Left, 1),
    focus("Right", [&["right"], &["l", "right"]], Key::Right, 1),
    focus("Half a page up", [&[], &["ctrl+u"]], Key::Up, HALF_PAGE),
    focus("Half a page down", [&[], &["ctrl+d"]], Key::Down, HALF_PAGE),
    focus("First item", [&["home"], &["g", "home"]], Key::Home, 1),
    focus("Last item", [&["end"], &["shift+g", "end"]], Key::End, 1),
    focus("Open or play", [&["enter"], &["enter"]], Key::Enter, 1),
    item("Add to queue", [&["a"], &["a"]], &["Add to queue"]),
    item("Play next", [&["shift+a"], &["shift+a"]], &["Play next"]),
    item("Start radio", [&["r"], &["r"]], &["Start radio"]),
    item("Like", [&["shift+l"], &["shift+l"]], &["Like", "Unlike"]),
    item("Select", [&["s"], &["v"]], &["Select", "Deselect"]),
    item(
        "Remove",
        [&["delete"], &["d", "delete"]],
        &["Remove from queue", "Remove from playlist"],
    ),
    item(
        "Move up",
        [&["alt+up"], &["shift+k", "alt+up"]],
        &["Move up"],
    ),
    item(
        "Move down",
        [&["alt+down"], &["shift+j", "alt+down"]],
        &["Move down"],
    ),
    item("Download", [&[], &[]], &["Download", "Remove download"]),
    item("Go to album", [&[], &[]], &["Go to album"]),
    item("Go to artist", [&[], &[]], &["Go to artist"]),
    focus(
        "Open menu",
        [&["o", "shift+f10"], &["o", "shift+f10"]],
        Key::ContextMenu,
        1,
    ),
    app(
        "Player",
        "Play or pause",
        "resume",
        Icon::Play,
        [&["space", "p"], &["space", "p"]],
        Run::App(|s, _| s.control(Control::Toggle)),
    ),
    app(
        "Player",
        "Next track",
        "skip",
        Icon::SkipForward,
        [&[">"], &[">"]],
        Run::App(|s, _| s.control(Control::Next)),
    ),
    app(
        "Player",
        "Previous track",
        "back",
        Icon::SkipBack,
        [&["<"], &["<"]],
        Run::App(|s, _| s.control(Control::Previous)),
    ),
    app(
        "Player",
        "Seek forward 5 seconds",
        "skip jump",
        Icon::SkipForward,
        [&["f"], &["f"]],
        Run::Held(|s, _| s.control(Control::SeekBy(SEEK_MS))),
    ),
    app(
        "Player",
        "Seek back 5 seconds",
        "rewind jump",
        Icon::SkipBack,
        [&["b"], &["b"]],
        Run::Held(|s, _| s.control(Control::SeekBy(-SEEK_MS))),
    ),
    app(
        "Player",
        "Seek to the start",
        "restart begin",
        Icon::SkipBack,
        [&["0"], &["0"]],
        Run::App(|s, _| s.control(Control::SeekTo(0))),
    ),
    app(
        "Player",
        "Volume up",
        "louder",
        Icon::VolumeHigh,
        [&["plus", "="], &["."]],
        Run::Held(|s, _| s.control(Control::ChangeVolume(VOLUME_STEP))),
    ),
    app(
        "Player",
        "Volume down",
        "quieter",
        Icon::VolumeLow,
        [&["-"], &[","]],
        Run::Held(|s, _| s.control(Control::ChangeVolume(-VOLUME_STEP))),
    ),
    app(
        "Player",
        "Mute or unmute",
        "volume",
        Icon::VolumeOff,
        [&["m"], &["m"]],
        Run::App(|s, _| s.toggle_mute()),
    ),
    app(
        "Player",
        "Toggle shuffle",
        "random mix",
        Icon::Shuffle,
        [&["x"], &["x"]],
        Run::App(|s, _| s.toggle_shuffle()),
    ),
    app(
        "Player",
        "Cycle repeat mode",
        "loop",
        Icon::Repeat,
        [&["z"], &["z"]],
        Run::App(|s, _| s.cycle_repeat()),
    ),
    app(
        "Player",
        "Toggle eternal mode",
        "endless infinite loop",
        Icon::Infinity,
        [&["e"], &["e"]],
        Run::App(|s, _| s.toggle_eternal()),
    ),
    members(app(
        "Player",
        "Like current track",
        "favorite heart",
        Icon::Heart,
        [&["l"], &["ctrl+l"]],
        Run::App(|s, _| s.like_current()),
    )),
    app(
        "Player",
        "Remove current track from queue",
        "delete",
        Icon::Close,
        [&[], &[]],
        Run::App(|s, _| remove_current(s)),
    ),
    app(
        "Player",
        "Move current track up in queue",
        "reorder",
        Icon::ArrowUp,
        [&[], &[]],
        Run::App(|s, _| queue::shift_current(s, true)),
    ),
    app(
        "Player",
        "Move current track down in queue",
        "reorder",
        Icon::ArrowDown,
        [&[], &[]],
        Run::App(|s, _| queue::shift_current(s, false)),
    ),
    app(
        "Player",
        "Clear queue",
        "empty",
        Icon::Close,
        [&[], &[]],
        Run::App(|s, _| queue::clear(s)),
    ),
    app(
        "View",
        SEARCH,
        "find commands",
        Icon::Search,
        [&["ctrl+k", "/"], &["/", "ctrl+k"]],
        Run::App(State::toggle_palette),
    ),
    app(
        "View",
        "Back",
        "previous page",
        Icon::ArrowLeft,
        [&["alt+left"], &["shift+h", "ctrl+o", "alt+left"]],
        Run::App(State::go_back),
    ),
    app(
        "View",
        "Full player",
        "now playing cover",
        Icon::Maximize,
        [&["n"], &["n"]],
        Run::App(|s, _| s.toggle_now_playing()),
    ),
    app(
        "View",
        "Queue",
        "up next panel",
        Icon::ListMusic,
        [&["q"], &["shift+q"]],
        Run::App(|s, _| s.toggle_panel(Panel::Queue)),
    ),
    app(
        "View",
        "Lyrics",
        "words text panel",
        Icon::Mic,
        [&["y"], &["y"]],
        Run::App(|s, _| s.toggle_panel(Panel::Lyrics)),
    ),
    app(
        "View",
        "Beat map",
        "eternal panel",
        Icon::BeatMap,
        [&[], &[]],
        Run::App(|s, _| s.toggle_panel(Panel::BeatMap)),
    ),
    app(
        "View",
        "Toggle sidebar",
        "collapse navigation",
        Icon::PanelLeft,
        [&["ctrl+b"], &["ctrl+b"]],
        Run::App(|s, _| {
            s.save_settings(|settings| settings.sidebar_collapsed = !settings.sidebar_collapsed);
        }),
    ),
    app(
        "Go to",
        "Go to home",
        "start",
        Icon::Home,
        [&["1"], &["1"]],
        Run::App(|s, tx| s.open(Route::Home, tx)),
    ),
    app(
        "Go to",
        "Go to albums",
        "",
        Icon::Albums,
        [&["2"], &["2"]],
        Run::App(|s, tx| s.open(Route::Albums, tx)),
    ),
    app(
        "Go to",
        "Go to artists",
        "",
        Icon::Mic,
        [&["3"], &["3"]],
        Run::App(|s, tx| s.open(Route::Artists, tx)),
    ),
    app(
        "Go to",
        "Go to tracks",
        "songs",
        Icon::Music,
        [&["4"], &["4"]],
        Run::App(|s, tx| s.open(Route::Tracks, tx)),
    ),
    members(app(
        "Go to",
        "Go to playlists",
        "",
        Icon::ListMusic,
        [&["5"], &["5"]],
        Run::App(|s, tx| s.open(Route::Playlists, tx)),
    )),
    members(app(
        "Go to",
        "Go to liked",
        "favorites",
        Icon::Heart,
        [&["6"], &["6"]],
        Run::App(|s, tx| s.open(Route::Liked, tx)),
    )),
    members(app(
        "Go to",
        "Go to history",
        "plays stats",
        Icon::History,
        [&["7"], &["7"]],
        Run::App(|s, tx| s.open(Route::History, tx)),
    )),
    members(app(
        "Go to",
        "Add music",
        "download upload import",
        Icon::CirclePlus,
        [&["d"], &["i"]],
        Run::App(ingest::open),
    )),
    app(
        "Go to",
        "Go to search",
        "find library",
        Icon::Search,
        [&[], &[]],
        Run::App(|s, tx| s.open(Route::Search, tx)),
    ),
    app(
        "Go to",
        "Current track",
        "album playing",
        Icon::Music,
        [&["c"], &["c"]],
        Run::App(State::open_current),
    ),
    app(
        "Go to",
        "Open settings",
        "preferences theme password devices audio",
        Icon::Settings,
        [&["ctrl+,"], &["ctrl+,"]],
        Run::App(|s, tx| s.open(Route::Settings, tx)),
    ),
    members(app(
        "Library",
        "New playlist",
        "create",
        Icon::Plus,
        [&["ctrl+n"], &["ctrl+n"]],
        Run::App(|s, tx| {
            s.dialog = Some(Dialog::new_playlist(Vec::new(), tx));
        }),
    )),
    app(
        "Library",
        "Shuffle everything",
        "random",
        Icon::Shuffle,
        [&[], &[]],
        Run::App(|s, _| s.shuffle(s.library.all_tracks(), "All tracks")),
    ),
    theme(
        "Use system theme",
        "appearance auto",
        Icon::Monitor,
        |s, _| {
            s.save_settings(|settings| settings.theme = Theme::System);
        },
    ),
    theme("Use light theme", "appearance day", Icon::Sun, |s, _| {
        s.save_settings(|settings| settings.theme = Theme::Light);
    }),
    theme("Use dark theme", "appearance night", Icon::Moon, |s, _| {
        s.save_settings(|settings| settings.theme = Theme::Dark);
    }),
    admins(
        "Manage users",
        "accounts roles passwords",
        Icon::Users,
        |s, tx| {
            s.open(Route::Admin(AdminTab::Users), tx);
        },
    ),
    admins(
        "Manage guest PINs",
        "guests invite qr",
        Icon::Key,
        |s, tx| {
            s.open(Route::Admin(AdminTab::GuestPins), tx);
        },
    ),
    admins(
        "Library scan",
        "rescan scanner errors index",
        Icon::Library,
        |s, tx| {
            s.open(Route::Admin(AdminTab::LibraryScan), tx);
        },
    ),
    app(
        "App",
        "Keyboard shortcuts",
        "keys help customize",
        Icon::Command,
        [&["?"], &["?"]],
        Run::App(|s, _| s.dialog = Some(Dialog::Shortcuts(Box::default()))),
    ),
    app(
        "App",
        "Close window",
        "quit exit",
        Icon::Close,
        [&["ctrl+q"], &["q", "ctrl+q"]],
        Run::App(|_, tx| tx.close_window()),
    ),
    app(
        "App",
        "Log out",
        "sign out",
        Icon::LogOut,
        [&[], &[]],
        Run::App(|s, _| s.dialog = Some(Dialog::Logout)),
    ),
];

fn remove_current(s: &State) {
    let index = usize::try_from(s.queue.index).unwrap_or(0);
    if let Some(item) = s.queue.items.get(index) {
        s.control(Control::Queue(QueueOp::RemoveFromQueue {
            item_ids: vec![item.id],
        }));
    }
}
