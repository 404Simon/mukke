use std::collections::HashSet;
use std::io::{IsTerminal, Read, Write, stdout};
use std::path::PathBuf;
use std::sync::mpsc::channel;

use anyhow::{Context, Result, anyhow, bail};
use clap::{Args, Parser, Subcommand, ValueEnum};
use mukke_api::Id;
use mukke_api::entities::LikeKind;
use mukke_api::realtime::{EnqueueMode, QueueOp, RepeatMode};
use mukke_api::similar::{RadioRequest, TrackIds};
use mukke_desktop_core::client::Client;
use mukke_desktop_core::library::{Hit, Library, SearchIndex};
use mukke_desktop_core::protocol::{
    Control, Credentials, EternalStatus, Event, Method, Pin, Request, Response, Status,
};
use mukke_desktop_core::text::fold;
use serde_json::json;

const RADIO_LENGTH: usize = 40;

/// Control mukke from the command line
#[derive(Parser)]
#[command(name = "mukke", version)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Run the background player
    Daemon,
    /// Log in to a mukke server
    Login {
        server: String,
        username: Option<String>,
        /// Log in as a guest with a PIN
        #[arg(long, conflicts_with = "username")]
        guest: bool,
        /// Send an HTTP header with every request, like 'P-Access-Token: secret'
        #[arg(short = 'H', long = "header", value_name = "NAME: VALUE", value_parser = parse_header)]
        headers: Vec<(String, String)>,
    },
    /// Log out and delete everything stored on this computer
    Logout,
    /// Show what is playing
    Status {
        #[arg(long)]
        json: bool,
        /// Print a new line whenever something changes
        #[arg(long)]
        follow: bool,
    },
    /// Resume playback, or play the best match
    Play(Selection),
    /// Pause playback
    Pause,
    /// Play or pause
    Toggle,
    /// Skip to the next song
    Next,
    /// Go back to the start of the song or to the previous one
    Previous,
    /// Jump to 1:23 or 83, or move by +10 or -10 seconds
    #[command(allow_hyphen_values = true)]
    Seek { position: String },
    /// Show or change the volume: 50, +5 or -5
    #[command(allow_hyphen_values = true)]
    Volume { percent: Option<String> },
    /// Turn shuffle on or off
    Shuffle { mode: Option<Switch> },
    /// Turn repeat on or off
    Repeat { mode: Option<Repeat> },
    /// Loop the song endlessly
    Eternal { mode: Option<Switch> },
    /// Like or unlike the current song
    Like,
    /// Show the queue, or add the best match to it
    Queue {
        #[command(flatten)]
        selection: Selection,
        /// Play it after the current song
        #[arg(long)]
        next: bool,
    },
    /// Play songs that sound like the current one or the best match
    Radio(Selection),
    /// Search the library
    Search { query: Vec<String> },
    /// List every song in the library
    Library {
        #[arg(long)]
        json: bool,
    },
    /// List the devices
    Devices,
    /// Move playback to a device, by default to this one
    Transfer { device: Option<String> },
    /// Keep the best match for offline playback
    Download {
        #[command(flatten)]
        selection: Selection,
        /// Remove it from this computer
        #[arg(long)]
        remove: bool,
    },
    /// Show what is stored for offline playback
    Downloads,
    /// Upload audio files to the server
    Upload { files: Vec<PathBuf> },
}

#[derive(Args)]
#[group(multiple = false)]
pub struct Selection {
    /// Find a song, album, artist or playlist
    query: Vec<String>,
    #[arg(long, num_args = 1..)]
    album: Vec<String>,
    #[arg(long, num_args = 1..)]
    artist: Vec<String>,
    #[arg(long, num_args = 1..)]
    playlist: Vec<String>,
    /// The songs you like
    #[arg(long)]
    liked: bool,
}

#[derive(Clone, Copy, ValueEnum)]
pub enum Switch {
    On,
    Off,
}

#[derive(Clone, Copy, ValueEnum)]
pub enum Repeat {
    Off,
    All,
    One,
}

struct Found {
    label: String,
    tracks: Vec<Id>,
    pin: Option<Pin>,
}

impl Selection {
    fn is_empty(&self) -> bool {
        !self.liked
            && [&self.query, &self.album, &self.artist, &self.playlist]
                .iter()
                .all(|words| words.is_empty())
    }

    fn find(&self, library: &Library) -> Result<Found> {
        if self.liked {
            return Ok(Found {
                label: "Liked songs".to_owned(),
                tracks: library.liked_tracks(),
                pin: Some(Pin::Liked),
            });
        }
        if !self.playlist.is_empty() {
            return find_playlist(library, &self.playlist.join(" "));
        }
        let (words, wanted): (_, fn(&Hit) -> bool) = if !self.album.is_empty() {
            (&self.album, |hit| matches!(hit, Hit::Album(_)))
        } else if !self.artist.is_empty() {
            (&self.artist, |hit| matches!(hit, Hit::Artist(_)))
        } else {
            (&self.query, |_| true)
        };
        let query = words.join(" ");
        let hits = SearchIndex::new(library).search(library, &query, usize::MAX);
        match hits.into_iter().find(wanted) {
            Some(hit) => Ok(open_hit(library, hit)),
            None if wanted(&Hit::Track(0)) => find_playlist(library, &query),
            None => bail!("nothing found for \"{query}\""),
        }
    }
}

fn find_playlist(library: &Library, name: &str) -> Result<Found> {
    let wanted = fold(name);
    let playlists = library.playlists();
    let playlist = playlists
        .iter()
        .find(|playlist| fold(&playlist.name) == wanted)
        .or_else(|| {
            playlists
                .iter()
                .find(|playlist| fold(&playlist.name).contains(&wanted))
        })
        .with_context(|| format!("nothing found for \"{name}\""))?;
    Ok(Found {
        label: playlist.name.clone(),
        tracks: library.playlist_tracks(playlist.id),
        pin: Some(Pin::Playlist(playlist.id)),
    })
}

fn open_hit(library: &Library, hit: Hit) -> Found {
    let data = library.data();
    match hit {
        Hit::Artist(index) => Found {
            label: data.artists[index].name.clone(),
            tracks: library.artist_tracks(data.artists[index].id).to_vec(),
            pin: None,
        },
        Hit::Album(index) => Found {
            label: data.albums[index].title.clone(),
            tracks: library.album_tracks(data.albums[index].id).to_vec(),
            pin: Some(Pin::Album(data.albums[index].id)),
        },
        Hit::Track(index) => Found {
            label: data.tracks[index].title.clone(),
            tracks: vec![data.tracks[index].id],
            pin: Some(Pin::Track(data.tracks[index].id)),
        },
    }
}

pub fn run(command: Command) -> Result<()> {
    if let Command::Status { json, follow: true } = command {
        return follow_status(json);
    }
    let session = Session {
        client: Client::connect_or_start(|_| {})?,
    };
    session.run(command)
}

struct Session {
    client: Client,
}

impl Session {
    fn run(&self, command: Command) -> Result<()> {
        match command {
            Command::Daemon => unreachable!("the daemon does not talk to itself"),
            Command::Login {
                server,
                username,
                guest,
                headers,
            } => self.login(server, username, guest, headers),
            Command::Logout => self.send(Request::Logout),
            Command::Status { json, .. } => print_status(&self.status()?, json),
            Command::Play(selection) if selection.is_empty() => self.control(Control::Play),
            Command::Play(selection) => {
                let found = selection.find(&self.library()?)?;
                writeln!(stdout(), "{}", found.label)?;
                self.play(found.tracks, found.label)
            }
            Command::Pause => self.control(Control::Pause),
            Command::Toggle => self.control(Control::Toggle),
            Command::Next => self.control(Control::Next),
            Command::Previous => self.control(Control::Previous),
            Command::Seek { position } => self.control(parse_seek(&position)?),
            Command::Volume { percent: None } => {
                writeln!(stdout(), "{:.0}", self.status()?.playback.volume * 100.0)?;
                Ok(())
            }
            Command::Volume {
                percent: Some(percent),
            } => self.control(parse_volume(&percent)?),
            Command::Shuffle { mode } => {
                let now = self.status()?.playback.shuffle;
                self.control(Control::SetShuffle(switched(mode, now)))
            }
            Command::Repeat { mode } => {
                let mode = match mode {
                    Some(Repeat::Off) => RepeatMode::Off,
                    Some(Repeat::All) => RepeatMode::All,
                    Some(Repeat::One) => RepeatMode::One,
                    None => match self.status()?.playback.repeat {
                        RepeatMode::Off => RepeatMode::All,
                        RepeatMode::All => RepeatMode::One,
                        RepeatMode::One => RepeatMode::Off,
                    },
                };
                self.control(Control::SetRepeat(mode))
            }
            Command::Eternal { mode } => {
                let now = self.status()?.playback.eternal != EternalStatus::Off;
                self.control(Control::SetEternal(switched(mode, now)))
            }
            Command::Like => {
                let status = self.status()?;
                let id = status.playback.track_id.context("nothing is playing")?;
                self.send(Request::SetLiked {
                    kind: LikeKind::Track,
                    ids: vec![id],
                    liked: !status.liked,
                })
            }
            Command::Queue { selection, .. } if selection.is_empty() => self.print_queue(),
            Command::Queue { selection, next } => {
                let found = selection.find(&self.library()?)?;
                writeln!(stdout(), "{}", found.label)?;
                self.control(Control::Queue(QueueOp::Enqueue {
                    track_ids: found.tracks,
                    mode: if next {
                        EnqueueMode::Next
                    } else {
                        EnqueueMode::Last
                    },
                }))
            }
            Command::Radio(selection) => self.radio(&selection),
            Command::Search { query } => self.search(&query.join(" ")),
            Command::Library { json } => print_library(&self.library()?, json),
            Command::Devices => self.print_devices(),
            Command::Transfer { device } => self.transfer(device),
            Command::Download { selection, remove } => {
                let found = selection.find(&self.library()?)?;
                let pin = found
                    .pin
                    .context("pick a song, an album or a playlist to download")?;
                writeln!(stdout(), "{}", found.label)?;
                self.send(Request::SetPinned {
                    pin,
                    pinned: !remove,
                })
            }
            Command::Downloads => self.print_downloads(),
            Command::Upload { files } => {
                for file in files {
                    let path = file
                        .canonicalize()
                        .with_context(|| format!("could not read {}", file.display()))?;
                    self.send(Request::Upload {
                        path,
                        playlist_id: None,
                    })?;
                    writeln!(stdout(), "{}", file.display())?;
                }
                Ok(())
            }
        }
    }

    fn send(&self, request: Request) -> Result<()> {
        self.client.request(request).map(drop)
    }

    fn control(&self, control: Control) -> Result<()> {
        self.send(Request::Control(control))
    }

    fn play(&self, track_ids: Vec<Id>, label: String) -> Result<()> {
        self.control(Control::PlayTracks {
            track_ids,
            start: None,
            label: Some(label),
            shuffle: false,
        })
    }

    fn status(&self) -> Result<Status> {
        match self.client.request(Request::Status)? {
            Response::Status(status) => Ok(*status),
            _ => Err(anyhow!("unexpected answer from the daemon")),
        }
    }

    fn library(&self) -> Result<Library> {
        match self.client.request(Request::Library)? {
            Response::Library(data) => Ok(Library::new(data)),
            _ => Err(anyhow!("unexpected answer from the daemon")),
        }
    }

    fn login(
        &self,
        server: String,
        username: Option<String>,
        guest: bool,
        headers: Vec<(String, String)>,
    ) -> Result<()> {
        let credentials = if guest {
            Credentials::Guest {
                pin: ask("PIN: ", false)?,
            }
        } else {
            Credentials::Password {
                username: username.map_or_else(|| ask("Username: ", false), Ok)?,
                password: ask("Password: ", true)?,
            }
        };
        self.send(Request::Login {
            server,
            headers: headers.into_iter().collect(),
            credentials,
        })
    }

    fn radio(&self, selection: &Selection) -> Result<()> {
        let (label, seeds) = if selection.is_empty() {
            let status = self.status()?;
            let id = status.playback.track_id.context("nothing is playing")?;
            (status.title.unwrap_or_default(), vec![id])
        } else {
            let found = selection.find(&self.library()?)?;
            (found.label, found.tracks)
        };
        let request = RadioRequest {
            seeds: seeds.clone(),
            exclude: Vec::new(),
            limit: Some(RADIO_LENGTH),
        };
        let found: TrackIds = self
            .client
            .request(Request::Api {
                method: Method::Post,
                path: "radio".to_owned(),
                body: Some(json!(request)),
            })?
            .into_value()?;
        if found.track_ids.is_empty() {
            bail!("no song in your library is similar to this");
        }
        let tracks = if seeds.len() == 1 {
            seeds.into_iter().chain(found.track_ids).collect()
        } else {
            found.track_ids
        };
        self.play(tracks, format!("{label} radio"))
    }

    fn search(&self, query: &str) -> Result<()> {
        let library = self.library()?;
        let hits = SearchIndex::new(&library).search(&library, query, 30);
        let data = library.data();
        for hit in hits {
            match hit {
                Hit::Artist(index) => writeln!(stdout(), "artist  {}", data.artists[index].name)?,
                Hit::Album(index) => {
                    let album = &data.albums[index];
                    let artist = library.artist_name(album.artist_id);
                    writeln!(stdout(), "album   {} - {artist}", album.title)?;
                }
                Hit::Track(index) => {
                    let track = &data.tracks[index];
                    writeln!(
                        stdout(),
                        "song    {} - {}",
                        track.title,
                        library.artist_names(track)
                    )?;
                }
            }
        }
        Ok(())
    }

    fn print_queue(&self) -> Result<()> {
        let (status, library) = (self.status()?, self.library()?);
        for (index, item) in status.queue.items.iter().enumerate() {
            let marker = if i64::try_from(index) == Ok(status.queue.index) {
                '>'
            } else {
                ' '
            };
            if let Some(track) = library.track(item.track_id) {
                let artists = library.artist_names(track);
                writeln!(stdout(), "{marker} {} - {artists}", track.title)?;
            }
        }
        Ok(())
    }

    fn print_devices(&self) -> Result<()> {
        let playback = self.status()?.playback;
        for device in &playback.devices {
            let is_active = playback.active_device == Some(device.id);
            let marker = if is_active { '>' } else { ' ' };
            let own = if device.id == playback.own_device {
                " (this device)"
            } else {
                ""
            };
            writeln!(stdout(), "{marker} {}{own}", device.name)?;
        }
        Ok(())
    }

    fn transfer(&self, device: Option<String>) -> Result<()> {
        let playback = self.status()?.playback;
        let id = match device {
            None => playback.own_device,
            Some(name) => {
                let wanted = fold(&name);
                let mut devices = playback.devices.iter();
                devices
                    .find(|device| fold(&device.name).contains(&wanted))
                    .with_context(|| format!("no device is called \"{name}\""))?
                    .id
            }
        };
        self.control(Control::Transfer(id))
    }

    fn print_downloads(&self) -> Result<()> {
        let (sender, receiver) = channel();
        let client = Client::connect(move |event| {
            if let Event::Downloads(downloads) = event {
                let _ = sender.send(downloads);
            }
        })?;
        client.request(Request::Subscribe)?;
        let downloads = receiver.recv()?;
        let library = self.library()?;
        for pin in &downloads.pins {
            let name = match pin {
                Pin::Track(id) => library.track(*id).map(|track| track.title.as_str()),
                Pin::Album(id) => library.album(*id).map(|album| album.title.as_str()),
                Pin::Playlist(id) => library.playlist(*id).map(|playlist| playlist.name.as_str()),
                Pin::Liked => Some("Liked songs"),
            };
            writeln!(stdout(), "{}", name.unwrap_or("Removed from the library"))?;
        }
        writeln!(
            stdout(),
            "{} of {} songs, {} MB",
            downloads.ready.len(),
            downloads.wanted,
            downloads.bytes / 1_000_000
        )?;
        if let Some(problem) = downloads.problem {
            writeln!(stdout(), "{problem}")?;
        }
        Ok(())
    }
}

fn switched(mode: Option<Switch>, now: bool) -> bool {
    mode.map_or(!now, |mode| matches!(mode, Switch::On))
}

fn follow_status(json: bool) -> Result<()> {
    let (sender, receiver) = channel();
    let client = Client::connect_or_start(move |event| {
        let relevant = matches!(
            event,
            Event::Playback(_) | Event::Library(_) | Event::Account(_)
        );
        if relevant {
            let _ = sender.send(());
        }
    })?;
    client.request(Request::Subscribe)?;
    let session = Session { client };
    while receiver.recv().is_ok() {
        while receiver.try_recv().is_ok() {}
        print_status(&session.status()?, json)?;
        stdout().flush()?;
    }
    bail!("the daemon stopped")
}

fn print_library(library: &Library, json: bool) -> Result<()> {
    let data = library.data();
    if !json {
        for track in &data.tracks {
            writeln!(
                stdout(),
                "{} - {}",
                track.title,
                library.artist_names(track)
            )?;
        }
        return Ok(());
    }
    let liked: HashSet<Id> = library.liked_tracks().into_iter().collect();
    let tracks: Vec<_> = data
        .tracks
        .iter()
        .map(|track| {
            let artists: Vec<_> = track
                .artist_ids
                .iter()
                .map(|id| library.artist_name(*id))
                .collect();
            json!({
                "id": track.id,
                "title": track.title,
                "artists": artists,
                "album": library.album(track.album_id).map(|album| &album.title),
                "durationMs": track.duration_ms,
                "liked": liked.contains(&track.id),
            })
        })
        .collect();
    writeln!(stdout(), "{}", serde_json::to_string_pretty(&tracks)?)?;
    Ok(())
}

fn print_status(status: &Status, json: bool) -> Result<()> {
    if json {
        writeln!(stdout(), "{}", serde_json::to_string(status)?)?;
        return Ok(());
    }
    if status.account.is_none() {
        writeln!(stdout(), "Not logged in")?;
        return Ok(());
    }
    let (Some(title), Some(artist)) = (&status.title, &status.artist) else {
        writeln!(stdout(), "Nothing is playing")?;
        return Ok(());
    };
    let playback = &status.playback;
    let state = if playback.playing {
        "Playing"
    } else {
        "Paused"
    };
    let device = playback
        .remote_device()
        .map_or_else(String::new, |device| format!(" on {}", device.name));
    writeln!(
        stdout(),
        "{state}{device}: {title} - {artist} ({} / {})",
        clock(playback.position_ms),
        clock(playback.duration_ms)
    )?;
    Ok(())
}

fn clock(milliseconds: i64) -> String {
    let seconds = milliseconds / 1000;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

fn parse_seek(position: &str) -> Result<Control> {
    let invalid = || format!("\"{position}\" is not a position");
    let (sign, digits) = match position.split_at_checked(1) {
        Some(("+", rest)) => (Some(1), rest),
        Some(("-", rest)) => (Some(-1), rest),
        _ => (None, position),
    };
    let mut seconds = 0_i64;
    for part in digits.split(':') {
        let part: u32 = part.parse().with_context(invalid)?;
        seconds = seconds
            .checked_mul(60)
            .and_then(|seconds| seconds.checked_add(part.into()))
            .with_context(invalid)?;
    }
    let milliseconds = seconds.checked_mul(1000).with_context(invalid)?;
    Ok(match sign {
        Some(sign) => Control::SeekBy(sign * milliseconds),
        None => Control::SeekTo(milliseconds),
    })
}

fn parse_volume(percent: &str) -> Result<Control> {
    let digits = percent.trim_end_matches('%');
    let value: f64 = digits
        .parse()
        .with_context(|| format!("\"{percent}\" is not a volume"))?;
    if digits.starts_with(['+', '-']) {
        Ok(Control::ChangeVolume(value / 100.0))
    } else {
        Ok(Control::SetVolume(value / 100.0))
    }
}

fn parse_header(header: &str) -> Result<(String, String)> {
    let (name, value) = header
        .split_once(':')
        .with_context(|| format!("\"{header}\" is not a header"))?;
    Ok((name.trim().to_owned(), value.trim().to_owned()))
}

fn ask(question: &str, secret: bool) -> Result<String> {
    if !std::io::stdin().is_terminal() {
        let mut answer = String::new();
        std::io::stdin().read_to_string(&mut answer)?;
        return Ok(answer.trim_end().to_owned());
    }
    if secret {
        return Ok(rpassword::prompt_password(question)?);
    }
    print!("{question}");
    stdout().flush()?;
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer)?;
    Ok(answer.trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_are_absolute_or_relative() {
        assert!(matches!(parse_seek("1:23"), Ok(Control::SeekTo(83_000))));
        assert!(matches!(parse_seek("+10"), Ok(Control::SeekBy(10_000))));
        assert!(matches!(parse_seek("-1:00"), Ok(Control::SeekBy(-60_000))));
        assert!(parse_seek("soon").is_err());
        assert!(parse_seek("").is_err());
    }

    #[test]
    fn a_header_is_split_at_the_first_colon() {
        let header = parse_header("X-Token: a:b ").expect("header");
        assert_eq!(header, ("X-Token".to_owned(), "a:b".to_owned()));
        assert!(parse_header("X-Token").is_err());
    }

    #[test]
    fn volumes_are_absolute_or_relative() {
        assert!(
            matches!(parse_volume("50%"), Ok(Control::SetVolume(volume)) if (volume - 0.5).abs() < 1e-9)
        );
        assert!(
            matches!(parse_volume("-5"), Ok(Control::ChangeVolume(delta)) if (delta + 0.05).abs() < 1e-9)
        );
        assert!(parse_volume("loud").is_err());
    }

    #[test]
    fn the_commands_are_well_formed() {
        <Cli as clap::CommandFactory>::command().debug_assert();
    }
}
