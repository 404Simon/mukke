use std::path::{Path, PathBuf};

use mukke_api::Id;
use mukke_api::ingest::{
    CreateIngestJob, IngestAlbumTrack, IngestJob, IngestJobItem, IngestJobsPage, IngestKind,
    IngestSearchResult, IngestSource, IngestStage, IngestStatus,
};
use mukke_desktop_core::protocol::{Method, Request};
use rune::{
    Cursor, El, FileDialogFilesResult, FileDialogOptions, ScrollSpec, TextEdit, Tx, col, el, row,
    text,
};
use serde_json::{Value, json};

use crate::dialogs::Dialog;
use crate::format::{count, rounded_time};
use crate::icons::Icon;
use crate::menu::{Anchor, Entry, Menu};
use crate::pages::Page;
use crate::shell::{Frame, page_header};
use crate::state::{Route, State};
use crate::theme::{self, GUTTER, ICON, Palette, RADIUS, RADIUS_LARGE, poster, tabular};
use crate::widgets::{
    Button, Size, Variant, alert, centered_spinner, clearable, empty_state, field, hoverable,
    icon_button, letter_cover, picture, pill, progress_bar, search_field, select, spinner,
};

const EXTENSIONS: [&str; 5] = ["mp3", "opus", "ogg", "flac", "m4a"];
const JOBS_PAGE: usize = 100;
const SEARCH_FIELD: &str = "ingest-search";
pub const SEARCH_DELAY: f64 = 0.25;

struct Upload {
    path: PathBuf,
    name: String,
    progress: f32,
    error: Option<String>,
}

pub struct Ingest {
    query: TextEdit,
    kind: IngestKind,
    typed_at: Option<f64>,
    searched: Option<(String, IngestKind)>,
    searching: bool,
    results: Vec<IngestSearchResult>,
    error: Option<String>,
    queued: Vec<String>,
    jobs: Vec<IngestJob>,
    more_jobs: Option<String>,
    loaded: bool,
    uploads: Vec<Upload>,
    pub album: Option<AlbumPreview>,
    dragging: bool,
}

impl Default for Ingest {
    fn default() -> Self {
        Self {
            query: TextEdit::default(),
            kind: IngestKind::Song,
            typed_at: None,
            searched: None,
            searching: false,
            results: Vec::new(),
            error: None,
            queued: Vec::new(),
            jobs: Vec::new(),
            more_jobs: None,
            loaded: false,
            uploads: Vec::new(),
            album: None,
            dragging: false,
        }
    }
}

pub struct AlbumPreview {
    pub result: IngestSearchResult,
    pub tracks: Option<Result<Vec<IngestAlbumTrack>, String>>,
}

fn is_active(job: &IngestJob) -> bool {
    matches!(job.status, IngestStatus::Queued | IngestStatus::Running)
}

impl Ingest {
    pub fn update(&mut self, job: IngestJob) {
        match self.jobs.iter_mut().find(|known| known.id == job.id) {
            Some(known) if known.updated_at <= job.updated_at => *known = job,
            Some(_) => {}
            None => self.jobs.push(job),
        }
    }

    pub fn remove(&mut self, id: Id) {
        self.jobs.retain(|job| job.id != id);
    }

    pub fn uploading(&mut self, path: &Path, progress: f32) {
        let mut uploads = self.uploads.iter_mut();
        if let Some(upload) = uploads.find(|upload| upload.path == path) {
            upload.progress = progress;
        }
    }

    pub fn active_jobs(&self) -> usize {
        self.jobs.iter().filter(|job| is_active(job)).count()
    }

    pub fn search_due(&self) -> Option<f64> {
        self.typed_at.map(|at| at + SEARCH_DELAY)
    }
}

pub fn load(s: &State) {
    load_jobs(s, None);
}

fn load_jobs(s: &State, cursor: Option<&str>) {
    let mut path = format!("ingest/jobs?limit={JOBS_PAGE}");
    if let Some(cursor) = cursor {
        path = format!("{path}&cursor={}", encode(cursor));
    }
    s.link().call(
        Method::Get,
        path,
        None,
        |s: &mut State, page: Result<IngestJobsPage, String>, tx| match page {
            Ok(page) => {
                s.ingest.loaded = true;
                s.ingest.more_jobs = page.next_cursor;
                for job in page.items {
                    s.ingest.update(job);
                }
            }
            Err(message) => s.toast(message, tx),
        },
    );
}

fn is_link(query: &str) -> bool {
    !query.contains(char::is_whitespace)
        && (query.contains("://") || query.to_lowercase().starts_with("www."))
}

pub fn open(s: &mut State, tx: &mut Tx) {
    s.open(Route::AddMusic, tx);
    tx.focus_when_shown(SEARCH_FIELD, false);
}

pub fn find(s: &mut State, query: &str, kind: IngestKind, tx: &mut Tx) {
    open(s, tx);
    s.ingest.query = TextEdit::new(query);
    s.ingest.kind = kind;
    s.ingest.typed_at = Some(tx.clock() - SEARCH_DELAY);
    tx.request_poll();
}

pub fn search(s: &mut State) {
    s.ingest.typed_at = None;
    let query = s.ingest.query.text.trim().to_owned();
    if query.is_empty() || is_link(&query) {
        s.ingest.results.clear();
        s.ingest.searched = None;
        s.ingest.searching = false;
        s.ingest.error = None;
        return;
    }
    let kind = s.ingest.kind;
    let wanted = (query, kind);
    if s.ingest.searched.as_ref() == Some(&wanted) {
        return;
    }
    s.ingest.searching = true;
    s.ingest.error = None;
    s.ingest.searched = Some(wanted.clone());
    let name = match kind {
        IngestKind::Song => "song",
        IngestKind::Album => "album",
    };
    let path = format!("ingest/search?kind={name}&q={}", encode(&wanted.0));
    s.link().call(
        Method::Get,
        path,
        None,
        move |s: &mut State, found: Result<Vec<IngestSearchResult>, String>, _| {
            if s.ingest.searched.as_ref() != Some(&wanted) {
                return;
            }
            s.ingest.searching = false;
            match found {
                Ok(results) => s.ingest.results = results,
                Err(message) => {
                    s.ingest.results.clear();
                    s.ingest.error = Some(message);
                }
            }
        },
    );
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                char::from(byte).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

fn target_playlist(s: &State) -> Option<Id> {
    let chosen = s.settings.ingest_playlist?;
    s.library.playlist(chosen).map(|playlist| playlist.id)
}

fn start(s: &mut State, source: IngestSource, key: String) {
    let playlist_id = target_playlist(s);
    let job = CreateIngestJob {
        source,
        playlist_id,
        force: None,
    };
    create(s, job, key);
}

fn create(s: &mut State, job: CreateIngestJob, key: String) {
    s.ingest.queued.push(key.clone());
    s.link().call(
        Method::Post,
        "ingest/jobs",
        Some(json!(job)),
        move |s: &mut State, job: Result<IngestJob, String>, tx| match job {
            Ok(job) => s.ingest.update(job),
            Err(message) => {
                s.ingest.queued.retain(|queued| *queued != key);
                s.toast(message, tx);
            }
        },
    );
}

fn submit(s: &mut State) {
    let query = s.ingest.query.text.trim().to_owned();
    if is_link(&query) {
        s.ingest.query = TextEdit::default();
        start(s, IngestSource::Url { url: query.clone() }, query);
    } else if let Some(first) = s.ingest.results.first().cloned() {
        choose(s, first);
    }
}

fn result_key(result: &IngestSearchResult) -> String {
    format!("{:?}:{}", result.kind, result.source_id)
}

fn choose(s: &mut State, result: IngestSearchResult) {
    if result.kind == IngestKind::Song {
        let key = result_key(&result);
        let source = IngestSource::Ytmusic {
            kind: result.kind,
            source_id: result.source_id,
            tracks: None,
        };
        start(s, source, key);
        return;
    }
    let source_id = result.source_id.clone();
    s.ingest.album = Some(AlbumPreview {
        result,
        tracks: None,
    });
    s.dialog = Some(Dialog::IngestAlbum);
    s.link().call(
        Method::Get,
        format!("ingest/albums/{}", encode(&source_id)),
        None,
        move |s: &mut State, tracks: Result<Vec<IngestAlbumTrack>, String>, _| {
            if let Some(album) = &mut s.ingest.album
                && album.result.source_id == source_id
            {
                album.tracks = Some(tracks);
            }
        },
    );
}

pub fn download_album(s: &mut State) {
    s.dialog = None;
    if let Some(album) = s.ingest.album.take() {
        let key = result_key(&album.result);
        let source = IngestSource::Ytmusic {
            kind: IngestKind::Album,
            source_id: album.result.source_id,
            tracks: None,
        };
        start(s, source, key);
    }
}

fn upload(s: &mut State, paths: Vec<PathBuf>) {
    let playlist_id = target_playlist(s);
    for path in paths {
        let name = path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let supported = path.extension().is_some_and(|extension| {
            let extension = extension.to_string_lossy().to_lowercase();
            EXTENSIONS.contains(&extension.as_str())
        });
        s.ingest.uploads.push(Upload {
            path: path.clone(),
            name,
            progress: 0.0,
            error: (!supported).then(|| "Unsupported audio format".to_owned()),
        });
        if !supported {
            continue;
        }
        let request = Request::Upload {
            path: path.clone(),
            playlist_id,
        };
        s.link()
            .send(request, move |s: &mut State, answer, _| match answer {
                Ok(_) => s.ingest.uploads.retain(|upload| upload.path != path),
                Err(message) => {
                    let mut uploads = s.ingest.uploads.iter_mut();
                    if let Some(upload) = uploads.find(|upload| upload.path == path) {
                        upload.error = Some(message);
                    }
                }
            });
    }
}

fn pick_files(tx: &mut Tx) {
    let options = FileDialogOptions {
        title: "Upload audio files".to_owned(),
        filters: vec![("Audio".to_owned(), EXTENSIONS.map(str::to_owned).to_vec())],
        ..FileDialogOptions::default()
    };
    tx.open_files(
        options,
        |s: &mut State, picked: FileDialogFilesResult, tx| match picked {
            Ok(Some(paths)) => upload(s, paths),
            Ok(None) => {}
            Err(error) => s.toast(error.to_string(), tx),
        },
    );
}

pub fn drop_zone(page: El) -> El {
    page.on_drop_hover_within(|s: &mut State, over, _: &mut Tx| s.ingest.dragging = over)
        .on_drop_files(|s: &mut State, paths: &[PathBuf], _: &mut Tx| {
            s.ingest.dragging = false;
            upload(s, paths.to_vec());
        })
}

fn playlist_select(s: &State, p: &Palette) -> El {
    let chosen = target_playlist(s)
        .and_then(|id| s.library.playlist(id))
        .map_or("Library only", |playlist| playlist.name.as_str());
    select(p, "ingest-playlist", "Playlist", chosen).on_press(|s: &mut State| {
        let now = target_playlist(s);
        let mut entries = vec![Entry::choice("Library only", now.is_none(), |s, _| {
            s.save_settings(|settings| settings.ingest_playlist = None);
        })];
        entries.extend(s.library.playlists().into_iter().map(|playlist| {
            let id = playlist.id;
            Entry::choice(playlist.name.clone(), now == Some(id), move |s, _| {
                s.save_settings(|settings| settings.ingest_playlist = Some(id));
            })
        }));
        let anchor = Anchor::Below("ingest-playlist".to_owned());
        s.menu = Some(Menu::new(anchor, entries));
    })
}

pub fn view(s: &State, p: &Palette, frame: Frame) -> Page {
    let pick = Button::new("Upload files")
        .icon(Icon::Upload)
        .variant(Variant::Outline)
        .build(p, "upload-files")
        .on_press(|_: &mut State, tx: &mut Tx| pick_files(tx));
    let tools = vec![pick, playlist_select(s, p)];
    let header = page_header(p, "Add music", None, tools);
    let (find, jobs) = (finder(s, p), jobs(s, p));
    let content = if frame.width >= 1024.0 {
        let free = frame.width - GUTTER * 2.0 - 40.0;
        row()
            .px(GUTTER)
            .gap(40.0)
            .items_start()
            .child(find.w(free * 0.6))
            .child(jobs.w(free * 0.4))
    } else {
        col().px(GUTTER).gap(32.0).child(find).child(jobs)
    };
    let mut parts = vec![header, content];
    if s.ingest.dragging {
        parts.push(
            el().size(frame.width, frame.height)
                .absolute(0.0, 0.0)
                .center()
                .fill(p.primary)
                .hit()
                .child(
                    text("Drop it")
                        .font(poster(72.0))
                        .color(p.primary_foreground),
                ),
        );
    }
    Page::plain(p, "Add music", parts)
}

fn finder(s: &State, p: &Palette) -> El {
    let ingest = &s.ingest;
    let query = ingest.query.text.trim();
    let input = field(p, &ingest.query, SEARCH_FIELD, "Song, album or link")
        .on_edit(|s: &mut State| &mut s.ingest.query)
        .on_input_change(|s: &mut State, tx: &mut Tx| {
            s.ingest.typed_at = Some(tx.clock());
            tx.wake_after(std::time::Duration::from_secs_f64(SEARCH_DELAY));
        })
        .on_submit(|s: &mut State, _: &mut Tx| submit(s));
    let input = clearable(
        p,
        search_field(p, input, 52.0),
        "clear-ingest-search",
        !ingest.query.text.is_empty(),
        |s: &mut State, tx: &mut Tx| {
            s.ingest.query.replace_text("");
            search(s);
            tx.focus(SEARCH_FIELD, false);
        },
    );
    let element = col().gap(16.0).child(input);
    if is_link(query) {
        return element.child(
            row().child(
                Button::new("Download link")
                    .icon(Icon::Download)
                    .build(p, "download-link")
                    .on_press(|s: &mut State| submit(s)),
            ),
        );
    }
    let kind = |label: &str, value: IngestKind| {
        pill(
            p,
            format!("kind-{label}"),
            label,
            None,
            ingest.kind == value,
        )
        .on_press(move |s: &mut State| {
            s.ingest.kind = value;
            search(s);
        })
    };
    let element = element.child(
        row()
            .gap(6.0)
            .child(kind("Songs", IngestKind::Song))
            .child(kind("Albums", IngestKind::Album)),
    );
    if query.is_empty() {
        return element;
    }
    let note = |content: String| {
        text(content)
            .font(theme::BODY)
            .color(p.muted_foreground)
            .padding(8.0)
    };
    let mut list = col().mx(-8.0);
    if ingest.searching && ingest.results.is_empty() {
        list = list.child(
            row()
                .padding(8.0)
                .gap(8.0)
                .items_center()
                .child(spinner(ICON, p.muted_foreground))
                .child(note("Searching…".to_owned()).padding(0.0)),
        );
    } else if let Some(error) = &ingest.error {
        list = list.child(alert(p, error));
    } else if !ingest.searching && ingest.results.is_empty() && ingest.searched.is_some() {
        list = list.child(note(format!("No results for “{query}”.")));
    }
    let rows = ingest.results.iter().map(|result| result_row(s, p, result));
    element.child(list.children(rows))
}

fn thumbnail(s: &State, p: &Palette, url: Option<&String>, name: &str, size: f32) -> El {
    match (url, &s.artwork) {
        (Some(url), Some(artwork)) => picture(p, artwork.picture(url), name, size),
        _ => letter_cover(p.dark, name, size).radius(RADIUS),
    }
}

fn result_meta(result: &IngestSearchResult) -> String {
    let year = result.year.map(|year| year.to_string());
    let parts = if result.kind == IngestKind::Song {
        [
            result.album.clone(),
            year,
            result.duration_ms.map(rounded_time),
        ]
    } else {
        let tracks = result
            .track_count
            .and_then(|count| usize::try_from(count).ok())
            .map(|tracks| count(tracks, "track"));
        [year, tracks, None]
    };
    let parts: Vec<String> = parts.into_iter().flatten().collect();
    parts.join(" · ")
}

fn result_row(s: &State, p: &Palette, result: &IngestSearchResult) -> El {
    let key = result_key(result);
    let queued = s.ingest.queued.contains(&key);
    let glyph = match (queued, result.kind) {
        (true, _) => Icon::Check,
        (_, IngestKind::Song) => Icon::Download,
        (_, IngestKind::Album) => Icon::ChevronRight,
    };
    let mut heading = row().w_full().gap(8.0).items_center().child(
        text(result.title.clone())
            .font(theme::BODY_STRONG)
            .color(p.foreground)
            .truncate(),
    );
    if let Some(known) = &result.in_library {
        let album = known.album_id.or_else(|| {
            let track = s.library.track(known.track_id?)?;
            Some(track.album_id)
        });
        let mut badge = el()
            .key(format!("known-{key}"))
            .px(10.0)
            .py(2.0)
            .radius(10.0)
            .fill(p.wash(0.1))
            .child(
                text("In library")
                    .font(theme::TINY_STRONG)
                    .color(p.foreground),
            );
        if let Some(album) = album {
            badge = badge
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut State, tx: &mut Tx| s.open(Route::Album(album), tx));
        }
        heading = heading.child(badge);
    }
    let line = |content: String| {
        text(content)
            .font(tabular(theme::SMALL))
            .color(p.muted_foreground)
            .truncate()
    };
    let element = row()
        .key(key)
        .role("button")
        .label(result.title.clone())
        .w_full()
        .padding(8.0)
        .gap(12.0)
        .items_center()
        .radius(RADIUS)
        .hover_group()
        .hover_fill(p.wash(0.07))
        .child(thumbnail(
            s,
            p,
            result.thumbnail_url.as_ref(),
            &result.title,
            56.0,
        ))
        .child(
            col()
                .grow(1.0)
                .shrink()
                .child(heading)
                .child(line(result.artists.join(", ")))
                .child(line(result_meta(result))),
        )
        .child(
            el().size(40.0, 40.0)
                .center()
                .radius(20.0)
                .fill(p.wash(if queued { 0.0 } else { 0.1 }))
                .child(glyph.draw(20.0).color(p.tint)),
        );
    if queued {
        return element;
    }
    let chosen = result.clone();
    element
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut State| choose(s, chosen.clone()))
}

pub fn album_dialog(s: &State, p: &Palette) -> El {
    let Some(album) = &s.ingest.album else {
        return centered_spinner(p);
    };
    let result = &album.result;
    let known = match &album.tracks {
        Some(Ok(tracks)) => Some(tracks.len()),
        _ => result
            .track_count
            .and_then(|count| usize::try_from(count).ok()),
    };
    let mut details = vec![result.artists.join(", ")];
    details.extend(result.year.map(|year| year.to_string()));
    details.extend(known.map(|tracks| count(tracks, "track")));
    let head = row()
        .gap(12.0)
        .child(thumbnail(
            s,
            p,
            result.thumbnail_url.as_ref(),
            &result.title,
            80.0,
        ))
        .child(
            col()
                .grow(1.0)
                .shrink()
                .child(
                    text(result.title.clone())
                        .font(poster(30.0))
                        .color(p.foreground)
                        .wrap(),
                )
                .child(
                    text(details.join(" · "))
                        .font(theme::SMALL)
                        .color(p.muted_foreground)
                        .wrap()
                        .mt(4.0),
                ),
        );
    let small = |content: String| {
        text(content)
            .font(tabular(theme::TINY))
            .color(p.muted_foreground)
    };
    let list = match &album.tracks {
        None => centered_spinner(p),
        Some(Err(error)) => alert(p, error),
        Some(Ok(tracks)) => {
            let rows = tracks.iter().enumerate().map(|(index, track)| {
                let position = i64::try_from(index + 1).unwrap_or(0);
                let number = track.track_number.unwrap_or(position);
                row()
                    .py(8.0)
                    .gap(12.0)
                    .items_center()
                    .child(row().w(20.0).justify_end().child(small(number.to_string())))
                    .child(
                        col()
                            .grow(1.0)
                            .shrink()
                            .child(
                                text(track.title.clone())
                                    .font(theme::BODY_MEDIUM)
                                    .color(p.foreground)
                                    .truncate(),
                            )
                            .child(
                                text(track.artists.join(", "))
                                    .font(theme::SMALL)
                                    .color(p.muted_foreground)
                                    .truncate(),
                            ),
                    )
                    .child(small(
                        track.duration_ms.map_or_else(String::new, rounded_time),
                    ))
            });
            col()
                .key("album-tracks-scroll")
                .w_full()
                .max_h(400.0)
                .scroll(ScrollSpec::default())
                .child(col().w_full().children(rows))
        }
    };
    col().w_full().gap(16.0).child(head).child(list).child(
        row()
            .justify_end()
            .gap(8.0)
            .child(
                Button::new("Cancel")
                    .variant(Variant::Outline)
                    .build(p, "album-cancel")
                    .on_press(|s: &mut State| s.dialog = None),
            )
            .child(
                Button::new("Download album")
                    .icon(Icon::Download)
                    .build(p, "album-download")
                    .on_press(|s: &mut State| download_album(s)),
            ),
    )
}

fn jobs(s: &State, p: &Palette) -> El {
    let ingest = &s.ingest;
    let mut element = col().gap(8.0);
    for upload in &ingest.uploads {
        element = element.child(upload_card(p, upload));
    }
    if ingest.jobs.is_empty() {
        return element.child(if ingest.loaded {
            empty_state(
                p,
                Some(Icon::CirclePlus),
                "No downloads yet",
                "Search, paste a link or drop audio files here. They arrive tagged, with cover and lyrics.",
                None,
            )
        } else {
            centered_spinner(p)
        });
    }
    let (mut active, mut finished): (Vec<&IngestJob>, Vec<&IngestJob>) =
        ingest.jobs.iter().partition(|job| is_active(job));
    active.sort_by_key(|job| job.created_at);
    finished.sort_by_key(|job| std::cmp::Reverse(job.created_at));
    let heading = |title: &str, tool: Option<El>| {
        row()
            .h(52.0)
            .items_center()
            .justify_between()
            .child(
                text(title)
                    .role("heading")
                    .font(poster(30.0))
                    .color(p.foreground)
                    .pt(4.0),
            )
            .children(tool)
    };
    if !active.is_empty() {
        element = element
            .child(heading("Running", None))
            .children(active.into_iter().map(|job| job_card(s, p, job)));
    }
    if !finished.is_empty() {
        let clear = Button::new("Clear finished")
            .variant(Variant::Ghost)
            .size(Size::Small)
            .build(p, "clear-finished")
            .on_press(|s: &mut State| {
                s.link().call(
                    Method::Delete,
                    "ingest/jobs",
                    None,
                    |s: &mut State, result: Result<Value, String>, tx| match result {
                        Ok(_) => s.ingest.jobs.retain(is_active),
                        Err(message) => s.toast(message, tx),
                    },
                );
            });
        element = element
            .child(heading("Finished", Some(clear)))
            .children(finished.into_iter().map(|job| job_card(s, p, job)));
    }
    let more = ingest.more_jobs.is_some().then(|| {
        Button::new("Show more")
            .variant(Variant::Outline)
            .build(p, "more-jobs")
            .on_press(|s: &mut State| {
                if let Some(cursor) = s.ingest.more_jobs.take() {
                    load_jobs(s, Some(&cursor));
                }
            })
    });
    element.children(more)
}

fn upload_card(p: &Palette, upload: &Upload) -> El {
    let path = upload.path.clone();
    let mut head = row().gap(8.0).items_center().child(
        col()
            .grow(1.0)
            .shrink()
            .child(
                text(upload.name.clone())
                    .font(theme::BODY_STRONG)
                    .color(p.foreground)
                    .truncate(),
            )
            .child(
                text(upload.error.clone().unwrap_or_else(|| "Uploading".into()))
                    .font(theme::SMALL_MEDIUM)
                    .color(if upload.error.is_some() {
                        p.danger
                    } else {
                        p.tint
                    })
                    .wrap(),
            ),
    );
    head = if upload.error.is_some() {
        head.child(
            icon_button(
                p,
                format!("dismiss-{}", upload.name),
                Icon::Close.draw(ICON).color(p.muted_foreground),
                "Dismiss",
                Variant::Ghost,
            )
            .on_press(move |s: &mut State| {
                s.ingest.uploads.retain(|upload| upload.path != path);
            }),
        )
    } else {
        head.child(percentage(p, upload.progress))
    };
    let card = col()
        .padding(14.0)
        .radius(RADIUS_LARGE)
        .fill(p.wash(0.06))
        .child(head);
    if upload.error.is_some() {
        card
    } else {
        card.child(progress_bar(p, upload.progress).mt(10.0))
    }
}

fn percentage(p: &Palette, progress: f32) -> El {
    text(format!("{:.0}%", progress * 100.0))
        .font(tabular(theme::SMALL))
        .color(p.muted_foreground)
}

fn stage_label(stage: Option<IngestStage>) -> &'static str {
    match stage {
        None => "Queued",
        Some(IngestStage::Resolve) => "Resolving",
        Some(IngestStage::Download) => "Downloading",
        Some(IngestStage::Match) => "Matching",
        Some(IngestStage::Tag) => "Tagging",
        Some(IngestStage::Lyrics) => "Fetching lyrics",
        Some(IngestStage::Replaygain) => "ReplayGain",
        Some(IngestStage::Dedup) => "Checking duplicates",
        Some(IngestStage::Import) => "Importing",
    }
}

fn status_label(job: &IngestJob) -> &'static str {
    match job.status {
        IngestStatus::Running => stage_label(job.stage),
        IngestStatus::Queued => "Queued",
        IngestStatus::Done => "Done",
        IngestStatus::Failed => "Failed",
        IngestStatus::Duplicate => "Duplicate",
        IngestStatus::Cancelled => "Cancelled",
    }
}

#[allow(clippy::cast_possible_truncation)]
fn job_card(s: &State, p: &Palette, job: &IngestJob) -> El {
    let id = job.id;
    let progress = job.progress.clamp(0.0, 1.0) as f32;
    let ink = match job.status {
        IngestStatus::Failed => p.danger,
        IngestStatus::Queued | IngestStatus::Cancelled => p.muted_foreground,
        _ => p.tint,
    };
    let mut head = row().gap(8.0).child(
        col()
            .grow(1.0)
            .shrink()
            .child(
                text(job.title.clone())
                    .font(theme::BODY_STRONG)
                    .color(p.foreground)
                    .truncate(),
            )
            .child(text(status_label(job)).font(theme::SMALL_MEDIUM).color(ink)),
    );
    head = if is_active(job) {
        head.child(percentage(p, progress))
    } else {
        head.child(
            icon_button(
                p,
                format!("job-dismiss-{id}"),
                Icon::Close.draw(ICON).color(p.muted_foreground),
                "Dismiss",
                Variant::Ghost,
            )
            .mt(-4.0)
            .mr(-6.0)
            .on_press(move |s: &mut State| dismiss(s, id)),
        )
    };
    let mut card = col()
        .key(format!("job-{id}"))
        .w_full()
        .padding(14.0)
        .radius(RADIUS_LARGE)
        .fill(p.wash(0.06))
        .child(head);
    if is_active(job) {
        card = card.child(progress_bar(p, progress).mt(10.0));
    }
    let item_error = job.items.iter().find_map(|item| item.error.as_ref());
    if let Some(error) = job.error.as_ref().or(item_error) {
        card = card.child(
            text(error.clone())
                .font(theme::SMALL)
                .color(p.wash(0.8))
                .wrap()
                .mt(4.0),
        );
    }
    let is_duplicate = |item: &&IngestJobItem| {
        item.status == IngestStatus::Duplicate || item.duplicate_of.is_some()
    };
    let duplicates = job.items.iter().filter(is_duplicate);
    card = card.children(duplicates.map(|item| duplicate_line(s, p, item)));
    let actions = job_actions(s, p, job);
    if actions.is_empty() {
        card
    } else {
        card.child(row().mt(10.0).gap(8.0).children(actions))
    }
}

fn duplicate_line(s: &State, p: &Palette, item: &IngestJobItem) -> El {
    let existing = item.duplicate_of.and_then(|id| s.library.track(id));
    let mut element = text(match existing {
        Some(track) => format!(
            "{} is already in the library as {}",
            item.title, track.title
        ),
        None => format!("{} is already in the library", item.title),
    })
    .key(format!("duplicate-{}", item.id))
    .font(theme::SMALL)
    .color(p.wash(0.8))
    .wrap()
    .mt(4.0);
    if let Some(album) = existing.map(|track| track.album_id) {
        element = hoverable(
            element
                .cursor(Cursor::Pointer)
                .group_color(p.tint)
                .on_press(move |s: &mut State, tx: &mut Tx| s.open(Route::Album(album), tx)),
        );
    }
    element
}

fn job_actions(s: &State, p: &Palette, job: &IngestJob) -> Vec<El> {
    let id = job.id;
    let action = |label: &str, icon: Icon| {
        Button::new(label)
            .icon(icon)
            .variant(Variant::Outline)
            .size(Size::Small)
    };
    match job.status {
        IngestStatus::Failed | IngestStatus::Cancelled => vec![
            action("Retry", Icon::Retry)
                .build(p, format!("job-retry-{id}"))
                .on_press(move |s: &mut State| retry(s, id)),
        ],
        IngestStatus::Duplicate => {
            let again = CreateIngestJob {
                source: job.source.clone(),
                playlist_id: job.playlist_id,
                force: Some(true),
            };
            vec![
                action("Download anyway", Icon::Download)
                    .build(p, format!("job-force-{id}"))
                    .on_press(move |s: &mut State| create(s, again.clone(), id.to_string())),
            ]
        }
        IngestStatus::Done => {
            let tracks: Vec<Id> = job.items.iter().filter_map(|item| item.track_id).collect();
            let Some(first) = tracks.first().and_then(|id| s.library.track(*id)) else {
                return Vec::new();
            };
            let (album, title) = (first.album_id, job.title.clone());
            vec![
                action("Play", Icon::Play)
                    .filled()
                    .build(p, format!("job-play-{id}"))
                    .on_press(move |s: &mut State| s.play(tracks.clone(), 0, title.clone())),
                action("Go to album", Icon::Albums)
                    .build(p, format!("job-album-{id}"))
                    .on_press(move |s: &mut State, tx: &mut Tx| {
                        s.open(Route::Album(album), tx);
                    }),
            ]
        }
        IngestStatus::Queued | IngestStatus::Running => Vec::new(),
    }
}

fn retry(s: &State, id: Id) {
    s.link().call(
        Method::Post,
        format!("ingest/jobs/{id}/retry"),
        Some(json!({ "force": false })),
        |s: &mut State, job: Result<IngestJob, String>, tx| match job {
            Ok(job) => s.ingest.update(job),
            Err(message) => s.toast(message, tx),
        },
    );
}

fn dismiss(s: &State, id: Id) {
    s.link().call(
        Method::Delete,
        format!("ingest/jobs/{id}"),
        None,
        move |s: &mut State, result: Result<Value, String>, tx| match result {
            Ok(_) => s.ingest.remove(id),
            Err(message) => s.toast(message, tx),
        },
    );
}
