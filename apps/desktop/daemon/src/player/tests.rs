use std::cell::RefCell;
use std::collections::HashSet;
use std::path::PathBuf;

use mukke_desktop_core::library::LibraryData;

use super::*;

#[derive(Default)]
struct Recorder {
    commands: RefCell<Vec<Command>>,
}

impl Sound for Recorder {
    fn send(&self, command: Command) {
        self.commands.borrow_mut().push(command);
    }

    fn set_playing(&self, _: bool) {}

    fn set_volume(&self, _: f64) {}

    fn position(&self) -> Option<(Id, f64)> {
        None
    }
}

struct Shelf {
    missing: HashSet<Id>,
}

impl Files for Shelf {
    fn open(&self, _: &Track) -> Arc<MediaFile> {
        MediaFile::complete(PathBuf::new())
    }

    fn is_available(&self, track: &Track) -> bool {
        !self.missing.contains(&track.id)
    }
}

fn track(album_id: Id) -> Track {
    let id = Id::new();
    Track {
        id,
        album_id,
        artist_ids: Vec::new(),
        title: id.to_string(),
        sort_title: String::new(),
        disc_no: 1,
        track_no: None,
        duration_ms: 60_000,
        format: "opus".to_owned(),
        sample_rate: 48_000,
        channels: 2,
        bitrate: None,
        content_hash: String::new(),
        artwork_id: None,
        has_lyrics: false,
        replay_gain: ReplayGain::default(),
        mbid: None,
        isrc: None,
        genre: None,
        added_at: 0,
        updated_at: 0,
    }
}

fn player(count: usize, missing: &[usize]) -> (Player<Recorder>, Vec<Id>) {
    let album = Id::new();
    let tracks: Vec<Track> = (0..count).map(|_| track(album)).collect();
    let ids: Vec<Id> = tracks.iter().map(|track| track.id).collect();
    let shelf = Shelf {
        missing: missing.iter().map(|index| ids[*index]).collect(),
    };
    let mut player = Player::new(Recorder::default(), Arc::new(shelf), Settings::default());
    player.set_library(Arc::new(Library::new(Arc::new(LibraryData {
        tracks,
        ..LibraryData::default()
    }))));
    (player, ids)
}

fn planned(player: &Player<Recorder>) -> Option<Id> {
    player.next.as_ref().map(|next| next.track_id)
}

fn finish_track(player: &mut Player<Recorder>) {
    let notice = player
        .next
        .as_ref()
        .map_or(Notice::Ended, |next| Notice::Started(next.key));
    player.heard(notice);
}

#[test]
fn the_queue_plays_in_order_and_stops_at_the_end() {
    let (mut player, ids) = player(2, &[]);
    player.play_tracks(&ids, None, None, false);
    assert_eq!(player.state.track_id(), Some(ids[0]));
    finish_track(&mut player);
    assert_eq!(player.state.track_id(), Some(ids[1]));
    assert!(player.state.playing);
    finish_track(&mut player);
    assert!(!player.state.playing);
    let reports = player.take_effects();
    let completed = |effect: &&Effect| matches!(effect, Effect::Report(report) if report.completed);
    assert_eq!(reports.iter().filter(completed).count(), 2);
}

#[test]
fn repeat_decides_what_comes_next() {
    let (mut player, ids) = player(2, &[]);
    player.play_tracks(&ids, Some(1), None, false);
    assert_eq!(planned(&player), None);
    player.set_repeat(RepeatMode::All);
    assert_eq!(planned(&player), Some(ids[0]));
    player.set_repeat(RepeatMode::One);
    assert_eq!(planned(&player), Some(ids[1]));
}

#[test]
fn tracks_that_cannot_be_reached_are_skipped() {
    let (mut player, ids) = player(3, &[1]);
    player.play_tracks(&ids[..1], None, None, false);
    player.edit(QueueOp::Enqueue {
        track_ids: ids[1..].to_vec(),
        mode: mukke_api::realtime::EnqueueMode::Last,
    });
    assert_eq!(planned(&player), Some(ids[2]));
}

#[test]
fn an_edit_replans_without_restarting_the_track() {
    let (mut player, ids) = player(3, &[]);
    player.play_tracks(&ids, None, None, false);
    let key = player.key;
    let second = player.state.queue.items[1].id;
    player.edit(QueueOp::RemoveFromQueue {
        item_ids: vec![second],
    });
    assert_eq!(player.key, key);
    assert_eq!(planned(&player), Some(ids[2]));
}

#[test]
fn a_restored_queue_opens_no_file_until_it_plays() {
    let (mut player, ids) = player(1, &[]);
    player.play_tracks(&ids, None, None, false);
    let session = Session {
        version: 1,
        active_device_id: None,
        queue: player.state.queue.clone(),
        position_ms: 0,
        position_at: 0,
        playing: false,
        shuffle: false,
        repeat: RepeatMode::Off,
        eternal: mukke_api::realtime::EternalMode::default(),
        auto_dj: false,
        volume: 0.5,
    };
    player.sound.commands.borrow_mut().clear();
    assert!(player.load(&session, 42_000, false));
    assert_eq!(player.position_ms(), 42_000);
    let loaded = |player: &Player<Recorder>| {
        let commands = player.sound.commands.borrow();
        commands
            .iter()
            .any(|command| matches!(command, Command::Load { .. }))
    };
    assert!(!loaded(&player));
    player.resume();
    assert!(loaded(&player));
}

#[test]
fn broken_tracks_are_skipped_until_none_is_left() {
    let (mut player, ids) = player(2, &[]);
    player.play_tracks(&ids, None, None, false);
    for _ in 0..2 {
        let key = player.key;
        player.heard(Notice::Failed {
            key,
            message: "broken".to_owned(),
        });
    }
    assert!(!player.state.playing);
    let effects = player.take_effects();
    assert!(matches!(effects.last(), Some(Effect::Message(_))));
}

#[test]
fn gain_never_clips() {
    let loud = ReplayGain {
        track_gain: Some(6.0),
        track_peak: Some(0.9),
        ..ReplayGain::default()
    };
    assert!((gain(&loud, ReplayGainMode::Track, false) - 1.0 / 0.9).abs() < 1e-6);
    assert!((gain(&loud, ReplayGainMode::Off, false) - 1.0).abs() < 1e-6);
    assert!((gain(&ReplayGain::default(), ReplayGainMode::Auto, false) - 0.501).abs() < 1e-3);
}
