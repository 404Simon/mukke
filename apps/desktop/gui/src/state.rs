use std::cell::OnceCell;
use std::collections::HashSet;
use std::rc::Rc;

use mukke_api::Id;
use mukke_api::entities::{LikeKind, Track};
use mukke_api::realtime::{Queue, RepeatMode};
use mukke_desktop_core::library::{Library, SearchIndex};
use mukke_desktop_core::protocol::{
    Account, Beat, Connection, Control, Downloads, EternalStatus, Event, KeySettings, Pin,
    Playback, Request, Settings, Theme,
};
use rune::{ColorScheme, Tx};

use crate::artwork::Artwork;
use crate::commands::{Audience, Command};
use crate::dialogs::Dialog;
use crate::format::now_ms;
use crate::ingest::{self, Ingest};
use crate::keys::Keymap;
use crate::link::Link;
use crate::login::Login;
use crate::menu::Menu;
use crate::now_playing::NowPlaying;
use crate::pages::{AdminTab, Pages};
use crate::palette::CommandPalette;
use crate::theme::Palette;
use crate::tone::Tone;

const TOAST_SECONDS: f64 = 4.0;
const TICK_SECONDS: f64 = 0.25;
const BEAT_TICK_SECONDS: f64 = 0.05;
const REFRESH_SECONDS: f64 = 5.0;
const HISTORY_LIMIT: usize = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Route {
    Home,
    Discover,
    Albums,
    Album(Id),
    Artists,
    Artist(Id),
    Similar(Id),
    Tracks,
    Playlists,
    Playlist(Id),
    Liked,
    History,
    Search,
    AddMusic,
    Settings,
    Admin(AdminTab),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    Queue,
    Lyrics,
    Similar,
    BeatMap,
}

pub struct Toast {
    pub id: u64,
    pub message: String,
    pub until: f64,
}

pub enum Daemon {
    Connecting,
    Ready,
    Lost(String),
}

pub struct State {
    pub link: Option<Link>,
    pub artwork: Option<Artwork>,
    pub daemon: Daemon,
    pub account: Option<Account>,
    pub connection: Connection,
    pub settings: Settings,
    pub library: Rc<Library>,
    index: OnceCell<SearchIndex>,
    pub queue: Queue,
    pub playback: Option<Playback>,
    pub beat: Option<Beat>,
    pub downloads: Downloads,
    pub downloaded: HashSet<Id>,
    pub route: Route,
    back: Vec<Route>,
    pub now_playing_open: bool,
    pub panel: Option<Panel>,
    pub last_panel: Panel,
    pub menu: Option<Menu>,
    pub dialog: Option<Dialog>,
    pub palette: Option<CommandPalette>,
    pub toasts: Vec<Toast>,
    next_toast: u64,
    pub pages: Pages,
    pub now_playing: NowPlaying,
    pub ingest: Ingest,
    pub login: Login,
    pub clock: f64,
    next_tick: f64,
    next_refresh: f64,
    pub audible_volume: f64,
    pub seek_preview: Option<f32>,
    pub keymap: Keymap,
    pub recording: Option<&'static Command>,
    pub revealed: Option<&'static str>,
}

impl State {
    pub fn new() -> Self {
        Self {
            link: None,
            artwork: None,
            daemon: Daemon::Connecting,
            account: None,
            connection: Connection::default(),
            settings: Settings::default(),
            library: Rc::default(),
            index: OnceCell::new(),
            queue: Queue {
                items: Vec::new(),
                index: 0,
                context_label: None,
            },
            playback: None,
            beat: None,
            downloads: Downloads::default(),
            downloaded: HashSet::new(),
            route: Route::Home,
            back: Vec::new(),
            now_playing_open: false,
            panel: None,
            last_panel: Panel::Queue,
            menu: None,
            dialog: None,
            palette: None,
            toasts: Vec::new(),
            next_toast: 0,
            pages: Pages::default(),
            now_playing: NowPlaying::default(),
            ingest: Ingest::default(),
            login: Login::default(),
            clock: 0.0,
            next_tick: 0.0,
            next_refresh: 0.0,
            audible_volume: 1.0,
            seek_preview: None,
            keymap: Keymap::new(&KeySettings::default()),
            recording: None,
            revealed: None,
        }
    }

    pub fn receive(&mut self, event: Event, tx: &mut Tx) {
        match event {
            Event::Account(account) => {
                self.daemon = Daemon::Ready;
                self.login.stop();
                let is_same = match (&account, &self.account) {
                    (Some(new), Some(old)) => new.is_same(old),
                    (new, old) => new.is_none() && old.is_none(),
                };
                self.account = account;
                if !is_same {
                    self.start_over();
                }
            }
            Event::Connection(connection) => {
                let came_online = connection.online && !self.connection.online;
                self.connection = connection;
                if came_online {
                    if let Some(artwork) = &self.artwork {
                        artwork.forget_unfinished();
                    }
                    self.load_page(tx);
                    if self.account.is_some() && !self.is_guest() {
                        ingest::load(self);
                    }
                    self.now_playing.forget_failures();
                    self.load_now_playing();
                }
            }
            Event::Settings(settings) => {
                self.settings = settings;
                self.keymap = Keymap::new(&self.settings.keys);
                tx.set_color_scheme(match self.settings.theme {
                    Theme::System => ColorScheme::System,
                    Theme::Light => ColorScheme::Light,
                    Theme::Dark => ColorScheme::Dark,
                });
            }
            Event::Library(data) => {
                self.library = Rc::new(Library::new(data));
                self.index = OnceCell::new();
            }
            Event::Queue(queue) => self.queue = queue,
            Event::Playback(playback) => {
                if playback.volume > 0.0 {
                    self.audible_volume = playback.volume;
                }
                let before = self.playback.replace(playback);
                let now = self.playback.as_ref().and_then(|now| now.track_id);
                if before.and_then(|before| before.track_id) != now {
                    self.seek_preview = None;
                }
                self.load_now_playing();
            }
            Event::Beat(beat) => {
                self.beat = Some(beat);
                self.now_playing.jumped(beat, tx.clock());
            }
            Event::Downloads(downloads) => {
                self.downloaded = downloads.ready.iter().copied().collect();
                self.downloads = downloads;
            }
            Event::Job(job) => self.ingest.update(job),
            Event::JobRemoved(id) => self.ingest.remove(id),
            Event::Upload { path, progress } => self.ingest.uploading(&path, progress),
            Event::Scan(status) => self.pages.admin.scan = Some(Ok(status)),
            Event::Message(message) => self.toast(message, tx),
        }
    }

    fn start_over(&mut self) {
        self.pages = Pages::default();
        self.ingest = Ingest::default();
        self.now_playing = NowPlaying::default();
        self.route = Route::Home;
        self.back.clear();
        self.now_playing_open = false;
        self.panel = None;
        self.menu = None;
        self.dialog = None;
        self.palette = None;
        self.revealed = None;
    }

    pub fn lost_daemon(&mut self, message: String) {
        self.daemon = Daemon::Lost(message);
    }

    pub fn disconnected(&mut self) {
        self.daemon = Daemon::Connecting;
        self.connection = Connection::default();
        self.now_playing.forget_loads();
        if let Some(artwork) = &self.artwork {
            artwork.forget_unfinished();
        }
    }

    pub fn link(&self) -> &Link {
        self.link.as_ref().expect("the link starts with the app")
    }

    pub fn control(&self, control: Control) {
        self.link().control(control);
    }

    pub fn index(&self) -> &SearchIndex {
        self.index.get_or_init(|| SearchIndex::new(&self.library))
    }

    pub fn is_guest(&self) -> bool {
        self.account
            .as_ref()
            .is_some_and(|account| account.user.guest)
    }

    pub fn is_admin(&self) -> bool {
        self.account
            .as_ref()
            .is_some_and(|account| account.user.admin)
    }

    pub fn allows(&self, command: &Command) -> bool {
        match command.audience {
            Audience::Everyone => true,
            Audience::Members => !self.is_guest(),
            Audience::Admins => self.is_admin(),
        }
    }

    pub fn toast(&mut self, message: impl Into<String>, tx: &mut Tx) {
        self.next_toast += 1;
        let until = tx.clock() + TOAST_SECONDS;
        self.toasts.push(Toast {
            id: self.next_toast,
            message: message.into(),
            until,
        });
        tx.wake_at(until);
    }

    pub fn open(&mut self, route: Route, tx: &mut Tx) {
        self.now_playing_open = false;
        self.menu = None;
        self.palette = None;
        if self.route == route {
            return;
        }
        self.back.push(self.route);
        if self.back.len() > HISTORY_LIMIT {
            self.back.remove(0);
        }
        self.show(route, tx);
    }

    pub fn open_current(&mut self, tx: &mut Tx) {
        if let Some(album) = self.track().map(|track| track.album_id) {
            self.open(Route::Album(album), tx);
        }
    }

    pub fn takes_keys(&self) -> bool {
        let covered = self.dialog.is_some() || self.menu.is_some() || self.palette.is_some();
        self.account.is_some() && !covered
    }

    pub fn change_keys(&mut self, change: impl FnOnce(&mut KeySettings)) {
        self.save_settings(|settings| change(&mut settings.keys));
        self.keymap = Keymap::new(&self.settings.keys);
    }

    pub fn can_go_back(&self) -> bool {
        !self.back.is_empty()
    }

    pub fn go_back(&mut self, tx: &mut Tx) {
        if self.now_playing_open {
            self.now_playing_open = false;
        } else if let Some(route) = self.back.pop() {
            self.show(route, tx);
        }
    }

    fn show(&mut self, route: Route, tx: &mut Tx) {
        self.route = route;
        self.pages.clear_selection();
        tx.blur();
        tx.instant();
        self.load_page(tx);
        if route == Route::Search {
            tx.focus_when_shown("search-input", false);
        }
    }

    pub fn toggle_panel(&mut self, panel: Panel) {
        if self.panel == Some(panel) {
            self.panel = None;
        } else {
            self.show_panel(panel);
        }
    }

    pub fn show_panel(&mut self, panel: Panel) {
        self.panel = Some(panel);
        self.last_panel = panel;
        self.now_playing.lose_line();
        self.load_now_playing();
    }

    pub fn track(&self) -> Option<&Track> {
        self.library.track(self.playback.as_ref()?.track_id?)
    }

    pub fn is_playing(&self) -> bool {
        self.playback
            .as_ref()
            .is_some_and(|playback| playback.playing)
    }

    pub fn is_remote(&self) -> bool {
        self.playback
            .as_ref()
            .is_some_and(|playback| playback.remote_device().is_some())
    }

    pub fn position_ms(&self) -> i64 {
        self.playback
            .as_ref()
            .map_or(0, |playback| playback.position_at(now_ms()))
    }

    pub fn eternal(&self) -> EternalStatus {
        self.playback
            .as_ref()
            .map_or(EternalStatus::Off, |playback| playback.eternal)
    }

    pub fn tone(&self, artwork: Option<Id>, name: &str) -> Tone {
        match artwork {
            Some(id) => self
                .artwork
                .as_ref()
                .and_then(|artwork| artwork.tone(id))
                .unwrap_or_default(),
            None => Tone::of_text(name),
        }
    }

    pub fn track_palette(&self, dark: bool) -> Palette {
        match self.track() {
            Some(track) => {
                let artwork = self.library.track_artwork(track);
                Palette::inked(dark, self.tone(artwork, &track.title))
            }
            None => Palette::base(dark),
        }
    }

    pub fn play(&self, track_ids: Vec<Id>, start: usize, label: impl Into<String>) {
        if track_ids.is_empty() {
            return;
        }
        self.control(Control::PlayTracks {
            track_ids,
            start: Some(start),
            label: Some(label.into()),
            shuffle: false,
        });
    }

    pub fn shuffle(&self, track_ids: Vec<Id>, label: impl Into<String>) {
        if track_ids.is_empty() {
            return;
        }
        self.control(Control::PlayTracks {
            track_ids,
            start: None,
            label: Some(label.into()),
            shuffle: true,
        });
    }

    pub fn toggle_like(&self, kind: LikeKind, ids: Vec<Id>) {
        let liked = !ids.iter().all(|id| self.library.is_liked(kind, *id));
        self.link().tell(Request::SetLiked { kind, ids, liked });
    }

    pub fn like_current(&self) {
        if let Some(id) = self.track().map(|track| track.id) {
            self.toggle_like(LikeKind::Track, vec![id]);
        }
    }

    pub fn is_pinned(&self, pin: Pin) -> bool {
        self.downloads.pins.contains(&pin)
    }

    pub fn toggle_pin(&self, pin: Pin) {
        self.link().tell(Request::SetPinned {
            pin,
            pinned: !self.is_pinned(pin),
        });
    }

    pub fn save_settings(&mut self, change: impl FnOnce(&mut Settings)) {
        change(&mut self.settings);
        self.link().tell(Request::Settings(self.settings.clone()));
    }

    pub fn cycle_repeat(&self) {
        let Some(playback) = &self.playback else {
            return;
        };
        self.control(Control::SetRepeat(match playback.repeat {
            RepeatMode::Off => RepeatMode::All,
            RepeatMode::All => RepeatMode::One,
            RepeatMode::One => RepeatMode::Off,
        }));
    }

    pub fn toggle_shuffle(&self) {
        if let Some(playback) = &self.playback {
            self.control(Control::SetShuffle(!playback.shuffle));
        }
    }

    pub fn toggle_eternal(&self) {
        self.control(Control::SetEternal(self.eternal() == EternalStatus::Off));
    }

    pub fn toggle_mute(&self) {
        if let Some(playback) = &self.playback {
            let volume = if playback.volume > 0.0 {
                0.0
            } else {
                self.audible_volume
            };
            self.control(Control::SetVolume(volume));
        }
    }

    pub fn set_volume(&mut self, volume: f64) {
        if let Some(playback) = &mut self.playback {
            playback.volume = volume;
        }
        self.control(Control::SetVolume(volume));
    }

    #[expect(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    pub fn seek_to_ratio(&mut self, ratio: f32) {
        let duration = self.track().map_or(0, |track| track.duration_ms);
        let position = (f64::from(ratio) * duration as f64) as i64;
        if let Some(playback) = &mut self.playback {
            playback.position_ms = position;
            playback.position_at = now_ms();
        }
        self.control(Control::SeekTo(position));
    }

    pub fn open_link(&mut self, url: &str, tx: &mut Tx) {
        if let Err(error) = tx.open_url(url) {
            self.toast(error.to_string(), tx);
        }
    }

    pub fn poll(&mut self, now: f64, tx: &mut Tx) -> bool {
        self.clock = now;
        let shown = self.toasts.len();
        self.toasts.retain(|toast| toast.until > now);
        let mut changed = self.toasts.len() != shown;
        changed |= self.artwork.as_ref().is_some_and(Artwork::has_arrivals);
        if self.ingest.search_due().is_some_and(|due| due <= now) {
            ingest::search(self);
            changed = true;
        }
        changed |= self.follow_lyrics(tx);
        if self.is_playing() {
            if self.next_tick <= now {
                let follows_beats = self.is_remote() && self.shows(Panel::BeatMap);
                self.next_tick = now
                    + if follows_beats {
                        BEAT_TICK_SECONDS
                    } else {
                        TICK_SECONDS
                    };
                changed = true;
            }
            tx.wake_at(self.next_tick);
        }
        if self.pages.needs_refresh(self.route) {
            if self.next_refresh <= now {
                self.next_refresh = now + REFRESH_SECONDS;
                Pages::refresh(self.route, self.link.as_ref());
            }
            tx.wake_at(self.next_refresh);
        }
        changed
    }
}
