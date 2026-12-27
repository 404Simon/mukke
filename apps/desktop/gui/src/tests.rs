use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::os::unix::net::UnixStream;
use std::sync::Arc;
use std::thread::sleep;
use std::time::Duration;

use mukke_api::Id;
use mukke_api::realtime::{Queue, QueueItem, RepeatMode};
use mukke_desktop_core::client::Client;
use mukke_desktop_core::library::LibraryData;
use mukke_desktop_core::protocol::{
    Account, AccountUser, Connection, Envelope, EternalStatus, Event, Frame, Playback, Request,
    Response, Settings, Theme,
};
use rune::{A11yAuditOptions, A11yAuditRule, ElementInfo, Env, KeyEvent, Mods, Runtime};
use serde_json::{Value, json};

use super::*;
use crate::commands::COMMANDS;
use crate::pages::AdminTab;
use crate::state::{Panel, Route};

const SIZES: [(f32, f32); 3] = [(760.0, 520.0), (1100.0, 700.0), SIZE];
const FRAME: f64 = 1.0 / 60.0;

struct Bench {
    rt: Runtime<State>,
    requests: BufReader<UnixStream>,
    size: (f32, f32),
}

struct Music {
    data: LibraryData,
    album: Id,
    artist: Id,
    playlist: Id,
    tracks: Vec<Id>,
    users: [Id; 2],
}

fn music() -> Music {
    let [artist, album, single, playlist] = std::array::from_fn(|_| Id::new());
    let tracks: Vec<Id> = (0..40).map(|_| Id::new()).collect();
    let album_of = |index: usize| if index < 39 { album } else { single };
    let data = json!({
        "since": 1,
        "artists": [{"id": artist, "name": "The Testers", "sortName": "Testers", "createdAt": 0, "updatedAt": 0}],
        "albums": [
            {"id": album, "title": "A Rather Long Album Title That Needs Room", "sortTitle": "a",
             "artistId": artist, "year": 2024, "createdAt": 0, "updatedAt": 0},
            {"id": single, "title": "Single", "sortTitle": "s", "artistId": artist,
             "releaseType": "single", "createdAt": 1, "updatedAt": 0},
        ],
        "tracks": tracks.iter().enumerate().map(|(index, id)| json!({
            "id": id, "albumId": album_of(index), "artistIds": [artist],
            "title": format!("Song number {index}"), "sortTitle": format!("song {index:02}"),
            "discNo": 1 + index / 20, "trackNo": 1 + index % 20, "durationMs": 100_000, "format": "flac",
            "sampleRate": 44100, "channels": 2, "contentHash": "hash", "hasLyrics": false,
            "replayGain": {}, "addedAt": 1_700_000_000_000_i64, "updatedAt": 0,
        })).collect::<Vec<_>>(),
        "playlists": [{"id": playlist, "name": "Gym", "description": "", "createdAt": 0, "updatedAt": 0}],
        "playlist_items": tracks[..5].iter().enumerate().map(|(index, track)| json!({
            "id": Id::new(), "playlistId": playlist, "trackId": track, "position": format!("a{index}"), "addedAt": 0,
        })).collect::<Vec<_>>(),
        "likes": [{"kind": "track", "itemId": tracks[0], "createdAt": 0}],
    });
    Music {
        data: serde_json::from_value(data).expect("library"),
        album,
        artist,
        playlist,
        tracks,
        users: [Id::new(), Id::new()],
    }
}

fn account(admin: bool, guest: bool) -> Account {
    Account {
        server: "https://music.example.org/".to_owned(),
        user: AccountUser {
            id: Id::new(),
            name: "dev".to_owned(),
            guest,
            admin,
        },
    }
}

fn playback(track: Id) -> Playback {
    Playback {
        track_id: Some(track),
        playing: false,
        buffering: false,
        position_ms: 5000,
        position_at: 0,
        duration_ms: 100_000,
        volume: 0.5,
        shuffle: false,
        repeat: RepeatMode::Off,
        eternal: EternalStatus::Off,
        devices: Vec::new(),
        active_device: None,
        own_device: Id::new(),
        preview: None,
    }
}

impl Bench {
    fn new(size: (f32, f32)) -> Self {
        let (ours, theirs) = UnixStream::pair().expect("sockets");
        ours.set_read_timeout(Some(Duration::from_millis(50)))
            .expect("timeout");
        let connect =
            move |handle| Link::over(Client::over(theirs, |_| {}).expect("client"), handle);
        let mut rt = app(spec(), connect).headless_runtime(size, Env::default());
        rt.frame(0.0);
        Self {
            rt,
            requests: BufReader::new(ours),
            size,
        }
    }

    fn signed_in(size: (f32, f32), account: Account, music: &Music) -> Self {
        let mut bench = Self::new(size);
        bench.receive(Event::Account(Some(account)));
        bench.receive(Event::Settings(Settings {
            theme: Theme::Dark,
            ..Settings::default()
        }));
        bench.receive(Event::Library(Arc::new(music.data.clone())));
        bench.receive(Event::Queue(Queue {
            items: music.tracks[..10]
                .iter()
                .map(|track_id| QueueItem {
                    id: Id::new(),
                    track_id: *track_id,
                })
                .collect(),
            index: 2,
            context_label: None,
        }));
        bench.receive(Event::Playback(playback(music.tracks[2])));
        bench.receive(Event::Connection(Connection {
            online: true,
            similar: true,
            ..Connection::default()
        }));
        bench
    }

    fn admin(music: &Music) -> Self {
        Self::signed_in(SIZE, account(true, false), music)
    }

    fn receive(&mut self, event: Event) {
        self.act(|s, tx| s.receive(event, tx));
    }

    fn act(&mut self, act: impl FnOnce(&mut State, &mut Tx)) {
        self.rt.update(act);
        self.settle();
    }

    fn settle(&mut self) {
        self.rt.frame(FRAME);
        self.rt.settle_all();
        self.rt.frame(FRAME);
    }

    fn open(&mut self, route: Route) {
        self.act(|s, tx| s.open(route, tx));
    }

    fn serve(&mut self, music: &Music) {
        for (id, request) in self.envelopes() {
            let Request::Api { path, .. } = request else {
                continue;
            };
            let result = answer(&path, music).map(Response::Value);
            let result = result.ok_or_else(|| format!("no answer for {path}"));
            let mut line = serde_json::to_vec(&Frame::Reply { id, result }).expect("reply");
            line.push(b'\n');
            self.requests.get_mut().write_all(&line).expect("write");
        }
        sleep(Duration::from_millis(20));
        self.settle();
    }

    fn visit(&mut self, route: Route, music: &Music) {
        self.open(route);
        self.serve(music);
    }

    fn press(&mut self, key: Key) {
        self.rt.key(KeyEvent {
            key,
            mods: Mods::default(),
        });
        self.settle();
    }

    fn write(&mut self, text: &str) {
        for letter in text.chars() {
            self.press(Key::Text(letter.to_string()));
        }
    }

    fn requests(&mut self) -> Vec<Request> {
        let envelopes = self.envelopes().into_iter();
        envelopes.map(|(_, request)| request).collect()
    }

    fn envelopes(&mut self) -> Vec<(u64, Request)> {
        let mut requests = Vec::new();
        loop {
            let mut line = String::new();
            match self.requests.read_line(&mut line) {
                Ok(0) => return requests,
                Ok(_) => {
                    let Envelope { id, request } = serde_json::from_str(&line).expect("envelope");
                    requests.push((id, request));
                }
                Err(error) if error.kind() == ErrorKind::WouldBlock => return requests,
                Err(error) => panic!("{error}"),
            }
        }
    }

    fn sent(&mut self, wanted: &str) -> Option<Value> {
        self.requests()
            .into_iter()
            .find_map(|request| match request {
                Request::Api { path, body, .. } if path == wanted => Some(body.unwrap_or_default()),
                _ => None,
            })
    }

    fn element(&self, key: &str) -> Option<ElementInfo> {
        let mut elements = self.rt.elements().into_iter();
        elements.find(|element| element.key.as_deref() == Some(key))
    }

    fn problems(&self) -> Vec<String> {
        let options = A11yAuditOptions::new().disable(A11yAuditRule::LabelInNameMismatch);
        self.rt
            .a11y_audit_with(&options)
            .into_iter()
            .map(|issue| {
                format!(
                    "{:?} {:?} {}: {}",
                    issue.rule, issue.key, issue.role, issue.detail
                )
            })
            .collect()
    }
}

fn answer(path: &str, music: &Music) -> Option<Value> {
    let [first, second] = [music.tracks[0], music.tracks[1]];
    let user = |id: Id, name: &str, role: &str| json!({"id": id, "username": name, "role": role});
    let total = json!({"songs": 12345, "bytes": 123_000_000_000_i64});
    let activity: Vec<_> = [1, 7, 30, 90, 365]
        .iter()
        .map(|days| json!({"days": days, "liked": total, "listened": total, "added": total}))
        .collect();
    let resource = path.split('?').next().unwrap_or_default();
    Some(match resource {
        "admin/users" => json!([
            user(music.users[0], "dev", "admin"),
            user(music.users[1], "a-listener-with-a-long-name", "user")
        ]),
        "admin/storage" => json!({"bytes": 5_000_000_000_i64, "users": music.users.map(|id| {
            json!({"userId": id, "bytes": 700_000_000, "activity": activity})
        })}),
        "stats/activity" => json!(activity),
        "admin/scan" => json!({
            "running": true, "startedAt": 0, "finishedAt": null, "filesSeen": 4, "filesChanged": 1,
            "errors": [{"path": "/music/broken.mp3", "message": "unreadable"}],
        }),
        "admin/guest-pins" => json!([
            {"id": Id::new(), "label": "Kitchen", "createdAt": 0, "expiresAt": null, "revokedAt": null, "activeDevices": 1},
            {"id": Id::new(), "label": "Old", "createdAt": 0, "expiresAt": 1, "revokedAt": 1, "activeDevices": 0},
        ]),
        "auth/devices" => json!([
            {"id": Id::new(), "name": "Pixel", "client": "android", "createdAt": 0, "lastSeenAt": 0, "current": false},
        ]),
        "history" => json!({"items": [
            {"id": Id::new(), "trackId": first, "startedAt": 0, "playedMs": 5000, "completed": false},
            {"id": Id::new(), "trackId": second, "startedAt": 0, "playedMs": 5000, "completed": true},
        ], "nextCursor": null}),
        "stats/top" => json!([]),
        "soundcloud" => json!({
            "profile": "someone", "error": null, "imported": 3, "waiting": 0,
            "failed": [{"title": "Lost song", "url": "https://soundcloud.com/x", "error": "gone"}],
        }),
        "ingest/jobs" => {
            json!({"items": [job("running", 0.4), job("failed", 1.0), job("done", 1.0)], "nextCursor": "more"})
        }
        _ if resource.ends_with("/similar") => json!({"trackIds": [second]}),
        _ if resource.ends_with("suggestions") => {
            json!({"working": false, "refreshedAt": 1, "items": [
                {"id": Id::new(), "title": "New song", "artists": ["Somebody"], "because": first, "thumbnailUrl": null},
            ]})
        }
        _ => return None,
    })
}

fn job(status: &str, progress: f64) -> Value {
    json!({
        "id": Id::new(), "source": {"type": "url", "url": "https://example.org"},
        "title": format!("A {status} download"), "status": status, "stage": null, "progress": progress,
        "error": null, "playlistId": null, "items": [], "createdAt": 0, "updatedAt": 0,
    })
}

fn routes(music: &Music) -> Vec<Route> {
    vec![
        Route::Home,
        Route::Discover,
        Route::Similar(music.tracks[0]),
        Route::Albums,
        Route::Album(music.album),
        Route::Artists,
        Route::Artist(music.artist),
        Route::Tracks,
        Route::Playlists,
        Route::Playlist(music.playlist),
        Route::Liked,
        Route::History,
        Route::Search,
        Route::AddMusic,
        Route::Settings,
        Route::Admin(AdminTab::Users),
        Route::Admin(AdminTab::GuestPins),
        Route::Admin(AdminTab::LibraryScan),
    ]
}

#[test]
fn every_page_passes_the_accessibility_audit() {
    let music = music();
    let mut problems = Vec::new();
    for size in SIZES {
        let mut bench = Bench::signed_in(size, account(true, false), &music);
        for route in routes(&music) {
            bench.visit(route, &music);
            let mut texts = bench
                .rt
                .elements()
                .into_iter()
                .filter_map(|shown| shown.text);
            assert!(
                !texts.any(|text| text.contains("Couldn't")),
                "{route:?} failed to load"
            );
            for problem in bench.problems() {
                problems.push(format!("{size:?} {route:?} {problem}"));
            }
        }
    }
    problems.sort();
    problems.dedup();
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn every_page_fits_the_window() {
    let music = music();
    let mut problems = Vec::new();
    for size in SIZES {
        let mut bench = Bench::signed_in(size, account(true, false), &music);
        for route in routes(&music) {
            for panel in [None, Some(Panel::Queue)] {
                bench.act(|s, tx| {
                    s.open(route, tx);
                    s.panel = panel;
                });
                bench.serve(&music);
                let scrolls_sideways = ["home-", "artist-", "search-"];
                for element in bench.rt.elements() {
                    let [x, _, width, _] = element.rect;
                    let key = element.key.clone().unwrap_or_default();
                    let in_shelf = scrolls_sideways
                        .iter()
                        .any(|shelf| element.path.contains(shelf));
                    if element.focusable && !in_shelf && (x < -0.5 || x + width > size.0 + 0.5) {
                        problems.push(format!(
                            "{size:?} {route:?} {panel:?} {key} {:?}",
                            element.rect
                        ));
                    }
                }
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn controls_do_not_cover_each_other() {
    let music = music();
    let mut problems = Vec::new();
    for size in SIZES {
        let mut bench = Bench::signed_in(size, account(true, false), &music);
        for route in routes(&music) {
            bench.visit(route, &music);
            let controls: Vec<_> = bench
                .rt
                .elements()
                .into_iter()
                .filter(|element| element.focusable && matches!(element.role, "button" | "tab"))
                .collect();
            for (index, one) in controls.iter().enumerate() {
                for other in &controls[index + 1..] {
                    let nested =
                        one.path.starts_with(&other.path) || other.path.starts_with(&one.path);
                    let in_page = |element: &ElementInfo| element.path.contains("page-frame");
                    let together = in_page(one) == in_page(other);
                    if !nested && together && overlap(one.target, other.target) {
                        problems.push(format!("{size:?} {route:?} {:?} {:?}", one.key, other.key));
                    }
                }
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

fn overlap(a: [f32; 4], b: [f32; 4]) -> bool {
    let shared = |axis: usize| {
        let end = (a[axis] + a[axis + 2]).min(b[axis] + b[axis + 2]);
        end - a[axis].max(b[axis]) > 1.0
    };
    shared(0) && shared(1)
}

#[test]
fn every_command_runs() {
    let music = music();
    for command in COMMANDS {
        let Some(run) = command.run.app() else {
            continue;
        };
        if command.title == "Close window" {
            continue;
        }
        let mut bench = Bench::admin(&music);
        bench.act(run);
        bench.press(Key::Escape);
        assert!(
            bench.rt.state.dialog.is_none(),
            "{} stays open",
            command.title
        );
    }
}

#[test]
fn a_slash_searches_the_shortcuts() {
    let mut bench = Bench::admin(&music());
    bench.write("?/");
    assert!(bench.rt.state.palette.is_none());
    bench.write("shuffle");
    assert!(bench.element("add-Toggle shuffle").is_some());
    assert!(bench.element("add-Next track").is_none());
    bench.press(Key::Escape);
    assert!(bench.element("add-Next track").is_some());
    bench.press(Key::Escape);
    assert!(bench.rt.state.dialog.is_none());
}

#[test]
fn a_slash_outside_the_shortcuts_searches_everything() {
    let mut bench = Bench::admin(&music());
    bench.write("/");
    assert!(bench.rt.state.palette.is_some());
}

#[test]
fn a_new_user_is_sent_to_the_server() {
    let mut bench = Bench::admin(&music());
    bench.open(Route::Admin(AdminTab::Users));
    bench.rt.click("new-user");
    bench.write("bob");
    bench.press(Key::Tab);
    bench.write("password1234");
    bench.requests();
    bench.press(Key::Enter);
    assert_eq!(
        bench.sent("admin/users"),
        Some(json!({"username": "bob", "password": "password1234", "role": "user"}))
    );
}

#[test]
fn listeners_and_guests_get_no_admin_commands() {
    let music = music();
    for account in [account(false, false), account(false, true)] {
        let mut bench = Bench::signed_in(SIZE, account, &music);
        bench.write("/");
        bench.write("manage");
        assert!(bench.rt.state.palette.is_some());
        let labels = bench
            .rt
            .elements()
            .into_iter()
            .filter_map(|element| element.label);
        assert_eq!(labels.filter(|label| label.contains("Manage")).count(), 0);
        bench.open(Route::Admin(AdminTab::Users));
        assert!(bench.element("new-user").is_none());
    }
}

#[test]
fn a_changed_role_keeps_the_open_page() {
    let music = music();
    let account = account(false, false);
    let mut bench = Bench::signed_in(SIZE, account.clone(), &music);
    bench.open(Route::Albums);
    let mut promoted = account;
    promoted.user.admin = true;
    bench.receive(Event::Account(Some(promoted)));
    assert_eq!(bench.rt.state.route, Route::Albums);
    assert!(bench.rt.state.is_admin());
    bench.receive(Event::Account(None));
    assert_eq!(bench.rt.state.route, Route::Home);
}

#[test]
fn menus_stay_inside_the_window() {
    let music = music();
    for size in SIZES {
        let mut bench = Bench::signed_in(size, account(true, false), &music);
        for (route, key) in [
            (Route::Home, "account"),
            (Route::Album(music.album), "album-actions"),
            (Route::Albums, "albums-sort"),
            (Route::Settings, "theme"),
        ] {
            bench.open(route);
            bench.rt.click(key);
            bench.settle();
            let menu = bench.element("menu").expect(key);
            let [x, y, width, height] = menu.rect;
            assert!(x >= 0.0 && y >= 0.0, "{size:?} {key} {:?}", menu.rect);
            assert!(x + width <= bench.size.0, "{size:?} {key} {:?}", menu.rect);
            assert!(y + height <= bench.size.1, "{size:?} {key} {:?}", menu.rect);
            bench.press(Key::Escape);
            assert!(bench.rt.state.menu.is_none());
        }
    }
}

#[test]
fn dialogs_and_the_full_player_pass_the_accessibility_audit() {
    let music = music();
    let mut problems = Vec::new();
    let mut check = |name: &str, bench: &Bench| {
        problems.extend(
            bench
                .problems()
                .into_iter()
                .map(|problem| format!("{name} {problem}")),
        );
        for element in bench.rt.elements() {
            let [x, y, width, height] = element.rect;
            let fits = x >= -0.5
                && y >= -0.5
                && x + width <= bench.size.0 + 0.5
                && y + height <= bench.size.1 + 0.5;
            if element.focusable && !element.inert && !fits && name != "shortcuts" {
                problems.push(format!(
                    "{name} {:?} {:?} is outside",
                    element.key, element.rect
                ));
            }
        }
    };
    for size in SIZES {
        let mut bench = Bench::signed_in(size, account(true, false), &music);
        bench.write("?");
        check("shortcuts", &bench);
        bench.press(Key::Escape);
        for (tab, button) in [
            (AdminTab::Users, "new-user"),
            (AdminTab::GuestPins, "new-pin"),
        ] {
            bench.visit(Route::Admin(tab), &music);
            bench.rt.click(button);
            bench.settle();
            check(button, &bench);
            bench.press(Key::Escape);
        }
        for panel in [Panel::Lyrics, Panel::Queue, Panel::Similar, Panel::BeatMap] {
            bench.act(|s, _| {
                s.now_playing.tab = panel;
                s.open_now_playing();
            });
            if panel != Panel::Queue {
                check("full player", &bench);
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn a_created_pin_is_shown_with_its_qr_code() {
    let music = music();
    let mut bench = Bench::signed_in(SIZES[0], account(true, false), &music);
    bench.visit(Route::Admin(AdminTab::GuestPins), &music);
    bench.rt.click("new-pin");
    bench.write("Kitchen");
    bench.press(Key::Enter);
    let (id, _) = bench.envelopes().pop().expect("request");
    let pin = json!({
        "id": Id::new(), "label": "Kitchen", "createdAt": 0, "expiresAt": null, "revokedAt": null,
        "activeDevices": 0, "pin": "12345678",
    });
    let mut line = serde_json::to_vec(&Frame::Reply {
        id,
        result: Ok(Response::Value(pin)),
    })
    .expect("reply");
    line.push(b'\n');
    bench.requests.get_mut().write_all(&line).expect("write");
    sleep(Duration::from_millis(20));
    bench.settle();
    let done = bench.element("pin-done").expect("done");
    assert!(done.rect[1] + done.rect[3] <= SIZES[0].1, "{:?}", done.rect);
}

#[test]
fn login_sends_the_http_headers() {
    let token = &*"x".repeat(60);
    let mut bench = Bench::new(SIZE);
    bench.receive(Event::Account(None));
    bench.rt.click("login-server");
    bench.write("music.example.org");
    for (index, (name, value)) in [("X-Id", "id"), ("X-Token", token), ("X-Old", "")]
        .into_iter()
        .enumerate()
    {
        bench.rt.click("login-add-header");
        bench.settle();
        bench.rt.click(&format!("login-header-{index}"));
        bench.write(name);
        bench.press(Key::Tab);
        bench.write(value);
    }
    let edge = |key: &str| {
        let [x, _, width, _] = bench.element(key).expect(key).rect;
        x + width
    };
    assert!((edge("remove-header-1") - edge("login-server")).abs() < 0.5);
    bench.rt.click("remove-header-2");
    bench.settle();
    assert_eq!(bench.problems(), Vec::<String>::new());
    bench.requests();
    bench.rt.click("login-header-0");
    bench.press(Key::Enter);
    let sent = bench
        .requests()
        .into_iter()
        .find_map(|request| match request {
            Request::Login { headers, .. } => Some(headers),
            _ => None,
        });
    let expected = [("X-Id", "id"), ("X-Token", token)];
    assert_eq!(
        sent,
        Some(
            expected
                .map(|(name, value)| (name.to_owned(), value.to_owned()))
                .into()
        )
    );
}

#[test]
fn songs_per_period_are_shown_to_the_user_and_the_admin() {
    let music = music();
    let mut bench = Bench::admin(&music);
    let periods = |bench: &Bench| {
        let texts = bench
            .rt
            .elements()
            .into_iter()
            .filter_map(|shown| shown.text);
        texts
            .filter(|text| ["24 hours", "90 days", "12345", "(114.6 GB)"].contains(&text.as_str()))
            .count()
    };
    bench.visit(Route::History, &music);
    bench.rt.click("history-Stats");
    bench.serve(&music);
    let own = periods(&bench);
    assert_eq!(own, 2 + 5 * 3 * 2);
    assert_eq!(bench.problems(), Vec::<String>::new());
    bench.visit(Route::Admin(AdminTab::Users), &music);
    assert_eq!(periods(&bench), own * music.users.len());
}
