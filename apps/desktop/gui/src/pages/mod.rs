pub mod admin;
mod album;
mod artist;
mod collection;
mod discover;
mod grids;
mod history;
mod home;
pub mod playlist;
mod search;
mod settings;
mod similar;
mod tracks;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use mukke_api::Id;
use mukke_desktop_core::library::{AlbumSort, ArtistSort, TrackSort};
use rune::{El, Live, PayloadHover, ScrollPos, ScrollSpec, TextEdit, Tx, col};

use crate::cards::Item;
use crate::icons::Icon;
use crate::ingest;
use crate::link::Link;
use crate::menu::Entry;
use crate::now_playing::Keyed;
use crate::shell::{Frame, page_title_bar};
use crate::state::{Route, State};
use crate::theme::Palette;
use crate::tracks::{DraggedItem, DraggedTracks};

const FADE_FROM: f32 = 64.0;
const FADE_OVER: f32 = 80.0;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum LikedTab {
    #[default]
    Tracks,
    Albums,
    Artists,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AdminTab {
    Users,
    GuestPins,
    LibraryScan,
}

pub struct Pages {
    pub title_opacity: Live<f32>,
    offsets: Rc<RefCell<HashMap<Route, f32>>>,
    selection: HashSet<Id>,
    anchor: Option<Id>,
    pub drop_target: Option<Id>,
    pub sort_target: Option<Id>,
    pub album_filter: TextEdit,
    pub album_sort: AlbumSort,
    pub artist_filter: TextEdit,
    pub artist_sort: ArtistSort,
    pub track_sort: TrackSort,
    pub track_descending: bool,
    pub liked: LikedTab,
    pub search: TextEdit,
    pub shuffled: u64,
    pub home: home::Home,
    pub history: history::History,
    pub discover: discover::Discover,
    pub similar: Keyed<Vec<Id>>,
    pub settings: settings::SettingsPage,
    pub admin: admin::Admin,
    pub playlist: playlist::Editing,
}

impl Default for Pages {
    fn default() -> Self {
        Self {
            title_opacity: Live::new(0.0),
            offsets: Rc::default(),
            selection: HashSet::new(),
            anchor: None,
            drop_target: None,
            sort_target: None,
            album_filter: TextEdit::default(),
            album_sort: AlbumSort::Title,
            artist_filter: TextEdit::default(),
            artist_sort: ArtistSort::Name,
            track_sort: TrackSort::Title,
            track_descending: false,
            liked: LikedTab::Tracks,
            search: TextEdit::default(),
            shuffled: 0,
            home: home::Home::default(),
            history: history::History::default(),
            discover: discover::Discover::default(),
            similar: Keyed::default(),
            settings: settings::SettingsPage::default(),
            admin: admin::Admin::default(),
            playlist: playlist::Editing::default(),
        }
    }
}

impl Pages {
    pub fn is_selected(&self, item: Id) -> bool {
        self.selection.contains(&item)
    }

    pub fn is_selecting(&self) -> bool {
        !self.selection.is_empty()
    }

    pub fn clear_selection(&mut self) {
        self.selection.clear();
        self.anchor = None;
    }

    pub fn toggle_selected(&mut self, item: Id) {
        if !self.selection.remove(&item) {
            self.selection.insert(item);
        }
        self.anchor = Some(item);
    }

    pub fn select(&mut self, items: &[Id], item: Id, range: bool) {
        let position = |wanted: Id| items.iter().position(|item| *item == wanted);
        let anchor = self.anchor.and_then(position).filter(|_| range);
        match (anchor, position(item)) {
            (Some(from), Some(to)) => {
                let range = from.min(to)..=from.max(to);
                let between = items.get(range).into_iter().flatten();
                self.selection.extend(between);
            }
            _ => self.toggle_selected(item),
        }
    }

    pub fn selected(&self, items: &[Id]) -> Vec<Id> {
        let chosen = items.iter().copied();
        chosen.filter(|item| self.is_selected(*item)).collect()
    }

    pub fn sort_tracks(&mut self, sort: TrackSort) {
        self.track_descending = self.track_sort == sort && !self.track_descending;
        self.track_sort = sort;
    }

    pub fn hover_sort(&mut self, item: Id, hover: &PayloadHover) {
        let over = hover.over() && hover.payload().is::<DraggedItem>();
        retarget(&mut self.sort_target, item, over);
    }

    pub fn hover_playlist(&mut self, playlist: Id, hover: &PayloadHover) {
        let over = hover.over() && hover.payload().is::<DraggedTracks>();
        retarget(&mut self.drop_target, playlist, over);
    }

    pub fn needs_refresh(&self, route: Route) -> bool {
        match route {
            Route::Discover | Route::Similar(_) => self.discover.is_working(),
            Route::Settings => self.settings.is_importing(),
            _ => false,
        }
    }

    pub fn refresh(route: Route, link: Option<&Link>) {
        match (route, link) {
            (Route::Discover, Some(link)) => discover::fetch(link, None),
            (Route::Similar(id), Some(link)) => discover::fetch(link, Some(id)),
            (Route::Settings, Some(link)) => settings::fetch_soundcloud(link),
            _ => {}
        }
    }

    pub fn restore_scroll(&self, route: Route, tx: &mut Tx) {
        let offset = self.offsets.borrow().get(&route).copied().unwrap_or(0.0);
        self.title_opacity.snap(opacity_at(offset));
        tx.scroll_to_instant(page_key(route), 0.0, offset);
    }
}

fn retarget(target: &mut Option<Id>, id: Id, over: bool) {
    if over {
        *target = Some(id);
    } else if *target == Some(id) {
        *target = None;
    }
}

fn opacity_at(offset: f32) -> f32 {
    ((offset - FADE_FROM) / FADE_OVER).clamp(0.0, 1.0)
}

pub fn is_list(route: Route) -> bool {
    matches!(
        route,
        Route::Album(_) | Route::Tracks | Route::Playlist(_) | Route::History
    )
}

pub fn content_key(route: Route) -> String {
    let list = match route {
        Route::Albums => "albums-grid",
        Route::Album(_) => "album-tracks",
        Route::Artists => "artists-grid",
        Route::Tracks => "tracks-list",
        Route::Playlists => "playlists-grid",
        Route::Playlist(_) => "playlist-tracks",
        Route::History => "history-list",
        _ => return page_key(route),
    };
    list.to_owned()
}

fn page_key(route: Route) -> String {
    format!("page-{route:?}")
}

pub struct Page {
    pub title: String,
    pub palette: Palette,
    pub tinted: bool,
    pub content: Vec<El>,
}

impl Page {
    pub fn plain(p: &Palette, title: &str, content: Vec<El>) -> Self {
        Self {
            title: title.to_owned(),
            palette: *p,
            tinted: false,
            content,
        }
    }

    pub fn tinted(palette: Palette, title: &str, content: Vec<El>) -> Self {
        Self {
            title: title.to_owned(),
            palette,
            tinted: true,
            content,
        }
    }
}

pub fn page_entries(s: &State) -> Option<(String, Vec<Entry>)> {
    let item = match s.route {
        _ if s.now_playing_open => return None,
        Route::Album(id) => Item::Album(id),
        Route::Artist(id) => Item::Artist(id),
        Route::Playlist(id) => Item::Playlist(id),
        Route::Home => {
            let shuffle = Entry::new(Icon::Refresh, "Refresh random albums", |s, _| {
                s.pages.shuffled += 1;
            });
            return Some(("Home".to_owned(), vec![shuffle]));
        }
        Route::Search => return Some(("Search".to_owned(), vec![search::play_top(s)?])),
        _ => return None,
    };
    Some((item.name(s)?, item.entries(s)))
}

pub fn view(s: &State, p: &Palette, frame: Frame) -> El {
    let page = match s.route {
        Route::Home => home::view(s, p, frame),
        Route::Albums => grids::albums(s, p, frame),
        Route::Artists => grids::artists(s, p, frame),
        Route::Playlists => grids::playlists(s, p, frame),
        Route::Liked => grids::liked(s, p, frame),
        Route::Tracks => tracks::view(s, p, frame),
        Route::Album(id) => album::view(s, p, id, frame),
        Route::Artist(id) => artist::view(s, p, id, frame),
        Route::Playlist(id) => playlist::view(s, p, id, frame),
        Route::Search => search::view(s, p, frame),
        Route::History => history::view(s, p, frame),
        Route::Discover => discover::view(s, p, frame),
        Route::Similar(id) => similar::view(s, p, id, frame),
        Route::AddMusic => ingest::view(s, p, frame),
        Route::Settings => settings::view(s, p, frame),
        Route::Admin(tab) => admin::view(s, p, tab, frame),
    };
    let palette = page.palette;
    let (offsets, opacity, route) = (
        Rc::clone(&s.pages.offsets),
        s.pages.title_opacity.clone(),
        s.route,
    );
    let mut content = col().w_full().min_h(frame.height).pb(40.0);
    if page.tinted {
        content = content.child(
            rune::el()
                .w_full()
                .h(544.0)
                .absolute(0.0, 0.0)
                .gradient(palette.poster, palette.background),
        );
    }
    let scroller = col()
        .key(page_key(s.route))
        .size(frame.width, frame.height)
        .fill(palette.background)
        .scroll(ScrollSpec::default())
        .on_scroll_offset(move |at: ScrollPos| {
            offsets.borrow_mut().insert(route, at.offset[1]);
            opacity.set(opacity_at(at.offset[1]));
        })
        .child(content.children(page.content));
    let scroller = match s.route {
        Route::Playlist(id) => playlist::drop_zone(scroller, id),
        Route::AddMusic => ingest::drop_zone(scroller),
        _ => scroller,
    };
    rune::el()
        .size(frame.width, frame.height)
        .child(scroller)
        .child(page_title_bar(s, &palette, &page.title))
}

impl State {
    pub fn load_page(&mut self, tx: &mut Tx) {
        if self.account.is_none() {
            return;
        }
        match self.route {
            Route::Home => home::load(self),
            Route::History => history::load(self),
            Route::Discover => discover::load(self, None),
            Route::Similar(id) => similar::load(self, id),
            Route::AddMusic => ingest::load(self),
            Route::Settings => settings::load(self),
            Route::Admin(tab) => admin::load(self, tab),
            _ => {}
        }
        self.pages.restore_scroll(self.route, tx);
    }
}
