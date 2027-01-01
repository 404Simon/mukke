use std::borrow::Cow;
use std::rc::Rc;

use mukke_api::Id;
use mukke_api::library::ActivityPeriod;
use mukke_api::playlists::{HistoryItem, HistoryPage, TopKind, TopStat};
use mukke_desktop_core::protocol::Method;
use rune::{Cursor, El, GrowthSpec, LocalTime, Tx, col, el, row, text};

use super::Page;
use crate::activity::activity_table;
use crate::cards::Item;
use crate::format::{count, long_time, now_ms, rounded_time};
use crate::icons::Icon;
use crate::menu::with_menu;
use crate::shell::{Frame, page_header};
use crate::state::{Route, State};
use crate::theme::{self, GUTTER, Palette, RADIUS, ROW, poster, tabular};
use crate::tracks::{TrackLine, date, single_entries, track_entries, track_line};
use crate::widgets::{Button, centered_spinner, cover, empty_state, pill};

const PAGE_SIZE: usize = 100;
const DAY_HEADER: f32 = 60.0;
const DAY_MS: i64 = 86_400_000;
const LOAD_AHEAD: usize = 20;
const TOP_LENGTH: usize = 10;
const RANGES: [(Range, &str); 4] = [
    (Range::Week, "7 days"),
    (Range::Month, "30 days"),
    (Range::Year, "Year"),
    (Range::All, "All time"),
];
const KINDS: [(TopKind, &str, &str); 3] = [
    (TopKind::Track, "track", "Top tracks"),
    (TopKind::Album, "album", "Top albums"),
    (TopKind::Artist, "artist", "Top artists"),
];

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Plays,
    Stats,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Range {
    #[default]
    Week,
    Month,
    Year,
    All,
}

impl Range {
    fn parameter(self) -> &'static str {
        match self {
            Self::Week => "7d",
            Self::Month => "30d",
            Self::Year => "365d",
            Self::All => "all",
        }
    }
}

#[derive(Default)]
pub struct History {
    tab: Tab,
    items: Rc<Vec<HistoryItem>>,
    cursor: Option<String>,
    loaded: bool,
    loading: bool,
    error: Option<String>,
    range: Range,
    stats: [Option<Vec<TopStat>>; 3],
    activity: Vec<ActivityPeriod>,
}

#[derive(Clone)]
enum Line {
    Day(String),
    Play(usize),
}

pub fn load(s: &mut State) {
    match s.pages.history.tab {
        Tab::Plays => load_plays(s, None),
        Tab::Stats => {
            load_stats(s);
            load_activity(s);
        }
    }
}

fn load_activity(s: &State) {
    s.link().call(
        Method::Get,
        "stats/activity",
        None,
        |s: &mut State, activity: Result<Vec<ActivityPeriod>, String>, _| {
            if let Ok(activity) = activity {
                s.pages.history.activity = activity;
            }
        },
    );
}

fn load_plays(s: &mut State, before: Option<String>) {
    if s.pages.history.loading {
        return;
    }
    s.pages.history.loading = true;
    s.pages.history.error = None;
    let mut path = format!("history?limit={PAGE_SIZE}");
    if let Some(before) = &before {
        path = format!("{path}&before={before}");
    }
    s.link().call(
        Method::Get,
        path,
        None,
        move |s: &mut State, page: Result<HistoryPage, String>, _| {
            let history = &mut s.pages.history;
            history.loading = false;
            match page {
                Ok(page) => {
                    let items = Rc::make_mut(&mut history.items);
                    if before.is_none() {
                        items.clear();
                    }
                    items.extend(page.items);
                    history.cursor = page.next_cursor;
                    history.loaded = true;
                }
                Err(error) => {
                    history.error = Some(error);
                    history.cursor = before;
                }
            }
        },
    );
}

fn load_stats(s: &mut State) {
    s.pages.history.error = None;
    let selected = s.pages.history.range;
    for (index, (_, kind, _)) in KINDS.iter().enumerate() {
        let range = selected.parameter();
        s.link().call(
            Method::Get,
            format!("stats/top?kind={kind}&range={range}&limit={TOP_LENGTH}"),
            None,
            move |s: &mut State, stats: Result<Vec<TopStat>, String>, _| {
                let history = &mut s.pages.history;
                if history.range != selected {
                    return;
                }
                match stats {
                    Ok(stats) => {
                        if let Some(shown) = history.stats.get_mut(index) {
                            *shown = Some(stats);
                        }
                    }
                    Err(error) => history.error = Some(error),
                }
            },
        );
    }
}

fn day_label(started_at: i64, now: i64) -> String {
    let day = |at: i64| {
        let time = LocalTime::at(at);
        (time.year, time.month, time.day)
    };
    if day(started_at) == day(now) {
        "Today".to_owned()
    } else if day(started_at) == day(now - DAY_MS) {
        "Yesterday".to_owned()
    } else {
        date(started_at)
    }
}

fn lines(items: &[HistoryItem]) -> Vec<Line> {
    let now = now_ms();
    let mut lines = Vec::with_capacity(items.len());
    let mut current = String::new();
    for (index, item) in items.iter().enumerate() {
        let day = day_label(item.started_at, now);
        if day != current {
            current.clone_from(&day);
            lines.push(Line::Day(day));
        }
        lines.push(Line::Play(index));
    }
    lines
}

pub fn view(s: &State, p: &Palette, frame: Frame) -> Page {
    let history = &s.pages.history;
    let tab = |label: &str, value: Tab| {
        pill(
            p,
            format!("history-{label}"),
            label,
            None,
            history.tab == value,
        )
        .on_press(move |s: &mut State| {
            s.pages.history.tab = value;
            load(s);
        })
    };
    let tabs = vec![tab("Plays", Tab::Plays), tab("Stats", Tab::Stats)];
    let content = match history.tab {
        Tab::Plays => plays(s, p, frame),
        Tab::Stats => stats(s, p, frame),
    };
    Page::plain(
        p,
        "History",
        vec![page_header(p, "History", None, tabs), content],
    )
}

fn failed(p: &Palette, title: &str, error: &str) -> El {
    let retry = Button::new("Retry")
        .build(p, "history-retry")
        .on_press(|s: &mut State| load(s));
    empty_state(p, Some(Icon::History), title, error, Some(retry))
}

fn plays(s: &State, p: &Palette, frame: Frame) -> El {
    let history = &s.pages.history;
    if history.items.is_empty() {
        return match &history.error {
            Some(error) => failed(p, "Couldn't load history", error),
            None if history.loaded => empty_state(
                p,
                Some(Icon::History),
                "No listening history yet",
                "Tracks you play appear here, grouped by day.",
                None,
            ),
            None => centered_spinner(p),
        };
    }
    let lines: Rc<[Line]> = lines(&history.items).into();
    let (keys, heights) = (Rc::clone(&lines), Rc::clone(&lines));
    let (items, palette, width) = (Rc::clone(&history.items), *p, frame.width);
    let total = lines.len();
    col()
        .key("history-list")
        .role("list")
        .focus_group()
        .w_full()
        .growth(GrowthSpec::default())
        .virtual_rows(
            total,
            ROW,
            move |_: &State, index| -> Cow<'_, str> {
                match keys.get(index) {
                    Some(Line::Day(day)) => day.clone().into(),
                    Some(Line::Play(play)) => format!("play-{play}").into(),
                    None => "".into(),
                }
            },
            move |s: &State, index| match lines.get(index) {
                Some(Line::Day(day)) => row().h(DAY_HEADER).px(GUTTER).pb(6.0).items_end().child(
                    text(day.clone())
                        .role("heading")
                        .font(poster(30.0))
                        .color(palette.foreground),
                ),
                Some(Line::Play(play)) => items
                    .get(*play)
                    .map_or_else(el, |item| play_row(s, &palette, item, *play, width)),
                None => el(),
            },
        )
        .virtual_row_heights(move |_: &State, index| match heights.get(index) {
            Some(Line::Day(_)) => DAY_HEADER,
            _ => ROW,
        })
        .on_visible_rows(move |s: &mut State, visible| {
            if visible.end + LOAD_AHEAD >= total
                && let Some(cursor) = s.pages.history.cursor.take()
            {
                load_plays(s, Some(cursor));
            }
            false
        })
}

fn play_row(s: &State, p: &Palette, item: &HistoryItem, index: usize, width: f32) -> El {
    let Some(track) = s.library.track(item.track_id) else {
        return el().h(ROW);
    };
    let line = TrackLine {
        key: format!("history-{index}"),
        track,
        number: None,
        selected: false,
        width,
    };
    let detail = |content: String| {
        text(content)
            .font(tabular(theme::SMALL))
            .color(p.muted_foreground)
    };
    let mut columns = Vec::new();
    if width >= 768.0 {
        let outcome = if item.completed {
            "Played".to_owned()
        } else {
            format!("Skipped after {}", rounded_time(item.played_ms))
        };
        columns.push(detail(outcome).grow(1.0));
    }
    let started = LocalTime::at(item.started_at);
    columns.push(detail(format!("{:02}:{:02}", started.hour, started.minute)));
    let id = track.id;
    let play = move |s: &mut State| s.play(vec![id], 0, "History");
    track_line(s, p, &line, columns, move |s| {
        track_entries(s, vec![id], move |s, _| play(s))
    })
    .on_press(play)
}

fn stats(s: &State, p: &Palette, frame: Frame) -> El {
    let history = &s.pages.history;
    let ranges = RANGES.map(|(range, label)| {
        pill(
            p,
            format!("range-{}", range.parameter()),
            label,
            None,
            history.range == range,
        )
        .on_press(move |s: &mut State| {
            s.pages.history.range = range;
            load_stats(s);
        })
    });
    let content = if let Some(error) = &history.error {
        failed(p, "Couldn't load stats", error)
    } else if history.stats.iter().any(Option::is_none) {
        centered_spinner(p)
    } else if history.stats[0].as_ref().is_some_and(Vec::is_empty) {
        empty_state(
            p,
            Some(Icon::History),
            "No plays yet",
            "Listen to tracks to see your top tracks, albums and artists here.",
            None,
        )
    } else {
        let sections = KINDS
            .iter()
            .zip(&history.stats)
            .map(|((kind, _, title), stats)| {
                stats_section(s, p, *kind, title, stats.as_deref().unwrap_or_default())
            });
        if frame.width >= 1024.0 {
            row()
                .w_full()
                .gap(16.0)
                .children(sections.map(|section| section.grow(1.0).shrink()))
        } else {
            col().w_full().gap(40.0).children(sections)
        }
    };
    let activity = (!history.activity.is_empty()).then(|| {
        col()
            .w_full()
            .gap(8.0)
            .child(
                text("Your songs")
                    .role("heading")
                    .font(poster(30.0))
                    .color(p.foreground),
            )
            .child(activity_table(p, &history.activity))
    });
    col()
        .w_full()
        .px(GUTTER)
        .gap(32.0)
        .children(activity)
        .child(row().gap(6.0).children(ranges))
        .child(content)
}

struct Stat {
    title: String,
    subtitle: String,
    artwork: Option<Id>,
    route: Route,
}

fn describe(s: &State, kind: TopKind, stat: &TopStat) -> Option<Stat> {
    match kind {
        TopKind::Track => s.library.track(stat.id).map(|track| Stat {
            title: track.title.clone(),
            subtitle: s.library.artist_names(track),
            artwork: s.library.track_artwork(track),
            route: Route::Album(track.album_id),
        }),
        TopKind::Album => s.library.album(stat.id).map(|album| Stat {
            title: album.title.clone(),
            subtitle: s.library.artist_name(album.artist_id).to_owned(),
            artwork: album.artwork_id,
            route: Route::Album(album.id),
        }),
        TopKind::Artist => s.library.artist(stat.id).map(|artist| Stat {
            title: artist.name.clone(),
            subtitle: long_time(stat.played_ms),
            artwork: s.library.artist_artwork(artist),
            route: Route::Artist(artist.id),
        }),
    }
}

#[expect(clippy::cast_precision_loss)]
fn stats_section(s: &State, p: &Palette, kind: TopKind, title: &str, stats: &[TopStat]) -> El {
    let most = stats.first().map_or(1, |stat| stat.plays).max(1);
    let rows = stats.iter().enumerate().filter_map(|(index, stat)| {
        let shown = describe(s, kind, stat)?;
        let (id, route) = (stat.id, shown.route);
        let plays = usize::try_from(stat.plays).unwrap_or(0);
        Some(with_menu(
            row()
                .key(format!("{title}-{index}"))
                .role("link")
                .label(shown.title.clone())
                .focusable(true)
                .press_on_return()
                .cursor(Cursor::Pointer)
                .h(64.0)
                .w_full()
                .px(12.0)
                .gap(12.0)
                .items_center()
                .clip_rounded(RADIUS)
                .hover_fill(p.hover())
                .child(
                    el().pin(Some(0.0), Some(0.0), None, Some(0.0))
                        .w_frac(stat.plays as f32 / most as f32)
                        .fill(p.wash(0.08)),
                )
                .child(
                    row().w(32.0).justify_center().child(
                        text((index + 1).to_string())
                            .font(poster(30.0))
                            .color(p.tint),
                    ),
                )
                .child(cover(s, p, shown.artwork, &shown.title, 44.0))
                .child(
                    col()
                        .grow(1.0)
                        .shrink()
                        .child(
                            text(shown.title)
                                .font(theme::BODY_MEDIUM)
                                .color(p.foreground)
                                .truncate(),
                        )
                        .child(
                            text(shown.subtitle)
                                .font(theme::SMALL)
                                .color(p.wash(0.8))
                                .truncate(),
                        ),
                )
                .child(
                    text(count(plays, "play"))
                        .font(tabular(theme::SMALL_MEDIUM))
                        .color(p.foreground),
                )
                .on_press(move |s: &mut State, tx: &mut Tx| s.open(route, tx)),
            move |s| match kind {
                TopKind::Track => single_entries(s, id),
                TopKind::Album => Item::Album(id).entries(s),
                TopKind::Artist => Item::Artist(id).entries(s),
            },
        ))
    });
    col()
        .gap(4.0)
        .child(
            text(title)
                .role("heading")
                .font(poster(30.0))
                .color(p.foreground)
                .px(12.0)
                .pb(8.0),
        )
        .children(rows)
}
