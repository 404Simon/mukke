use std::path::PathBuf;

use mpris_server::zbus::Result;
use mpris_server::{LoopStatus, Metadata, PlaybackStatus, Player, Time, TrackId};
use mukke_api::Id;
use mukke_api::realtime::RepeatMode;
use mukke_desktop_core::protocol::{Control, Playback};
use tokio::process::Command;
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::watch;
use tokio::task::spawn_local;

use crate::daemon::Input;

const NAME: &str = "mukke";
const SEEK_JUMP_MS: i64 = 1500;

#[derive(Clone)]
pub struct Playing {
    pub playback: Playback,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub artwork: Option<PathBuf>,
}

pub async fn run(
    inputs: UnboundedSender<Input>,
    mut playing: watch::Receiver<Option<Playing>>,
) -> Result<()> {
    let player = Player::builder(NAME)
        .identity(NAME)
        .desktop_entry("mukke")
        .can_raise(true)
        .can_play(true)
        .can_pause(true)
        .can_go_next(true)
        .can_go_previous(true)
        .can_seek(true)
        .can_control(true)
        .build()
        .await?;
    connect(&player, &inputs);
    spawn_local(player.run());
    let mut shown: Option<Playing> = None;
    while playing.changed().await.is_ok() {
        let current = playing.borrow_and_update().clone();
        if let Some(current) = current {
            show(&player, shown.as_ref(), &current).await?;
            shown = Some(current);
        }
    }
    Ok(())
}

fn connect(player: &Player, inputs: &UnboundedSender<Input>) {
    let control = |make: fn() -> Control| {
        let inputs = inputs.clone();
        move |_: &Player| {
            inputs.send(Input::Control(make())).ok();
        }
    };
    player.connect_play(control(|| Control::Play));
    player.connect_pause(control(|| Control::Pause));
    player.connect_stop(control(|| Control::Pause));
    player.connect_play_pause(control(|| Control::Toggle));
    player.connect_next(control(|| Control::Next));
    player.connect_previous(control(|| Control::Previous));
    player.connect_raise(|_| {
        if let Err(error) = Command::new("mukke-desktop").spawn() {
            tracing::warn!(%error, "could not open the window");
        }
    });
    let sender = inputs.clone();
    player.connect_seek(move |_, offset| {
        sender
            .send(Input::Control(Control::SeekBy(offset.as_millis())))
            .ok();
    });
    let sender = inputs.clone();
    player.connect_set_position(move |_, _, position| {
        sender
            .send(Input::Control(Control::SeekTo(position.as_millis())))
            .ok();
    });
    let sender = inputs.clone();
    player.connect_set_volume(move |_, volume| {
        sender.send(Input::Control(Control::SetVolume(volume))).ok();
    });
    let sender = inputs.clone();
    player.connect_set_shuffle(move |_, on| {
        sender.send(Input::Control(Control::SetShuffle(on))).ok();
    });
    let sender = inputs.clone();
    player.connect_set_loop_status(move |_, status| {
        sender
            .send(Input::Control(Control::SetRepeat(match status {
                LoopStatus::None => RepeatMode::Off,
                LoopStatus::Track => RepeatMode::One,
                LoopStatus::Playlist => RepeatMode::All,
            })))
            .ok();
    });
}

async fn show(player: &Player, shown: Option<&Playing>, current: &Playing) -> Result<()> {
    let playback = &current.playback;
    let same_track = shown.is_some_and(|shown| {
        shown.playback.track_id == playback.track_id
            && shown.artwork == current.artwork
            && shown.title == current.title
    });
    if !same_track {
        player.set_metadata(metadata(current)).await?;
    }
    player
        .set_playback_status(match (playback.track_id, playback.playing) {
            (None, _) => PlaybackStatus::Stopped,
            (_, true) => PlaybackStatus::Playing,
            (_, false) => PlaybackStatus::Paused,
        })
        .await?;
    player.set_volume(playback.volume).await?;
    player.set_shuffle(playback.shuffle).await?;
    player
        .set_loop_status(match playback.repeat {
            RepeatMode::Off => LoopStatus::None,
            RepeatMode::One => LoopStatus::Track,
            RepeatMode::All => LoopStatus::Playlist,
        })
        .await?;
    let position = Time::from_millis(playback.position_ms);
    player.set_position(position);
    let jumped = shown.is_some_and(|shown| {
        let expected = shown.playback.position_at(playback.position_at);
        (expected - playback.position_ms).abs() > SEEK_JUMP_MS
    });
    if jumped {
        player.seeked(position).await?;
    }
    Ok(())
}

fn metadata(current: &Playing) -> Metadata {
    let mut metadata = Metadata::builder()
        .trackid(track_path(current.playback.track_id))
        .length(Time::from_millis(current.playback.duration_ms));
    if let Some(title) = &current.title {
        metadata = metadata.title(title);
    }
    if let Some(artist) = &current.artist {
        metadata = metadata.artist([artist]);
    }
    if let Some(album) = &current.album {
        metadata = metadata.album(album);
    }
    if let Some(artwork) = &current.artwork {
        metadata = metadata.art_url(format!("file://{}", artwork.display()));
    }
    metadata.build()
}

fn track_path(track: Option<Id>) -> TrackId {
    track
        .and_then(|id| {
            TrackId::try_from(format!("/io/github/404Simon/mukke/{}", id.0.simple())).ok()
        })
        .unwrap_or(TrackId::NO_TRACK)
}
