use anyhow::Result;
use unicode_normalization::UnicodeNormalization;

use super::cancel::Cancel;
use super::clients::{MbRecording, MbRelease, MusicBrainz};

#[derive(Clone, Debug)]
pub struct LookupMeta {
    pub title: String,
    pub artists: Vec<String>,
    pub album: Option<String>,
    pub duration_ms: Option<i64>,
}

#[derive(Clone, Debug)]
pub struct MatchData {
    pub recording_mbid: String,
    pub release_mbid: Option<String>,
    pub artist_mbid: Option<String>,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub year: Option<i64>,
    pub release_type: Option<String>,
    pub disc_no: i64,
    pub track_no: Option<i64>,
    pub track_total: Option<i64>,
    pub duration_ms: Option<i64>,
}

fn compact(value: &str) -> String {
    value
        .nfkc()
        .flat_map(char::to_lowercase)
        .filter(|ch| ch.is_alphanumeric())
        .collect()
}

fn quote_value(value: &str) -> String {
    value.replace('"', " ")
}

fn primary_artist(artist: &str) -> String {
    let lowercase = artist.to_ascii_lowercase();
    let cut = [",", " feat.", " feat ", " ft.", " ft "]
        .iter()
        .filter_map(|separator| lowercase.find(separator))
        .min();
    let primary = cut.and_then(|cut| artist.get(..cut)).unwrap_or(artist);
    primary.trim().to_owned()
}

fn candidates(artist: &str, album: &str) -> Vec<(String, String)> {
    let primary = primary_artist(artist);
    let mut out = Vec::new();
    for pair in [
        (artist.to_owned(), album.to_owned()),
        (artist.to_owned(), String::new()),
        (primary.clone(), album.to_owned()),
        (primary.clone(), String::new()),
    ] {
        if (!pair.0.is_empty() || !pair.1.is_empty()) && !out.contains(&pair) {
            out.push(pair);
        }
    }
    out
}

fn duration_ok(source_ms: Option<i64>, length_ms: Option<i64>) -> bool {
    match (source_ms, length_ms) {
        (Some(source), Some(length)) => (source - length).abs() <= 3_000,
        _ => true,
    }
}

fn recording_rank(recording: &MbRecording, meta: &LookupMeta) -> (i64, i64, i64, i64) {
    let title_match =
        i64::from(compact(recording.title.as_deref().unwrap_or_default()) == compact(&meta.title));
    let artist_match = i64::from(recording.artist_credit.iter().any(|credit| {
        let name = credit
            .artist
            .as_ref()
            .and_then(|artist| artist.name.as_deref())
            .or(credit.name.as_deref())
            .unwrap_or_default();
        meta.artists
            .iter()
            .any(|artist| compact(artist) == compact(name))
    }));
    let score = recording.score.unwrap_or(0);
    let distance = match (meta.duration_ms, recording.length) {
        (Some(source), Some(length)) => -(source - length).abs(),
        _ => i64::MIN,
    };
    (title_match, artist_match, score, distance)
}

fn release_score(release: &MbRelease, expected_album: Option<&str>) -> i64 {
    let mut score = 0;
    if let Some(album) = expected_album
        && compact(release.title.as_deref().unwrap_or_default()) == compact(album)
    {
        score += 2;
    }
    if release
        .status
        .as_deref()
        .is_some_and(|status| status.eq_ignore_ascii_case("official"))
    {
        score += 1;
    }
    if let Some(group) = &release.release_group {
        if group
            .primary_type
            .as_deref()
            .is_some_and(|kind| kind.eq_ignore_ascii_case("album"))
        {
            score += 1;
        }
        if !group
            .secondary_types
            .iter()
            .any(|kind| kind.eq_ignore_ascii_case("compilation"))
        {
            score += 1;
        }
    }
    score
}

fn release_type(release: &MbRelease) -> Option<String> {
    let group = release.release_group.as_ref()?;
    if group
        .secondary_types
        .iter()
        .any(|kind| kind.eq_ignore_ascii_case("compilation"))
    {
        return Some("compilation".to_owned());
    }
    let primary = group.primary_type.as_deref()?.trim().to_ascii_lowercase();
    Some(match primary.as_str() {
        "album" | "single" | "ep" | "compilation" | "other" => primary,
        _ => "album".to_owned(),
    })
}

fn parse_year(date: Option<&str>) -> Option<i64> {
    let digits: String = date?.chars().filter(char::is_ascii_digit).take(4).collect();
    (digits.len() == 4).then(|| digits.parse().ok()).flatten()
}

fn parse_number(value: &str) -> Option<i64> {
    let digits: String = value
        .trim()
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

fn track_position(release: &MbRelease, recording: &MbRecording) -> (i64, Option<i64>, Option<i64>) {
    for (index, medium) in release.media.iter().enumerate() {
        for track in &medium.track {
            let id_match = track
                .recording
                .as_ref()
                .and_then(|value| value.id.as_deref())
                .is_some_and(|id| Some(id) == recording.id.as_deref());
            let title_match = track.title.as_deref().is_some_and(|title| {
                compact(title) == compact(recording.title.as_deref().unwrap_or_default())
            });
            if id_match || title_match {
                return (
                    i64::try_from(index + 1).unwrap_or(1),
                    track.number.as_deref().and_then(parse_number),
                    medium.track_count,
                );
            }
        }
    }
    (1, None, None)
}

pub async fn find_match(
    client: &dyn MusicBrainz,
    meta: &LookupMeta,
    cancel: &Cancel,
) -> Result<Option<MatchData>> {
    if meta.title.trim().is_empty() && meta.artists.is_empty() {
        return Ok(None);
    }
    let artist_joined = meta.artists.join(", ");
    let album = meta.album.as_deref().unwrap_or_default();
    for (candidate_artist, candidate_album) in candidates(&artist_joined, album) {
        let mut parts = Vec::new();
        if !meta.title.trim().is_empty() {
            parts.push(format!("recording:\"{}\"", quote_value(&meta.title)));
        }
        if !candidate_artist.is_empty() {
            parts.push(format!("artist:\"{}\"", quote_value(&candidate_artist)));
        }
        if !candidate_album.is_empty() {
            parts.push(format!("release:\"{}\"", quote_value(&candidate_album)));
        }
        if parts.is_empty() {
            continue;
        }
        let query = parts.join(" AND ");
        let recordings = client.search_recordings(&query, cancel).await?;
        let Some(recording) = recordings
            .into_iter()
            .filter(|recording| duration_ok(meta.duration_ms, recording.length))
            .max_by_key(|recording| recording_rank(recording, meta))
        else {
            continue;
        };
        let recording_mbid = recording.id.clone().unwrap_or_default();
        if recording_mbid.is_empty() {
            continue;
        }
        let mut names = Vec::new();
        let mut artist_mbid = None;
        for credit in &recording.artist_credit {
            let name = credit
                .artist
                .as_ref()
                .and_then(|artist| artist.name.as_deref())
                .or(credit.name.as_deref())
                .map(str::trim)
                .filter(|name| !name.is_empty());
            if let Some(name) = name
                && !names.iter().any(|existing| existing == name)
            {
                names.push(name.to_owned());
            }
            if artist_mbid.is_none() {
                artist_mbid = credit.artist.as_ref().and_then(|artist| artist.id.clone());
            }
        }
        let release = recording
            .releases
            .iter()
            .max_by_key(|release| release_score(release, meta.album.as_deref()));
        let (disc_no, track_no, track_total) = match release {
            Some(release) => track_position(release, &recording),
            None => (1, None, None),
        };
        return Ok(Some(MatchData {
            recording_mbid,
            release_mbid: release.and_then(|release| release.id.clone()),
            artist_mbid,
            title: recording
                .title
                .clone()
                .filter(|title| !title.trim().is_empty())
                .unwrap_or_else(|| meta.title.clone()),
            artist: if names.is_empty() {
                artist_joined.clone()
            } else {
                names.join(", ")
            },
            album: release.and_then(|release| release.title.clone()),
            year: release.and_then(|release| parse_year(release.date.as_deref())),
            release_type: release.and_then(release_type),
            disc_no,
            track_no,
            track_total,
            duration_ms: recording.length,
        }));
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primary_artist_keeps_letters_that_grow_in_lowercase() {
        assert_eq!(primary_artist("İİİ Feat. Ayşe"), "İİİ");
    }
}
