use std::sync::Arc;

use mukke_api::Id;
use mukke_api::entities::LikeKind;
use mukke_api::sync::Change;
use mukke_desktop_core::library::{Hit, Library, LibraryData, SearchIndex, TrackSort};
use serde_json::{Value, json};

fn id(number: u32) -> Id {
    format!("00000000-0000-7000-8000-{number:012}")
        .parse()
        .expect("a valid id")
}

fn upsert(entity: &str, key: String, data: Value) -> Change {
    let change = json!({ "seq": 1, "entity": entity, "op": "upsert", "id": key, "data": data });
    serde_json::from_value(change).expect("a valid change")
}

fn delete(entity: &str, key: String) -> Change {
    let change = json!({ "seq": 1, "entity": entity, "op": "delete", "id": key, "data": null });
    serde_json::from_value(change).expect("a valid change")
}

fn artist(number: u32, name: &str) -> Change {
    let data = json!({
        "id": id(number), "name": name, "sortName": name.to_lowercase(),
        "createdAt": 0, "updatedAt": 0,
    });
    upsert("artist", id(number).to_string(), data)
}

fn album(number: u32, title: &str, artist: u32) -> Change {
    let data = json!({
        "id": id(number), "title": title, "sortTitle": title.to_lowercase(),
        "artistId": id(artist), "createdAt": 0, "updatedAt": 0,
    });
    upsert("album", id(number).to_string(), data)
}

fn track(number: u32, title: &str, artist: u32, album: u32, track_no: u32) -> Change {
    let data = json!({
        "id": id(number), "albumId": id(album), "artistIds": [id(artist)], "title": title,
        "sortTitle": title.to_lowercase(), "discNo": 1, "trackNo": track_no,
        "durationMs": 1000 * i64::from(track_no), "format": "flac", "sampleRate": 44100,
        "channels": 2, "contentHash": "", "hasLyrics": false,
        "replayGain": {}, "addedAt": number, "updatedAt": 0,
    });
    upsert("track", id(number).to_string(), data)
}

fn like(number: u32, created_at: i64) -> Change {
    let data = json!({ "kind": "track", "itemId": id(number), "createdAt": created_at });
    upsert("like", format!("track:{}", id(number)), data)
}

fn playlist_item(number: u32, track: u32, position: &str) -> Change {
    let data = json!({
        "id": id(number), "playlistId": id(90), "trackId": id(track),
        "position": position, "addedAt": 0,
    });
    upsert("playlistItem", id(number).to_string(), data)
}

fn data() -> LibraryData {
    let mut data = LibraryData::default();
    data.apply(vec![
        artist(1, "Björk"),
        artist(2, "Homework Club"),
        album(10, "Post", 1),
        album(11, "Homework", 2),
        track(20, "Hyperballad", 1, 10, 2),
        track(21, "Army of Me", 1, 10, 1),
        track(22, "Post Office", 2, 11, 3),
    ]);
    data
}

fn titles(library: &Library, ids: &[Id]) -> Vec<String> {
    ids.iter()
        .map(|id| library.track(*id).expect("a known track").title.clone())
        .collect()
}

#[test]
fn albums_play_in_track_order() {
    let library = Library::new(Arc::new(data()));
    let tracks = library.album_tracks(id(10));
    assert_eq!(titles(&library, tracks), ["Army of Me", "Hyperballad"]);
}

#[test]
fn changes_replace_and_remove_items() {
    let mut data = data();
    data.apply(vec![
        delete("track", id(20).to_string()),
        track(22, "Renamed", 2, 11, 3),
        track(23, "Added", 2, 11, 4),
        delete("track", id(99).to_string()),
    ]);
    let library = Library::new(Arc::new(data));
    let tracks = library.sort_tracks(&library.all_tracks(), TrackSort::Title, false);
    assert_eq!(
        titles(&library, &tracks),
        ["Added", "Army of Me", "Renamed"]
    );
}

#[test]
fn an_item_deleted_and_added_in_one_batch_is_kept() {
    let mut data = data();
    data.apply(vec![
        delete("track", id(20).to_string()),
        track(20, "Back again", 1, 10, 2),
    ]);
    let library = Library::new(Arc::new(data));
    assert_eq!(library.track(id(20)).unwrap().title, "Back again");
    assert_eq!(library.all_tracks().len(), 3);
}

#[test]
fn likes_are_listed_newest_first() {
    let mut data = data();
    data.apply(vec![like(20, 5), like(21, 9), like(22, 1)]);
    data.set_liked(LikeKind::Track, id(22), Some(12));
    data.apply(vec![delete("like", format!("track:{}", id(20)))]);
    let library = Library::new(Arc::new(data));
    assert_eq!(library.liked_tracks(), [id(22), id(21)]);
    assert!(!library.is_liked(LikeKind::Track, id(20)));
}

#[test]
fn playlists_follow_positions_and_skip_missing_tracks() {
    let mut data = data();
    data.apply(vec![
        playlist_item(30, 22, "a2"),
        playlist_item(31, 20, "a1"),
        playlist_item(32, 99, "a0"),
    ]);
    let library = Library::new(Arc::new(data));
    assert_eq!(library.playlist_tracks(id(90)), [id(20), id(22)]);
}

#[test]
fn sorting_reverses() {
    let library = Library::new(Arc::new(data()));
    let tracks = library.sort_tracks(&library.all_tracks(), TrackSort::Duration, true);
    assert_eq!(tracks, [id(22), id(20), id(21)]);
}

fn search(library: &Library, query: &str) -> Vec<Hit> {
    SearchIndex::new(library).search(library, query, 10)
}

#[test]
fn search_ignores_accents_and_matches_prefixes() {
    let library = Library::new(Arc::new(data()));
    assert_eq!(search(&library, "bjork")[0], Hit::Artist(id(1)));
    assert_eq!(search(&library, "hyp ball"), []);
    assert_eq!(search(&library, "hyper björ"), [Hit::Track(id(20))]);
    assert_eq!(search(&library, "  "), []);
}

#[test]
fn search_ranks_titles_above_artists_and_albums() {
    let library = Library::new(Arc::new(data()));
    let hits = search(&library, "post");
    assert_eq!(hits[..2], [Hit::Album(id(10)), Hit::Track(id(22))]);
    assert_eq!(hits.len(), 4);
}
