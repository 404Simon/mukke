use std::rc::Rc;

use mukke_api::Id;
use mukke_api::catalog::{Lyrics, LyricsSource};
use mukke_api::entities::{LikeKind, Track};
use mukke_api::similar::TrackIds;
use mukke_desktop_core::client::Answer;
use mukke_desktop_core::protocol::{Beat, Control, EternalStatus, Method, Request, Response};
use rune::{Align, Cursor, El, ScrollSpec, SurfaceFit, Tx, WheelEvent, col, el, row, text};

use crate::artwork::Cover;
use crate::beat_map::{self, Mode};
use crate::icons::Icon;
use crate::link::Link;
use crate::menu::with_menu;
use crate::player_bar::{
    credits, device_button, eternal_button, repeat_button, seek_stacked, shuffle_button, transport,
    volume,
};
use crate::queue;
use crate::state::{Panel, Route, State};
use crate::theme::{self, ICON, Palette, poster};
use crate::tracks::{TrackLine, current_entries, like_button, track_entries, track_line};
use crate::widgets::{
    Button, Size, Variant, centered_spinner, cover, empty_state, hoverable, icon_button, pill,
    shadow,
};

pub const LYRICS_VIEW: &str = "lyrics-view";
const LONG_TITLE: usize = 22;
const CONTROLS_HEIGHT: f32 = 318.0;
const SMALLEST_COVER: f32 = 80.0;
const SIDE_BY_SIDE: f32 = 900.0;
const TALL: f32 = 800.0;
const SHOWS_VOLUME: f32 = 860.0;
const JUMP_SECONDS: f64 = 9.0;

pub enum Load<T> {
    Loading,
    Ready(Rc<T>),
    Failed,
}

pub struct Keyed<T>(Option<(Id, Load<T>)>);

impl<T> Default for Keyed<T> {
    fn default() -> Self {
        Self(None)
    }
}

impl<T> Keyed<T> {
    pub fn begin(&mut self, id: Id) -> bool {
        if self.0.as_ref().is_some_and(|(known, _)| *known == id) {
            return false;
        }
        self.0 = Some((id, Load::Loading));
        true
    }

    pub fn finish(&mut self, id: Id, result: Result<T, String>) {
        if let Some((known, load)) = &mut self.0
            && *known == id
        {
            *load = match result {
                Ok(value) => Load::Ready(Rc::new(value)),
                Err(_) => Load::Failed,
            };
        }
    }

    pub fn ready(&self) -> Option<Rc<T>> {
        match &self.0 {
            Some((_, Load::Ready(value))) => Some(Rc::clone(value)),
            _ => None,
        }
    }

    pub fn load(&self) -> Option<&Load<T>> {
        self.0.as_ref().map(|(_, load)| load)
    }

    fn forget_failure(&mut self) {
        if matches!(self.load(), Some(Load::Failed)) {
            self.0 = None;
        }
    }
}

pub struct Jump {
    pub from: usize,
    pub to: usize,
    pub at: f64,
}

pub struct NowPlaying {
    pub tab: Panel,
    waveform: Keyed<Vec<u8>>,
    lyrics: Keyed<Lyrics>,
    similar: Keyed<Vec<Id>>,
    pub map: Keyed<beat_map::Map>,
    pub mode: Mode,
    pub jumps: Vec<Jump>,
    active_line: Option<usize>,
    scrolled_by_hand: bool,
}

impl Default for NowPlaying {
    fn default() -> Self {
        Self {
            tab: Panel::Lyrics,
            waveform: Keyed::default(),
            lyrics: Keyed::default(),
            similar: Keyed::default(),
            map: Keyed::default(),
            mode: Mode::Ring,
            jumps: Vec::new(),
            active_line: None,
            scrolled_by_hand: false,
        }
    }
}

impl NowPlaying {
    pub fn peaks(&self) -> Option<Rc<Vec<u8>>> {
        self.waveform.ready()
    }

    pub fn forget_failures(&mut self) {
        self.waveform.forget_failure();
        self.lyrics.forget_failure();
        self.similar.forget_failure();
        self.map.forget_failure();
    }

    pub fn forget_loads(&mut self) {
        self.waveform = Keyed::default();
        self.lyrics = Keyed::default();
        self.similar = Keyed::default();
        self.map = Keyed::default();
    }

    pub fn lose_line(&mut self) {
        self.active_line = None;
        self.scrolled_by_hand = false;
    }

    pub fn jumped(&mut self, beat: Beat, now: f64) {
        self.jumps.retain(|jump| now - jump.at < JUMP_SECONDS);
        if let Some(from) = beat.jumped_from
            && from + 1 != beat.index
        {
            self.jumps.push(Jump {
                from,
                to: beat.index,
                at: now,
            });
        }
    }
}

impl State {
    pub fn shows(&self, panel: Panel) -> bool {
        if self.now_playing_open {
            self.now_playing.tab == panel
        } else {
            self.panel == Some(panel)
        }
    }

    pub fn open_now_playing(&mut self) {
        if self.track().is_some() {
            self.now_playing_open = true;
            self.now_playing.lose_line();
            self.load_now_playing();
        }
    }

    pub fn toggle_now_playing(&mut self) {
        if self.now_playing_open {
            self.now_playing_open = false;
        } else {
            self.open_now_playing();
        }
    }

    pub fn load_now_playing(&mut self) {
        let Some(track) = self.track() else {
            return;
        };
        let id = track.id;
        if self.now_playing.waveform.begin(id) {
            self.link()
                .send(Request::Waveform(id), move |s: &mut State, answer, _| {
                    let result = unwrap(answer, |response| match response {
                        Response::Waveform(peaks) => Some(peaks),
                        _ => None,
                    });
                    s.now_playing.waveform.finish(id, result);
                });
        }
        if self.shows(Panel::Lyrics) && self.now_playing.lyrics.begin(id) {
            self.now_playing.lose_line();
            self.link()
                .send(Request::Lyrics(id), move |s: &mut State, answer, _| {
                    let result = unwrap(answer, |response| match response {
                        Response::Lyrics(lyrics) => Some(lyrics),
                        _ => None,
                    });
                    s.now_playing.lyrics.finish(id, result);
                });
        }
        if self.shows(Panel::Similar) && self.now_playing.similar.begin(id) {
            fetch_similar(self.link(), id, |s| &mut s.now_playing.similar);
        }
        let wants_map = self.shows(Panel::BeatMap) && self.eternal() == EternalStatus::Ready;
        if wants_map && self.now_playing.map.begin(id) {
            self.now_playing.jumps.clear();
            self.link()
                .send(Request::EternalMap(id), move |s: &mut State, answer, _| {
                    let result = unwrap(answer, |response| match response {
                        Response::EternalMap(track) => Some(beat_map::Map::new(track)),
                        _ => None,
                    });
                    s.now_playing.map.finish(id, result);
                });
        }
    }

    pub fn follow_lyrics(&mut self, tx: &mut Tx) -> bool {
        if !self.shows(Panel::Lyrics) {
            return false;
        }
        let Some(lyrics) = self
            .now_playing
            .lyrics
            .ready()
            .filter(|lyrics| lyrics.synced)
        else {
            return false;
        };
        let position = self.position_ms();
        let active = lyrics
            .lines
            .iter()
            .rposition(|line| line.time_ms.is_some_and(|time| time <= position));
        if active == self.now_playing.active_line {
            return false;
        }
        self.now_playing.active_line = active;
        if !self.now_playing.scrolled_by_hand {
            self.scroll_to_line(tx);
        }
        true
    }

    fn scroll_to_line(&self, tx: &mut Tx) {
        let line = self.now_playing.active_line.unwrap_or(0);
        tx.scroll_center_in(LYRICS_VIEW, format!("lyric-{line}"));
    }
}

fn unwrap<T>(answer: Answer, pick: impl FnOnce(Response) -> Option<T>) -> Result<T, String> {
    pick(answer?).ok_or_else(|| "Unexpected answer".to_owned())
}

pub fn view(s: &State, dark: bool, width: f32, height: f32) -> El {
    let p = s.track_palette(dark);
    let root = el().size(width, height).fill(p.background).clip_soft(0.0);
    let Some(track) = s.track() else {
        return root.child(
            el().size(width, height).center().child(empty_state(
                &p,
                None,
                "Nothing playing",
                "Choose an album, playlist or track to start listening.",
                Some(
                    Button::new("Browse albums")
                        .build(&p, "browse")
                        .on_press(|s: &mut State, tx: &mut Tx| s.open(Route::Albums, tx)),
                ),
            )),
        );
    };
    let artwork = s.library.track_artwork(track);
    let stacked = width < SIDE_BY_SIDE;
    let below = if height >= TALL { height * 0.4 } else { 0.0 };
    let has_panel = !stacked || below > 0.0;
    let tabs = [
        (Panel::Lyrics, "Lyrics", Icon::Mic),
        (Panel::Queue, "Queue", Icon::ListMusic),
        (Panel::Similar, "Similar", Icon::AudioLines),
        (Panel::BeatMap, "Beat map", Icon::BeatMap),
    ];
    let tabs = tabs
        .into_iter()
        .filter(|(tab, ..)| has_panel && (*tab != Panel::Similar || s.connection.similar))
        .map(|(tab, label, icon)| {
            pill(
                &p,
                format!("stage-{label}"),
                label,
                Some(icon),
                s.now_playing.tab == tab,
            )
            .on_press(move |s: &mut State| {
                s.now_playing.tab = tab;
                s.now_playing.lose_line();
                s.load_now_playing();
            })
        });
    let header = row()
        .w(width)
        .absolute(0.0, 0.0)
        .px(20.0)
        .pt(16.0)
        .justify_between()
        .child(
            icon_button(
                &p,
                "close-now-playing",
                Icon::ChevronDown.draw(ICON).color(p.foreground),
                "Close player",
                Variant::Outline,
            )
            .on_press(|s: &mut State| s.now_playing_open = false),
        )
        .child(row().gap(6.0).children(tabs));
    let body = height - 72.0 - 24.0;
    let (left, stage, panel_size) = if stacked {
        let left = width * 0.92;
        (left, body - below, (left, below))
    } else {
        let inner = width - width * 0.08 - width * 0.05;
        let left = inner * 5.0 / 11.0;
        (left, body, (inner - left, body))
    };
    let picture = left.min(stage - CONTROLS_HEIGHT);
    let mut player = col().w(left).h(stage).justify_end();
    if picture >= SMALLEST_COVER {
        player = player.child(
            cover(s, &p, artwork, &track.title, picture)
                .key(format!("stage-cover-{}", track.album_id))
                .radius(16.0)
                .box_shadow(shadow(dark, true)),
        );
    }
    let player = with_menu(
        player.child(controls(s, &p, track, left, stage)),
        current_entries,
    );
    let content = if stacked {
        col()
    } else {
        row().gap(width * 0.05)
    };
    let mut content = content
        .size(width, height)
        .absolute(0.0, 0.0)
        .px(width * 0.04)
        .pt(72.0)
        .pb(24.0)
        .child(player);
    if has_panel {
        let (width, height) = panel_size;
        content = content.child(el().size(width, height).child(panel(
            s,
            &p,
            s.now_playing.tab,
            width,
            height,
        )));
    }
    root.child(backdrop(s, &p, artwork, width, height))
        .child(content)
        .child(header)
}

fn backdrop(s: &State, p: &Palette, artwork: Option<Id>, width: f32, height: f32) -> El {
    let layer = el().size(width, height).absolute(0.0, 0.0).clip_soft(0.0);
    let image = artwork
        .zip(s.artwork.as_ref())
        .map(|(id, artworks)| artworks.cover(id, 96.0));
    let Some(Cover::Ready(pixels)) = image else {
        return layer;
    };
    layer
        .child(
            el().size(width * 1.5, height * 1.5)
                .absolute(width * -0.25, height * -0.25)
                .pixels_fit(&pixels, SurfaceFit::Fill)
                .opacity(0.55)
                .saturate(1.5)
                .blur(64.0),
        )
        .child(
            el().size(width, height)
                .absolute(0.0, 0.0)
                .fill(p.background.alpha(0.45)),
        )
}

fn controls(s: &State, p: &Palette, track: &Track, width: f32, height: f32) -> El {
    let size = if track.title.chars().count() > LONG_TITLE || width < 360.0 {
        48.0
    } else {
        72.0
    };
    let id = track.id;
    let title = col()
        .grow(1.0)
        .shrink()
        .child(
            text(track.title.clone())
                .role("heading")
                .font(poster(size))
                .color(p.foreground)
                .wrap()
                .max_lines(2),
        )
        .child(credits(s, p, "stage-credits", theme::LARGE, 0.8, true).mt(4.0));
    let mut heading = row().w_full().gap(16.0).items_end().child(title);
    if !s.is_guest() {
        let liked = s.library.is_liked(LikeKind::Track, id);
        heading = heading.child(like_button(p, "stage-like", LikeKind::Track, id, liked));
    }
    let mut element = col()
        .w_full()
        .pt(24.0)
        .gap(16.0)
        .child(heading)
        .child(seek_stacked(s, p))
        .child(
            row()
                .w_full()
                .items_center()
                .justify_between()
                .child(
                    row()
                        .gap(4.0)
                        .child(shuffle_button(s, p, "stage-shuffle"))
                        .child(repeat_button(s, p, "stage-repeat")),
                )
                .child(transport(s, p, "stage", true))
                .child(
                    row()
                        .gap(4.0)
                        .child(eternal_button(s, p, "stage-eternal"))
                        .children(device_button(s, p, "stage-devices")),
                ),
        );
    if height >= SHOWS_VOLUME {
        element = element.child(volume(s, p, "stage", 160.0).self_center());
    }
    element
}

pub fn panel(s: &State, p: &Palette, panel: Panel, width: f32, height: f32) -> El {
    match panel {
        Panel::Queue => queue::view(s, p, width, height),
        Panel::Lyrics => lyrics(s, p, width, height),
        Panel::Similar => similar(s, p, width, height),
        Panel::BeatMap => beat_map::view(s, p, width, height),
    }
}

fn centered(width: f32, height: f32, child: El) -> El {
    el().size(width, height).center().child(child)
}

fn lyrics(s: &State, p: &Palette, width: f32, height: f32) -> El {
    let message = |title: &str, description: &str| {
        let state = empty_state(p, Some(Icon::Mic), title, description, None);
        centered(width, height, state)
    };
    let Some(track) = s.track() else {
        return message("No track playing", "Play a track to see its lyrics here.");
    };
    let lyrics = match s.now_playing.lyrics.load() {
        None | Some(Load::Loading) => return centered(width, height, centered_spinner(p)),
        Some(Load::Failed) if track.has_lyrics => {
            return message(
                "Couldn't load lyrics",
                "Try again when the connection is back.",
            );
        }
        Some(Load::Failed) => return message("No lyrics", "This track has no lyrics."),
        Some(Load::Ready(lyrics)) => lyrics,
    };
    let font = if width >= 448.0 {
        theme::LYRICS
    } else {
        theme::LYRICS_SMALL
    };
    let active = s.now_playing.active_line;
    let synced = lyrics.synced;
    let lines = lyrics.lines.iter().enumerate().map(|(index, line)| {
        let current = active == Some(index);
        let ink = match (synced, current) {
            (true, false) => p.wash(0.5),
            _ => p.foreground,
        };
        let element = text(line.text.clone())
            .key(format!("lyric-{index}"))
            .font(font)
            .color(ink)
            .wrap()
            .w_full()
            .py(font.size * if synced { 0.45 } else { 0.3 });
        match line.time_ms.filter(|_| synced) {
            Some(time) => hoverable(
                element
                    .role("button")
                    .group_color(p.wash(if current { 1.0 } else { 0.8 }))
                    .cursor(Cursor::Pointer)
                    .origin(0.0, 0.5)
                    .scale(if current { 1.04 } else { 1.0 })
                    .on_press(move |s: &mut State| {
                        s.now_playing.scrolled_by_hand = false;
                        s.control(Control::SeekTo(time));
                    }),
            )
            .w_full(),
            None => element,
        }
    });
    let source = match lyrics.source {
        LyricsSource::Sidecar => "the .lrc file",
        LyricsSource::Embedded => "the audio file",
        LyricsSource::Lrclib => "lrclib",
    };
    let space = if synced { height * 0.4 } else { 64.0 };
    let mut view = el().size(width, height).child(
        col()
            .key(LYRICS_VIEW)
            .size(width, height)
            .px(20.0)
            .scroll(ScrollSpec::default())
            .mask_fade_y(0.12, 0.12)
            .on_wheel(|s: &mut State, _: WheelEvent, _: &mut Tx| {
                s.now_playing.scrolled_by_hand = true;
                false
            })
            .child(
                col().w_full().py(space).children(lines).child(
                    text(format!("Lyrics from {source}"))
                        .font(theme::SMALL_MEDIUM)
                        .color(p.wash(0.75))
                        .pt(32.0),
                ),
            ),
    );
    if synced && s.now_playing.scrolled_by_hand {
        view = view.child(
            row()
                .w(width)
                .absolute(0.0, height - 48.0)
                .justify_center()
                .child(
                    Button::new("Back to current line")
                        .variant(Variant::Secondary)
                        .size(Size::Small)
                        .build(p, "lyrics-follow")
                        .on_press(|s: &mut State, tx: &mut Tx| {
                            s.now_playing.scrolled_by_hand = false;
                            s.scroll_to_line(tx);
                        }),
                ),
        );
    }
    view
}

pub fn fetch_similar(link: &Link, id: Id, target: fn(&mut State) -> &mut Keyed<Vec<Id>>) {
    link.call(
        Method::Get,
        format!("tracks/{id}/similar"),
        None,
        move |s: &mut State, found: Result<TrackIds, String>, _| {
            target(s).finish(id, found.map(|found| found.track_ids));
        },
    );
}

fn similar(s: &State, p: &Palette, width: f32, height: f32) -> El {
    let nothing = || {
        let state = empty_state(
            p,
            Some(Icon::AudioLines),
            "Nothing close enough",
            "Songs that really sound like this one appear here.",
            None,
        );
        centered(width, height, state)
    };
    let ids = match s.now_playing.similar.load() {
        Some(Load::Failed) => {
            let state = empty_state(
                p,
                Some(Icon::AudioLines),
                "Couldn't load similar songs",
                "Try again when the connection is back.",
                None,
            );
            return centered(width, height, state);
        }
        Some(Load::Ready(ids)) if !ids.is_empty() => Rc::clone(ids),
        Some(Load::Loading) => return centered(width, height, centered_spinner(p)),
        _ => return nothing(),
    };
    let label: Rc<str> = s
        .track()
        .map_or_else(String::new, |track| format!("Similar to {}", track.title))
        .into();
    let rows = ids.iter().enumerate().filter_map(|(index, id)| {
        let track = s.library.track(*id)?;
        let line = TrackLine {
            key: format!("similar-{index}"),
            track,
            number: None,
            selected: false,
            width,
        };
        let (ids, label) = (Rc::clone(&ids), Rc::clone(&label));
        let play = move |s: &mut State| s.play(ids.to_vec(), index, &*label);
        let id = *id;
        let from_menu = play.clone();
        let entries = move |s: &State| {
            let play = from_menu.clone();
            track_entries(s, vec![id], move |s, _| play(s))
        };
        Some(
            track_line(s, p, &line, Vec::new(), entries)
                .mx(4.0)
                .on_press(play),
        )
    });
    col()
        .key("similar-view")
        .size(width, height)
        .scroll(ScrollSpec::default())
        .child(col().w_full().pb(16.0).children(rows))
}

pub fn panel_title(p: &Palette, title: &str, detail: String) -> El {
    col()
        .grow(1.0)
        .shrink()
        .child(
            text(title)
                .font(poster(30.0))
                .color(p.foreground)
                .align(Align::Start)
                .pt(4.0),
        )
        .child(
            text(detail)
                .font(theme::tabular(theme::SMALL))
                .color(p.muted_foreground)
                .truncate(),
        )
}
